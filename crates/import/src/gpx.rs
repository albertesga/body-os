//! GPX 1.1 adapter: one activity summary per `<trk>`. Track points are read to compute the
//! summary and are not stored. Distance is summed from the points (great-circle), which is
//! not the device's own figure; the activity says so.

use std::io::{BufReader, Read};
use std::sync::atomic::Ordering;

use crate::adapter::{extension, head_text, FormatAdapter, ReadOptions, ReadSummary};
use crate::error::ImportError;
use crate::json_fmt::clean_sport;
use crate::limits::MAX_XML_BYTES;
use crate::model::*;
use crate::timestamps::{in_user_zone, unix_of};
use crate::xmlutil::{Ev, XmlEvents};

pub struct GpxAdapter;

const EARTH_RADIUS_M: f64 = 6_371_008.8;

/// ((latitude, longitude), time, elevation) of the point being read.
type TrackPoint = ((f64, f64), Option<String>, Option<f64>);

pub(crate) fn haversine_m(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la1, lo1, la2, lo2) = (
        a.0.to_radians(),
        a.1.to_radians(),
        b.0.to_radians(),
        b.1.to_radians(),
    );
    let h = ((la2 - la1) / 2.0).sin().powi(2)
        + la1.cos() * la2.cos() * ((lo2 - lo1) / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * h.sqrt().asin()
}

#[derive(Default)]
struct Track {
    sport: String,
    first: Option<String>,
    last: Option<String>,
    dist: f64,
    prev: Option<(f64, f64)>,
    hr_sum: f64,
    hr_n: u64,
    hr_max: f64,
}

impl FormatAdapter for GpxAdapter {
    fn id(&self) -> &'static str {
        "gpx"
    }
    fn label(&self) -> &'static str {
        "GPX"
    }
    fn max_bytes(&self) -> u64 {
        MAX_XML_BYTES
    }
    fn sniff(&self, head: &[u8], file_name: &str) -> u8 {
        let t = head_text(head);
        let by_content = t.contains("<gpx");
        match (by_content, extension(file_name).as_str()) {
            (true, "gpx") => 90,
            (true, _) => 80,
            (false, "gpx") if t.starts_with("<?xml") => 40,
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
        let mut creator: Option<String> = None;
        let mut trk: Option<Track> = None;
        let mut pt: Option<TrackPoint> = None;
        let (mut n_events, mut at) = (0u64, 0u64);
        let mut saw_gpx = false;
        while let Some(ev) = xml.next_event()? {
            n_events += 1;
            if n_events % 8192 == 0 && opts.cancel.load(Ordering::Relaxed) {
                return Err(ImportError::Cancelled);
            }
            match ev {
                Ev::Start { name, attrs } => {
                    match name.as_str() {
                        "gpx" if stack.is_empty() => {
                            saw_gpx = true;
                            creator = attrs
                                .iter()
                                .find(|(k, _)| k == "creator")
                                .map(|(_, v)| v.clone());
                        }
                        "trk" => {
                            trk = Some(Track {
                                sport: "unknown".into(),
                                ..Default::default()
                            });
                        }
                        "trkpt" if trk.is_some() => {
                            let get = |k: &str| {
                                attrs
                                    .iter()
                                    .find(|(n, _)| n == k)
                                    .and_then(|(_, v)| v.parse::<f64>().ok())
                            };
                            let ll = match (get("lat"), get("lon")) {
                                (Some(la), Some(lo))
                                    if (-90.0..=90.0).contains(&la)
                                        && (-180.0..=180.0).contains(&lo) =>
                                {
                                    (la, lo)
                                }
                                _ => (f64::NAN, f64::NAN),
                            };
                            pt = Some((ll, None, None));
                        }
                        _ => {}
                    }
                    stack.push(name);
                }
                Ev::Text(t) => {
                    let n = stack.len();
                    let cur = stack.last().map(String::as_str).unwrap_or("");
                    let parent = if n >= 2 { stack[n - 2].as_str() } else { "" };
                    if let (Some(tr), "type") = (trk.as_mut(), cur) {
                        if parent == "trk" {
                            tr.sport = clean_sport(&t);
                        }
                    } else if let Some(p) = pt.as_mut() {
                        if cur == "time" && parent == "trkpt" {
                            p.1 = Some(t);
                        } else if cur.eq_ignore_ascii_case("hr") {
                            p.2 = t.parse::<f64>().ok();
                        }
                    }
                }
                Ev::End => {
                    let name = stack.pop().unwrap_or_default();
                    match name.as_str() {
                        "trkpt" => {
                            if let (Some(tr), Some((ll, time, hr))) = (trk.as_mut(), pt.take()) {
                                if let Some(t) = time {
                                    if tr.first.is_none() {
                                        tr.first = Some(t.clone());
                                    }
                                    tr.last = Some(t);
                                }
                                if ll.0.is_finite() {
                                    if let Some(p) = tr.prev {
                                        tr.dist += haversine_m(p, ll);
                                    }
                                    tr.prev = Some(ll);
                                }
                                if let Some(h) =
                                    hr.filter(|h| crate::units::plausible(Kind::HeartRate, *h))
                                {
                                    tr.hr_sum += h;
                                    tr.hr_n += 1;
                                    tr.hr_max = tr.hr_max.max(h);
                                }
                            }
                        }
                        "trk" => {
                            if let Some(tr) = trk.take() {
                                at += 1;
                                let item = finish(tr, creator.as_deref(), opts, at);
                                sink.push(item)?;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if !saw_gpx {
            return Err(ImportError::UnsupportedFormat);
        }
        for _ in 0..xml.ignored_entities.min(1) {
            sink.push(Item::Rejected {
                reason: RejectReason::EntityIgnored,
                at: 0,
            })?;
        }
        Ok(ReadSummary {
            source_name: Some(source_of(creator.as_deref(), "GPX")),
            ..Default::default()
        })
    }
}

pub(crate) fn source_of(creator: Option<&str>, fallback: &str) -> String {
    creator
        .map(|c| c.trim().chars().take(120).collect::<String>())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn finish(tr: Track, creator: Option<&str>, opts: &ReadOptions<'_>, at: u64) -> Item {
    let (Some(first), Some(last)) = (tr.first, tr.last) else {
        return Item::Rejected {
            reason: RejectReason::MissingField,
            at,
        };
    };
    let (Some(start), Some(a), Some(b)) = (
        in_user_zone(&first, opts.default_offset_min),
        unix_of(&first),
        unix_of(&last),
    ) else {
        return Item::Rejected {
            reason: RejectReason::InvalidTimestamp,
            at,
        };
    };
    let duration = (b - a) as f64;
    if duration <= 0.0 || duration > 7.0 * 86_400.0 {
        return Item::Rejected {
            reason: RejectReason::OutOfRange,
            at,
        };
    }
    let has_dist = tr.prev.is_some() && tr.dist > 0.0;
    Item::Record(Record::Activity(ActivityIn {
        sport: tr.sport,
        start_utc: start.utc,
        local_day: start.local_day,
        duration_s: duration,
        distance_m: has_dist.then_some(tr.dist),
        energy_kj: None,
        avg_hr: (tr.hr_n > 0).then_some(tr.hr_sum / tr.hr_n as f64),
        max_hr: (tr.hr_n > 0).then_some(tr.hr_max),
        ascent_m: None,
        source_name: source_of(creator, "GPX"),
        origin_note: Some("Duración = último punto − primero; distancia sumada de los puntos (círculo máximo), no el dato del dispositivo.".into()),
    }))
}
