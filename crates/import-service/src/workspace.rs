use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use body_os_domain::dashboard::validate_offset;
use body_os_import::limits::MAX_FILE_BYTES;
use body_os_import::timestamps::{from_unix, unix_of};
use body_os_import::{
    activity_key, analyze, daily_key, detect, sample_key, sleep_key, ActivityIn, ColumnInfo,
    DataKind, ImportError, Kind, Mapping, Prepared, RejectCount, RejectReason, SampleIn,
    SleepNight,
};
use body_os_storage::{Db, NewActivity, NewBatch, NewDaily, NewSample, NewSleep};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{invalid, ServiceError};

/// A staged import expires after this many seconds.
const STAGE_TTL_S: u64 = 30 * 60;
const MAX_CONFLICT_EXAMPLES: usize = 200;
const MAX_PROBABLE: usize = 200;
/// Activities that start this close and last about the same are probably the same one.
const PROBABLE_START_S: i64 = 120;
const PROBABLE_DURATION_RATIO: f64 = 0.05;

struct Staged {
    token: String,
    path: PathBuf,
    file_name: String,
    prepared: Prepared,
    created: std::time::Instant,
}

#[derive(Default)]
pub struct Workspace {
    staged: Mutex<Option<Staged>>,
    cancel: AtomicBool,
    busy: AtomicBool,
    errors: Mutex<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct KindSummary {
    pub kind: DataKind,
    /// Rows that would be stored.
    pub rows: u64,
    /// Records read for this kind (more than `rows` when folded into daily aggregates).
    pub records: u64,
    pub daily: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PreviewRowView {
    pub kind: DataKind,
    pub when_utc: String,
    pub value: String,
    pub source_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ImportAnalysis {
    pub token: String,
    pub adapter_id: String,
    pub adapter_label: String,
    pub file_name: String,
    pub size_bytes: f64,
    pub sha256: String,
    pub source_name: String,
    /// Tabular file: the user must confirm or edit the mapping.
    pub needs_mapping: bool,
    pub mapping_suggested: bool,
    pub mapping: Option<Mapping>,
    pub columns: Option<Vec<ColumnInfo>>,
    pub kinds: Vec<KindSummary>,
    pub records_read: f64,
    pub first_at: Option<String>,
    pub last_at: Option<String>,
    pub preview: Vec<PreviewRowView>,
    pub rejects: Vec<RejectCount>,
    pub notices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct KindDuplicates {
    pub kind: DataKind,
    pub new: u64,
    pub exact: u64,
    pub conflicts: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ConflictView {
    pub kind: DataKind,
    pub when: String,
    pub existing: f64,
    pub incoming: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ProbableDuplicate {
    /// Position among the file's activities; send it back to include the activity.
    pub index: u32,
    pub sport: String,
    pub start_utc: String,
    pub duration_s: f64,
    pub source_name: String,
    pub other_start_utc: String,
    pub other_duration_s: f64,
    pub other_source_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DuplicateReport {
    pub per_kind: Vec<KindDuplicates>,
    pub conflict_examples: Vec<ConflictView>,
    pub probable: Vec<ProbableDuplicate>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct ConfirmInput {
    /// What the user agreed to import. Nothing is preselected.
    pub kinds: Vec<DataKind>,
    /// Probable duplicates (by `index`) the user chose to import anyway.
    pub include_probable: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct KindResult {
    pub kind: DataKind,
    pub inserted: u64,
    pub exact: u64,
    pub conflicts: u64,
    pub probable_skipped: u64,
    pub not_consented: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ImportResult {
    /// `None` when nothing new was stored.
    pub batch_id: Option<u32>,
    pub per_kind: Vec<KindResult>,
    pub conflict_examples: Vec<ConflictView>,
    pub rejects: Vec<RejectCount>,
}

fn data_kind_of(id: &str) -> Option<DataKind> {
    if id == "activity" {
        return Some(DataKind::Activity);
    }
    if id == "sleep" {
        return Some(DataKind::Sleep);
    }
    Kind::parse(id).map(DataKind::of)
}

fn notices(p: &Prepared, file_name: &str) -> Vec<String> {
    let mut n = Vec::new();
    let ext = std::path::Path::new(file_name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase());
    if ext.as_deref() != Some(p.adapter_id) {
        n.push(format!(
            "El archivo se ha reconocido como {} por su contenido, no por su extensión{}.",
            p.adapter_id.to_uppercase(),
            ext.map(|e| format!(" (.{e})")).unwrap_or_default()
        ));
    }
    if p.rejects
        .iter()
        .any(|r| r.reason == RejectReason::EntityIgnored)
    {
        n.push("El archivo declaraba entidades XML; se han ignorado por seguridad.".into());
    }
    if p.rejects
        .iter()
        .any(|r| r.reason == RejectReason::NoSession)
    {
        n.push("El archivo FIT no contiene ninguna sesión de actividad (por ejemplo, es un archivo de monitorización).".into());
    }
    if p.ignored > 0 {
        n.push(format!(
            "{} registros son de tipos que Body OS no importa y se han omitido.",
            p.ignored
        ));
    }
    if p.activities.iter().any(|a| a.origin_note.is_some()) {
        n.push("Algunas actividades tienen duración o distancia calculadas a partir del archivo; la ficha lo indica.".into());
    }
    n
}

fn view(s: &Staged) -> ImportAnalysis {
    let p = &s.prepared;
    let rows = p.rows_by_kind();
    let mut kinds: Vec<KindSummary> = rows
        .iter()
        .map(|(k, n)| {
            let (records, daily) = match k {
                DataKind::Activity | DataKind::Sleep => (*n, false),
                other => {
                    let kind = Kind::parse(other.as_str()).expect("kind id");
                    if kind.is_dense() {
                        (p.folded.get(&kind).copied().unwrap_or(*n), true)
                    } else {
                        (*n, false)
                    }
                }
            };
            KindSummary {
                kind: *k,
                rows: *n,
                records,
                daily,
            }
        })
        .collect();
    kinds.sort_by_key(|k| k.kind);
    ImportAnalysis {
        token: s.token.clone(),
        adapter_id: p.adapter_id.to_string(),
        adapter_label: p.adapter_label.to_string(),
        file_name: s.file_name.clone(),
        size_bytes: p.size as f64,
        sha256: p.sha256.clone(),
        source_name: p.source_name.clone(),
        needs_mapping: p.needs_mapping,
        mapping_suggested: p.mapping_suggested,
        mapping: p.mapping.clone(),
        columns: p.columns.clone(),
        kinds,
        records_read: p.records_read as f64,
        first_at: p.first_utc.clone(),
        last_at: p.last_utc.clone(),
        preview: p
            .preview
            .iter()
            .map(|r| PreviewRowView {
                kind: r.kind,
                when_utc: r.when_utc.clone(),
                value: r.value.clone(),
                source_name: r.source_name.clone(),
            })
            .collect(),
        rejects: p.rejects.clone(),
        notices: notices(p, &s.file_name),
    }
}

fn token() -> Result<String, ServiceError> {
    let mut b = [0u8; 12];
    getrandom::fill(&mut b)
        .map_err(|_| ServiceError::Stale("No se ha podido iniciar la importación.".into()))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

struct Busy<'a>(&'a AtomicBool);
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn plus_seconds(utc: &str, secs: i64) -> Option<String> {
    from_unix(unix_of(utc)? + secs, 0).map(|s| s.utc)
}

impl Workspace {
    pub fn new() -> Self {
        Self::default()
    }

    fn base_name(path: &Path) -> String {
        path.file_name()
            .map(|n| n.to_string_lossy().chars().take(255).collect::<String>())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "archivo".to_string())
    }

    fn open(path: &Path) -> Result<(File, u64), ServiceError> {
        let f = File::open(path).map_err(|_| ServiceError::Import(ImportError::Io))?;
        let meta = f
            .metadata()
            .map_err(|_| ServiceError::Import(ImportError::Io))?;
        if !meta.is_file() {
            return Err(invalid("file", "Elige un archivo, no una carpeta."));
        }
        if meta.len() > MAX_FILE_BYTES {
            return Err(ServiceError::Import(ImportError::TooLarge {
                limit_mib: MAX_FILE_BYTES / (1024 * 1024),
            }));
        }
        Ok((f, meta.len()))
    }

    /// Reads and analyzes the file at `path` (chosen by a native dialog in Rust) and stages
    /// the result. The WebView receives a token, never the path.
    pub fn analyze_file(
        &self,
        path: &Path,
        utc_offset_min: i32,
        mapping: Option<Mapping>,
    ) -> Result<ImportAnalysis, ServiceError> {
        validate_offset(utc_offset_min)?;
        if self.busy.swap(true, Ordering::SeqCst) {
            return Err(ServiceError::Busy);
        }
        let _busy = Busy(&self.busy);
        self.cancel.store(false, Ordering::SeqCst);
        // An expired staged import is released now; a valid one survives a failed attempt.
        {
            let mut g = self.staged.lock().unwrap_or_else(|e| e.into_inner());
            if g.as_ref()
                .is_some_and(|s| s.created.elapsed().as_secs() > STAGE_TTL_S)
            {
                *g = None;
            }
        }
        let file_name = Self::base_name(path);
        let run = |m: Option<&Mapping>| -> Result<Prepared, ServiceError> {
            let (mut f, _) = Self::open(path)?;
            let mut head = vec![0u8; 512];
            let n = f
                .read(&mut head)
                .map_err(|_| ServiceError::Import(ImportError::Io))?;
            head.truncate(n);
            let (f, _) = Self::open(path)?;
            analyze(
                &head,
                &file_name,
                BufReader::with_capacity(256 * 1024, f),
                utc_offset_min,
                m,
                &self.cancel,
            )
            .map_err(ServiceError::Import)
        };
        let result = run(mapping.as_ref()).and_then(|p| {
            // A tabular file with a guessed mapping: read it again with the guess so the
            // preview shows real data. The user still sees and can edit the mapping.
            if p.needs_mapping && p.mapping_suggested && mapping.is_none() {
                let guess = p.mapping.clone();
                let mut q = run(guess.as_ref())?;
                q.mapping_suggested = true;
                Ok(q)
            } else {
                Ok(p)
            }
        });
        let prepared = match result {
            Ok(p) => p,
            Err(e) => {
                if let ServiceError::Import(ie) = &e {
                    let head = File::open(path)
                        .ok()
                        .and_then(|mut f| {
                            let mut b = vec![0u8; 512];
                            f.read(&mut b).ok().map(|n| b[..n].to_vec())
                        })
                        .unwrap_or_default();
                    let id = detect(&head, &file_name).map(|a| a.id()).unwrap_or("file");
                    self.errors
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(id.to_string(), ie.to_string());
                }
                return Err(e);
            }
        };
        self.errors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(prepared.adapter_id);
        let staged = Staged {
            token: token()?,
            path: path.to_path_buf(),
            file_name,
            prepared,
            created: std::time::Instant::now(),
        };
        if self.cancel.load(Ordering::SeqCst) {
            return Err(ServiceError::Import(ImportError::Cancelled));
        }
        let v = view(&staged);
        *self.staged.lock().unwrap_or_else(|e| e.into_inner()) = Some(staged);
        Ok(v)
    }

    /// Re-reads the staged file with a new mapping (tabular formats).
    pub fn remap(
        &self,
        token: &str,
        mapping: Mapping,
        utc_offset_min: i32,
    ) -> Result<ImportAnalysis, ServiceError> {
        let path = {
            let g = self.staged.lock().unwrap_or_else(|e| e.into_inner());
            let s = Self::check(&g, token)?;
            s.path.clone()
        };
        self.analyze_file(&path, utc_offset_min, Some(mapping))
    }

    fn check<'a>(g: &'a Option<Staged>, token: &str) -> Result<&'a Staged, ServiceError> {
        match g {
            Some(s) if s.token == token && s.created.elapsed().as_secs() <= STAGE_TTL_S => Ok(s),
            _ => Err(ServiceError::Stale(
                "La importación ya no está activa: vuelve a elegir el archivo.".into(),
            )),
        }
    }

    /// Stops a read in progress and forgets the staged import.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        *self.staged.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub fn last_errors(&self) -> BTreeMap<String, String> {
        self.errors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn check_duplicates(&self, db: &Db, token: &str) -> Result<DuplicateReport, ServiceError> {
        let g = self.staged.lock().unwrap_or_else(|e| e.into_inner());
        let s = Self::check(&g, token)?;
        if s.prepared.needs_mapping {
            return Err(invalid("mapping", "Confirma antes el mapeo de columnas."));
        }
        let c = classify(db, &s.prepared)?;
        Ok(DuplicateReport {
            per_kind: c
                .tally
                .iter()
                .map(|(k, t)| KindDuplicates {
                    kind: *k,
                    new: t.0,
                    exact: t.1,
                    conflicts: t.2,
                })
                .collect(),
            conflict_examples: c
                .conflicts
                .into_iter()
                .take(MAX_CONFLICT_EXAMPLES)
                .collect(),
            probable: c.probable.into_iter().take(MAX_PROBABLE).collect(),
        })
    }

    pub fn confirm(
        &self,
        db: &Db,
        token: &str,
        input: ConfirmInput,
        now: &str,
    ) -> Result<ImportResult, ServiceError> {
        let consent: BTreeSet<DataKind> = input.kinds.iter().copied().collect();
        if consent.is_empty() {
            return Err(invalid(
                "kinds",
                "Marca al menos un tipo de dato para importar.",
            ));
        }
        let mut g = self.staged.lock().unwrap_or_else(|e| e.into_inner());
        let s = Self::check(&g, token)?;
        let p = &s.prepared;
        if p.needs_mapping {
            return Err(invalid("mapping", "Confirma antes el mapeo de columnas."));
        }
        let available = p.rows_by_kind();
        if let Some(k) = consent.iter().find(|k| !available.contains_key(k)) {
            return Err(invalid(
                "kinds",
                &format!("El archivo no contiene datos de tipo {}.", k.as_str()),
            ));
        }
        let class = classify(db, p)?;
        let probable_idx: BTreeSet<u32> = class.probable_all.clone();
        if let Some(bad) = input
            .include_probable
            .iter()
            .find(|i| !probable_idx.contains(i))
        {
            return Err(invalid(
                "include_probable",
                &format!("La actividad {bad} no es un posible duplicado."),
            ));
        }
        let include: BTreeSet<u32> = input.include_probable.iter().copied().collect();

        let mut samples = Vec::new();
        let mut not_consented: BTreeMap<DataKind, u64> = BTreeMap::new();
        for x in &p.samples {
            if consent.contains(&DataKind::of(x.kind)) {
                samples.push(new_sample(x));
            } else {
                *not_consented.entry(DataKind::of(x.kind)).or_default() += 1;
            }
        }
        let mut daily = Vec::new();
        for d in &p.daily {
            if consent.contains(&DataKind::of(d.kind)) {
                daily.push(NewDaily {
                    kind: d.kind.as_str().into(),
                    local_day: d.local_day.clone(),
                    source_name: d.source_name.clone(),
                    value_si: d.value(),
                    min_si: (d.kind == Kind::HeartRate).then_some(d.min),
                    max_si: (d.kind == Kind::HeartRate).then_some(d.max),
                    sample_count: d.n,
                    raw_unit: d.raw_unit.clone(),
                    natural_key: daily_key(d),
                });
            } else {
                *not_consented.entry(DataKind::of(d.kind)).or_default() += 1;
            }
        }
        let mut activities = Vec::new();
        let mut probable_skipped = 0u64;
        for (i, a) in p.activities.iter().enumerate() {
            if !consent.contains(&DataKind::Activity) {
                *not_consented.entry(DataKind::Activity).or_default() += 1;
            } else if probable_idx.contains(&(i as u32)) && !include.contains(&(i as u32)) {
                probable_skipped += 1;
            } else {
                activities.push(new_activity(a));
            }
        }
        let mut sleep = Vec::new();
        for n in &p.sleep {
            if consent.contains(&DataKind::Sleep) {
                sleep.push(new_sleep(n));
            } else {
                *not_consented.entry(DataKind::Sleep).or_default() += 1;
            }
        }
        if samples.is_empty()
            && daily.is_empty()
            && activities.is_empty()
            && sleep.is_empty()
            && probable_skipped == 0
        {
            return Err(invalid(
                "kinds",
                "Con lo que has marcado no queda nada que importar.",
            ));
        }
        let consent_ids: Vec<&str> = consent.iter().map(|k| k.as_str()).collect();
        let batch = NewBatch {
            adapter_id: p.adapter_id.to_string(),
            file_name: s.file_name.clone(),
            file_sha256: p.sha256.clone(),
            file_bytes: p.size,
            source_name: p.source_name.chars().take(120).collect(),
            consent_json: serde_json::to_string(&consent_ids).expect("serializable"),
            mapping_json: p
                .mapping
                .as_ref()
                .map(|m| serde_json::to_string(m).expect("serializable")),
            imported_at: now.to_string(),
            first_at: p.first_utc.clone(),
            last_at: p.last_utc.clone(),
        };
        let rejects = p.rejects.clone();
        let counts = |o: &body_os_storage::CommitOutcome| {
            let per: BTreeMap<&String, serde_json::Value> = o
                .per_kind
                .iter()
                .map(|(k, t)| (k, serde_json::json!({"inserted": t.inserted, "exact": t.exact, "conflicts": t.conflicts})))
                .collect();
            serde_json::json!({
                "per_kind": per,
                "rejects": rejects.iter().map(|r| serde_json::json!({"reason": r.reason, "count": r.count})).collect::<Vec<_>>(),
            })
            .to_string()
        };
        let out =
            db.commit_import_with_sleep(&batch, &samples, &daily, &activities, &sleep, &counts)?;

        let mut per_kind = Vec::new();
        for k in &consent {
            let t = out.per_kind.get(k.as_str()).cloned().unwrap_or_default();
            per_kind.push(KindResult {
                kind: *k,
                inserted: t.inserted,
                exact: t.exact,
                conflicts: t.conflicts,
                probable_skipped: if *k == DataKind::Activity {
                    probable_skipped
                } else {
                    0
                },
                not_consented: 0,
            });
        }
        for (k, n) in not_consented {
            per_kind.push(KindResult {
                kind: k,
                inserted: 0,
                exact: 0,
                conflicts: 0,
                probable_skipped: 0,
                not_consented: n,
            });
        }
        per_kind.sort_by_key(|r| r.kind);
        let result = ImportResult {
            batch_id: out.batch_id,
            per_kind,
            conflict_examples: out
                .conflicts
                .iter()
                .filter_map(|c| {
                    Some(ConflictView {
                        kind: data_kind_of(&c.kind)?,
                        when: c.when.clone(),
                        existing: c.existing,
                        incoming: c.incoming,
                    })
                })
                .collect(),
            rejects: p.rejects.clone(),
        };
        *g = None;
        Ok(result)
    }
}

fn new_sample(x: &SampleIn) -> NewSample {
    NewSample {
        kind: x.kind.as_str().into(),
        start_at: x.start_utc.clone(),
        end_at: x.end_utc.clone(),
        local_day: x.local_day.clone(),
        value_si: x.value_si,
        raw_value: x.raw_value.clone(),
        raw_unit: x.raw_unit.clone(),
        source_name: x.source_name.clone(),
        hrv_method: x.hrv_method.map(|m| m.as_str().into()),
        natural_key: sample_key(x),
    }
}

fn new_sleep(n: &SleepNight) -> NewSleep {
    NewSleep {
        local_day: n.local_day.clone(),
        source_name: n.source_name.clone(),
        in_bed_s: n.in_bed_s,
        asleep_s: n.asleep_s,
        core_s: n.core_s,
        deep_s: n.deep_s,
        rem_s: n.rem_s,
        unspecified_s: n.unspecified_s,
        awake_s: n.awake_s,
        sessions: n.sessions,
        natural_key: sleep_key(n),
    }
}

fn new_activity(a: &ActivityIn) -> NewActivity {
    NewActivity {
        sport: a.sport.clone(),
        start_at: a.start_utc.clone(),
        local_day: a.local_day.clone(),
        duration_s: a.duration_s,
        distance_m: a.distance_m,
        energy_kj: a.energy_kj,
        avg_hr: a.avg_hr,
        max_hr: a.max_hr,
        ascent_m: a.ascent_m,
        source_name: a.source_name.clone(),
        origin_note: a.origin_note.clone(),
        natural_key: activity_key(a),
    }
}

struct Classification {
    /// (new, exact, conflicts) per kind.
    tally: BTreeMap<DataKind, (u64, u64, u64)>,
    conflicts: Vec<ConflictView>,
    probable: Vec<ProbableDuplicate>,
    probable_all: BTreeSet<u32>,
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(1.0)
}

fn classify(db: &Db, p: &Prepared) -> Result<Classification, ServiceError> {
    let mut keys = Vec::with_capacity(p.stored_rows());
    keys.extend(p.samples.iter().map(sample_key));
    keys.extend(p.daily.iter().map(daily_key));
    keys.extend(p.activities.iter().map(activity_key));
    keys.extend(p.sleep.iter().map(sleep_key));
    let existing = db.existing_import_values(&keys)?;
    let mut c = Classification {
        tally: BTreeMap::new(),
        conflicts: vec![],
        probable: vec![],
        probable_all: BTreeSet::new(),
    };
    let note = |c: &mut Classification, kind: DataKind, key: &str, incoming: f64, when: &str| {
        let t = c.tally.entry(kind).or_default();
        match existing.get(key) {
            None => t.0 += 1,
            Some(v) if same(*v, incoming) => t.1 += 1,
            Some(v) => {
                t.2 += 1;
                if c.conflicts.len() < MAX_CONFLICT_EXAMPLES {
                    c.conflicts.push(ConflictView {
                        kind,
                        when: when.to_string(),
                        existing: *v,
                        incoming,
                    });
                }
            }
        }
    };
    for s in &p.samples {
        note(
            &mut c,
            DataKind::of(s.kind),
            &sample_key(s),
            s.value_si,
            &s.start_utc,
        );
    }
    for d in &p.daily {
        note(
            &mut c,
            DataKind::of(d.kind),
            &daily_key(d),
            d.value(),
            &d.local_day,
        );
    }
    for a in &p.activities {
        note(
            &mut c,
            DataKind::Activity,
            &activity_key(a),
            a.duration_s,
            &a.start_utc,
        );
    }
    for n in &p.sleep {
        let v = if n.asleep_s > 0 {
            n.asleep_s
        } else {
            n.in_bed_s
        };
        note(
            &mut c,
            DataKind::Sleep,
            &sleep_key(n),
            v as f64,
            &n.local_day,
        );
    }
    // Probable duplicates among new activities: another source, nearly the same start and length.
    for (i, a) in p.activities.iter().enumerate() {
        if existing.contains_key(&activity_key(a)) {
            continue;
        }
        let (Some(lo), Some(hi)) = (
            plus_seconds(&a.start_utc, -PROBABLE_START_S),
            plus_seconds(&a.start_utc, PROBABLE_START_S),
        ) else {
            continue;
        };
        let near = db.imported_activities_between(&lo, &hi)?;
        if let Some(o) = near.iter().find(|o| {
            o.source_name != a.source_name
                && (o.duration_s - a.duration_s).abs()
                    <= PROBABLE_DURATION_RATIO * o.duration_s.max(a.duration_s)
        }) {
            c.probable_all.insert(i as u32);
            c.probable.push(ProbableDuplicate {
                index: i as u32,
                sport: a.sport.clone(),
                start_utc: a.start_utc.clone(),
                duration_s: a.duration_s,
                source_name: a.source_name.clone(),
                other_start_utc: o.start_at.clone(),
                other_duration_s: o.duration_s,
                other_source_name: o.source_name.clone(),
            });
        }
    }
    Ok(c)
}
