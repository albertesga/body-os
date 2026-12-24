//! TCX adapter: one activity summary per `<Activity>`, from its laps.

use std::io::{BufReader, Read};
use std::sync::atomic::Ordering;

use crate::adapter::{extension, head_text, FormatAdapter, ReadOptions, ReadSummary};
use crate::error::ImportError;
use crate::gpx::source_of;
use crate::json_fmt::clean_sport;
use crate::limits::MAX_XML_BYTES;
use crate::model::*;
use crate::timestamps::in_user_zone;
use crate::units::plausible;
use crate::xmlutil::{Ev, XmlEvents};

pub struct TcxAdapter;

const KJ_PER_KCAL: f64 = 4.184;

#[derive(Default)]
struct Act {
    sport: String,
    id: Option<String>,
    first_lap: Option<String>,
    secs: f64,
    dist: f64,
    has_dist: bool,
    kcal: f64,
    has_kcal: bool,
    hr_w: f64,
    hr_secs: f64,
    hr_max: f64,
    cur_lap_secs: f64,
    cur_lap_avg: Option<f64>,
}

impl FormatAdapter for TcxAdapter {
    fn id(&self) -> &'static str {
        "tcx"
    }
    fn label(&self) -> &'static str {
        "TCX"
    }
    fn max_bytes(&self) -> u64 {
        MAX_XML_BYTES
    }
    fn sniff(&self, head: &[u8], file_name: &str) -> u8 {
        let t = head_text(head);
        match (
            t.contains("<trainingcenterdatabase"),
            extension(file_name).as_str(),
        ) {
            (true, "tcx") => 90,
            (true, _) => 80,
            (false, "tcx") if t.starts_with("<?xml") => 40,
            _ => 0,
        }
    }

    fn read(
        &self,
        src: &mut dyn Read,
        opts: &ReadOptions<'_>,
        sink: &mut dyn Sink,
    ) -> Result<ReadSummary, ImportError> {
        let mut xml = XmlEvents::new(BufReader::with_capacity(64 * 1024, src));
        let mut stack: Vec<String> = Vec::new();
        let mut act: Option<Act> = None;
        let mut creator: Option<String> = None;
        let (mut n_events, mut at) = (0u64, 0u64);
        let mut saw_root = false;
        while let Some(ev) = xml.next_event()? {
            n_events += 1;
            if n_events % 8192 == 0 && opts.cancel.load(Ordering::Relaxed) {
                return Err(ImportError::Cancelled);
            }
            match ev {
                Ev::Start { name, attrs } => {
                    match name.as_str() {
                        "TrainingCenterDatabase" => saw_root = true,
                        "Activity" => {
                            let sport = attrs
                                .iter()
                                .find(|(k, _)| k == "Sport")
                                .map(|(_, v)| clean_sport(v));
                            act = Some(Act {
                                sport: sport.unwrap_or_else(|| "unknown".into()),
                                ..Default::default()
                            });
                        }
                        "Lap" => {
                            if let Some(a) = act.as_mut() {
                                if a.first_lap.is_none() {
                                    a.first_lap = attrs
                                        .iter()
                                        .find(|(k, _)| k == "StartTime")
                                        .map(|(_, v)| v.clone());
                                }
                                a.cur_lap_secs = 0.0;
                                a.cur_lap_avg = None;
                            }
                        }
                        _ => {}
                    }
                    stack.push(name);
                }
                Ev::Text(t) => {
                    let n = stack.len();
                    let cur = stack.last().map(String::as_str).unwrap_or("");
                    let parent = if n >= 2 { stack[n - 2].as_str() } else { "" };
                    let num = t.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0);
                    if cur == "Name" && parent == "Creator" && creator.is_none() {
                        creator = Some(t);
                    } else if let Some(a) = act.as_mut() {
                        match (parent, cur) {
                            ("Activity", "Id") => a.id = Some(t),
                            ("Lap", "TotalTimeSeconds") => {
                                if let Some(v) = num {
                                    a.secs += v;
                                    a.cur_lap_secs = v;
                                }
                            }
                            ("Lap", "DistanceMeters") => {
                                if let Some(v) = num {
                                    a.dist += v;
                                    a.has_dist = true;
                                }
                            }
                            ("Lap", "Calories") => {
                                if let Some(v) = num {
                                    a.kcal += v;
                                    a.has_kcal = true;
                                }
                            }
                            ("AverageHeartRateBpm", "Value") => {
                                a.cur_lap_avg = num.filter(|v| plausible(Kind::HeartRate, *v));
                            }
                            ("MaximumHeartRateBpm", "Value") => {
                                if let Some(v) = num.filter(|v| plausible(Kind::HeartRate, *v)) {
                                    a.hr_max = a.hr_max.max(v);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Ev::End => {
                    let name = stack.pop().unwrap_or_default();
                    match name.as_str() {
                        "Lap" => {
                            if let Some(a) = act.as_mut() {
                                if let Some(avg) = a.cur_lap_avg.take() {
                                    a.hr_w += avg * a.cur_lap_secs;
                                    a.hr_secs += a.cur_lap_secs;
                                }
                            }
                        }
                        "Activity" => {
                            if let Some(a) = act.take() {
                                at += 1;
                                let item = finish(a, creator.as_deref(), opts, at);
                                sink.push(item)?;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if !saw_root {
            return Err(ImportError::UnsupportedFormat);
        }
        if xml.ignored_entities > 0 {
            sink.push(Item::Rejected {
                reason: RejectReason::EntityIgnored,
                at: 0,
            })?;
        }
        Ok(ReadSummary {
            source_name: Some(source_of(creator.as_deref(), "TCX")),
            ..Default::default()
        })
    }
}

fn finish(a: Act, creator: Option<&str>, opts: &ReadOptions<'_>, at: u64) -> Item {
    let start_text = a.id.as_deref().or(a.first_lap.as_deref());
    let Some(start) = start_text.and_then(|t| in_user_zone(t, opts.default_offset_min)) else {
        return Item::Rejected {
            reason: RejectReason::InvalidTimestamp,
            at,
        };
    };
    if !(a.secs > 0.0 && a.secs <= 7.0 * 86_400.0) {
        return Item::Rejected {
            reason: RejectReason::OutOfRange,
            at,
        };
    }
    Item::Record(Record::Activity(ActivityIn {
        sport: a.sport,
        start_utc: start.utc,
        local_day: start.local_day,
        duration_s: a.secs,
        distance_m: a.has_dist.then_some(a.dist),
        energy_kj: a.has_kcal.then_some(a.kcal * KJ_PER_KCAL),
        avg_hr: (a.hr_secs > 0.0).then_some(a.hr_w / a.hr_secs),
        max_hr: (a.hr_max > 0.0).then_some(a.hr_max),
        ascent_m: None,
        source_name: source_of(creator, "TCX"),
        origin_note: Some(
            "Suma de vueltas; FC media ponderada por el tiempo de cada vuelta.".into(),
        ),
    }))
}
