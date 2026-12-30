//! Bundled exercise catalog and its integrity rules.

use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::flexibility::check_flexibility;
use super::{
    is_kebab_case, is_youtube_id, Exercise, ExerciseLookup, ExerciseOrigin, MediaCredit,
    MediaMatch, MediaRole, MovementPattern, Participation, PrescriptionKind, TrackingField,
    Tutorial, ALLOWED_CLIP_LICENSES, ALLOWED_MEDIA_LICENSES, CUSTOM_PREFIX,
};
use crate::anatomy::AnatomyCatalog;
use crate::civil_date::CivilDate;

const CATALOG_JSON: &str = include_str!("../../../../data/exercises/catalog.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExerciseCatalog {
    pub version: u32,
    pub sources: BTreeMap<String, String>,
    pub exercises: Vec<Exercise>,
}

impl ExerciseLookup for ExerciseCatalog {
    fn exercise(&self, id: &str) -> Option<&Exercise> {
        self.exercises.iter().find(|e| e.id == id)
    }
}

impl ExerciseCatalog {
    pub fn from_json(json: &str, anatomy: &AnatomyCatalog) -> Result<Self, String> {
        let catalog: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        catalog.check_integrity(anatomy)?;
        Ok(catalog)
    }

    /// The catalog bundled with the app. Panics at first use if the embedded JSON is
    /// invalid, which the tests below prevent from ever shipping.
    pub fn bundled() -> &'static Self {
        static CATALOG: OnceLock<ExerciseCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            Self::from_json(CATALOG_JSON, AnatomyCatalog::bundled())
                .expect("bundled exercise catalog is valid")
        })
    }

    pub fn check_integrity(&self, anatomy: &AnatomyCatalog) -> Result<(), String> {
        let muscles: HashSet<&str> = anatomy
            .regions
            .iter()
            .map(|r| r.muscle_id.as_str())
            .collect();
        let ids: HashSet<&str> = self.exercises.iter().map(|e| e.id.as_str()).collect();
        if ids.len() != self.exercises.len() {
            return Err("ids de ejercicio duplicados".into());
        }
        for e in &self.exercises {
            let id = &e.id;
            if !is_kebab_case(id) || id.starts_with(CUSTOM_PREFIX) {
                return Err(format!("id inválido: {id}"));
            }
            if e.origin != ExerciseOrigin::Catalog || e.archived.is_some() || e.based_on.is_some() {
                return Err(format!("{id}: campos de ejercicio propio en el catálogo"));
            }
            let texts = [&e.name.es, &e.name.en, &e.description];
            if texts.iter().any(|t| t.trim().is_empty())
                || e.technique.is_empty()
                || e.requirements.is_empty()
                || e.technique
                    .iter()
                    .chain(&e.requirements)
                    .chain(&e.tips)
                    .any(|t| t.trim().is_empty())
            {
                return Err(format!("{id}: faltan textos"));
            }
            check_muscles(e, &muscles)?;
            check_media(e)?;
            check_clip(e)?;
            check_tutorials(e)?;
            check_coaching(e)?;
            if e.equipment.is_empty() || e.equipment.iter().any(|set| set.is_empty()) {
                return Err(format!("{id}: equipamiento vacío"));
            }
            check_kind(e)?;
            check_flexibility(e)?;
            for r in e
                .progressions
                .iter()
                .chain(&e.regressions)
                .chain(&e.variants)
            {
                if r == id || !ids.contains(r.as_str()) {
                    return Err(format!("{id}: referencia inexistente {r}"));
                }
            }
            if let Some(s) = &e.source {
                if !self.sources.contains_key(&s.id) || s.locator.trim().is_empty() {
                    return Err(format!("{id}: fuente desconocida"));
                }
            }
            if e.is_deprecated() {
                match &e.replaced_by {
                    Some(r) if ids.contains(r.as_str()) && r != id => {}
                    _ => return Err(format!("{id}: obsoleto sin sustituto válido")),
                }
            }
        }
        Ok(())
    }
}

/// How each kind is recorded: isometric always in seconds and strength in repetitions.
/// Mobility and plyometrics choose per exercise, never carry RIR and bring advice; the
/// app never proposes plyometrics by itself.
fn check_kind(e: &Exercise) -> Result<(), String> {
    let id = &e.id;
    let timed = e.is_timed();
    let kind = e.prescription_kind;
    if e.is_strength() {
        return if timed == (kind == PrescriptionKind::Isometric) {
            Ok(())
        } else {
            Err(format!(
                "{id}: isométrico y registro por tiempo no coinciden"
            ))
        };
    }
    if timed == e.tracking.contains(&TrackingField::Reps) {
        return Err(format!("{id}: se registra por tiempo o por repeticiones"));
    }
    if e.tracking.contains(&TrackingField::Rir) || e.tracking.contains(&TrackingField::Rpe) {
        return Err(format!("{id}: movilidad y pliometría no llevan RIR ni RPE"));
    }
    if e.tips.len() < 2 {
        return Err(format!("{id}: faltan consejos"));
    }
    if (kind == PrescriptionKind::Mobility) != (e.pattern == MovementPattern::Mobility) {
        return Err(format!("{id}: patrón y tipo de movilidad no coinciden"));
    }
    if kind == PrescriptionKind::Plyometric && !e.is_only_on_request() {
        return Err(format!("{id}: la pliometría solo se añade a petición"));
    }
    if kind == PrescriptionKind::Plyometric && e.requirements.is_empty() {
        return Err(format!("{id}: falta qué hay que dominar antes"));
    }
    Ok(())
}

/// Execution images: either one `single` image or `start` (+ optional `end`), files under
/// `<exercise_id>/`, allowed licence, https links, full credit and a note for variants.
pub(super) fn check_media(e: &Exercise) -> Result<(), String> {
    if e.media.is_empty() {
        return Ok(());
    }
    let id = &e.id;
    let roles: Vec<MediaRole> = e.media.iter().map(|m| m.role).collect();
    let valid_roles = matches!(
        roles.as_slice(),
        [MediaRole::Single] | [MediaRole::Start] | [MediaRole::Start, MediaRole::End]
    );
    if !valid_roles {
        return Err(format!("{id}: imágenes con papeles inválidos"));
    }
    for m in &e.media {
        let expected = format!("{id}/{}.webp", m.role.as_id());
        if m.file != expected {
            return Err(format!("{id}: archivo de imagen inesperado {}", m.file));
        }
        check_credit(id, &m.credit, ALLOWED_MEDIA_LICENSES)?;
        let has_note = m.note_es.as_deref().is_some_and(|n| !n.trim().is_empty());
        if (m.match_kind == MediaMatch::Similar) != has_note {
            return Err(format!(
                "{id}: la nota solo y siempre en imágenes de variante"
            ));
        }
    }
    Ok(())
}

/// Allowed licence, https links and who, where from and what was changed.
fn check_credit(id: &str, c: &MediaCredit, licenses: &[&str]) -> Result<(), String> {
    if !licenses.contains(&c.license.as_str()) {
        return Err(format!("{id}: licencia no permitida {}", c.license));
    }
    if !c.source_url.starts_with("https://") || !c.license_url.starts_with("https://") {
        return Err(format!("{id}: enlaces de la atribución sin https"));
    }
    if [&c.creator, &c.source_name, &c.changes]
        .iter()
        .any(|t| t.trim().is_empty())
    {
        return Err(format!("{id}: atribución incompleta"));
    }
    Ok(())
}

pub(super) fn check_clip(e: &Exercise) -> Result<(), String> {
    let Some(clip) = &e.clip else { return Ok(()) };
    if clip.file != format!("{}/clip.mp4", e.id) {
        return Err(format!(
            "{}: archivo de clip inesperado {}",
            e.id, clip.file
        ));
    }
    check_credit(&e.id, &clip.credit, ALLOWED_CLIP_LICENSES)
}

/// Every tutorial is well formed, there is a main one before any other and none is repeated.
pub(super) fn check_tutorials(e: &Exercise) -> Result<(), String> {
    let id = &e.id;
    if e.tutorial.is_none() && !e.more_tutorials.is_empty() {
        return Err(format!("{id}: más tutoriales sin uno principal"));
    }
    let mut seen = HashSet::new();
    for t in e.tutorials() {
        check_tutorial(id, t)?;
        if !seen.insert(&t.youtube_id) {
            return Err(format!("{id}: tutorial repetido {}", t.youtube_id));
        }
    }
    Ok(())
}

fn check_tutorial(id: &str, t: &Tutorial) -> Result<(), String> {
    if !is_youtube_id(&t.youtube_id) {
        return Err(format!("{id}: id de YouTube mal formado {}", t.youtube_id));
    }
    if t.title.trim().is_empty() || t.channel.trim().is_empty() {
        return Err(format!("{id}: tutorial sin título o canal"));
    }
    if !["es", "en"].contains(&t.lang.as_str()) {
        return Err(format!("{id}: idioma de tutorial desconocido {}", t.lang));
    }
    if CivilDate::parse(&t.reviewed_on).is_none() {
        return Err(format!(
            "{id}: fecha de revisión no válida {}",
            t.reviewed_on
        ));
    }
    Ok(())
}

/// Two or three mistakes with their fix, and no empty text. Plyometrics always bring it.
fn check_coaching(e: &Exercise) -> Result<(), String> {
    let id = &e.id;
    let Some(c) = &e.coaching else {
        return if e.prescription_kind == PrescriptionKind::Plyometric {
            Err(format!("{id}: falta cómo hacerlo bien"))
        } else {
            Ok(())
        };
    };
    if !(2..=3).contains(&c.mistakes.len()) {
        return Err(format!("{id}: hacen falta dos o tres errores típicos"));
    }
    if c.mistakes
        .iter()
        .flat_map(|m| [&m.wrong, &m.fix])
        .chain([&c.check, &c.advance])
        .chain(&c.on_court)
        .any(|t| t.trim().is_empty())
    {
        return Err(format!("{id}: cómo hacerlo bien tiene textos vacíos"));
    }
    Ok(())
}

/// At least one primary, known muscles, each muscle once, with function text.
pub(super) fn check_muscles(e: &Exercise, muscles: &HashSet<&str>) -> Result<(), String> {
    let mut seen = HashSet::new();
    for m in &e.muscles {
        if !muscles.contains(m.muscle_id.as_str()) {
            return Err(format!("{}: músculo desconocido {}", e.id, m.muscle_id));
        }
        if !seen.insert(m.muscle_id.as_str()) {
            return Err(format!("{}: músculo repetido {}", e.id, m.muscle_id));
        }
        if e.origin == ExerciseOrigin::Catalog
            && m.function.as_deref().is_none_or(|f| f.trim().is_empty())
        {
            return Err(format!("{}: falta la función de {}", e.id, m.muscle_id));
        }
    }
    if !e
        .muscles
        .iter()
        .any(|m| m.participation == Participation::Primary)
    {
        return Err(format!("{}: sin músculo principal", e.id));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::{EquipmentKind, Participation};

    fn catalog() -> &'static ExerciseCatalog {
        ExerciseCatalog::bundled()
    }

    /// The 14 groups of the request, as muscle ids (see proposal.md, assumptions).
    const GROUPS: &[(&str, &[&str])] = &[
        ("pectoral", &["pectoralis-major"]),
        ("espalda", &["latissimus-dorsi", "trapezius", "rhomboids"]),
        (
            "hombros",
            &["deltoid-anterior", "deltoid-lateral", "deltoid-posterior"],
        ),
        ("bíceps", &["biceps-brachii", "brachialis"]),
        ("tríceps", &["triceps-brachii"]),
        ("antebrazos", &["forearm-flexors", "forearm-extensors"]),
        ("abdominales", &["rectus-abdominis", "obliques"]),
        ("core", &["transversus-abdominis", "erector-spinae"]),
        ("glúteos", &["gluteus-maximus"]),
        ("cuádriceps", &["quadriceps"]),
        ("isquiotibiales", &["hamstrings"]),
        ("aductores", &["adductors"]),
        ("abductores", &["gluteus-medius"]),
        ("gemelos", &["gastrocnemius", "soleus"]),
        ("tibial anterior", &["tibialis-anterior"]),
    ];

    #[test]
    fn bundled_catalog_is_valid() {
        assert!(catalog().exercises.len() >= 339);
    }

    #[test]
    fn every_group_has_three_exercises_with_a_primary_muscle() {
        for (group, muscles) in GROUPS {
            let n = catalog()
                .exercises
                .iter()
                .filter(|e| {
                    muscles
                        .iter()
                        .any(|m| e.participation_of(m) == Some(Participation::Primary))
                })
                .count();
            assert!(n >= 3, "{group}: {n} ejercicios");
        }
    }

    #[test]
    fn every_requested_equipment_is_used() {
        use EquipmentKind::*;
        for kind in [
            Barbell, Dumbbell, Machine, Cable, Bodyweight, Kettlebell, Band,
        ] {
            assert!(
                catalog()
                    .exercises
                    .iter()
                    .any(|e| e.equipment.iter().any(|s| s.contains(&kind))),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn unknown_reference_is_rejected() {
        let mut c = catalog().clone();
        c.exercises[0].variants.push("no-such-exercise".into());
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());
    }

    #[test]
    fn duplicate_muscle_and_missing_primary_are_rejected() {
        let mut c = catalog().clone();
        let first = c.exercises[0].muscles[0].clone();
        c.exercises[0].muscles.push(first);
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());

        let mut c = catalog().clone();
        for m in &mut c.exercises[0].muscles {
            m.participation = Participation::Secondary;
        }
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());
    }

    #[test]
    fn custom_prefix_is_reserved() {
        let mut c = catalog().clone();
        c.exercises[0].id = "custom-abc".into();
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());
    }

    #[test]
    fn deprecated_needs_an_existing_replacement() {
        let mut c = catalog().clone();
        c.exercises[0].deprecated = Some(true);
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());
        c.exercises[0].replaced_by = Some(c.exercises[1].id.clone());
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_ok());
    }

    #[test]
    fn unknown_muscle_is_rejected() {
        let mut c = catalog().clone();
        c.exercises[0].muscles[0].muscle_id = "pectoralis-minor".into();
        assert!(c.check_integrity(AnatomyCatalog::bundled()).is_err());
    }

    #[test]
    fn bench_press_sheet_is_complete() {
        let e = catalog().exercise("barbell-bench-press").unwrap();
        assert_eq!(
            e.participation_of("pectoralis-major"),
            Some(Participation::Primary)
        );
        assert_eq!(
            e.participation_of("triceps-brachii"),
            Some(Participation::Secondary)
        );
        assert!(!e.variants.is_empty() && !e.regressions.is_empty());
        assert!(e.source.is_some());
    }

    #[test]
    fn no_emg_numbers_or_rankings_in_texts() {
        for e in &catalog().exercises {
            let mut texts = vec![e.description.clone()];
            texts.extend(e.technique.iter().chain(&e.tips).cloned());
            if let Some(c) = &e.coaching {
                texts.extend(
                    c.mistakes
                        .iter()
                        .flat_map(|m| [m.wrong.clone(), m.fix.clone()]),
                );
                texts.extend([c.check.clone(), c.advance.clone()]);
                texts.extend(c.on_court.clone());
            }
            texts.extend(e.muscles.iter().filter_map(|m| m.function.clone()));
            texts.extend(e.flexibility.iter().map(|m| m.how.clone()));
            for t in texts {
                let l = t.to_lowercase();
                assert!(
                    !l.contains("evita lesiones")
                        && !l.contains("previene")
                        && !l.contains('%')
                        && !l.contains("emg")
                        && !l.contains("mejor ejercicio"),
                    "{}: {t}",
                    e.id
                );
            }
        }
    }

    fn media_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/exercises/media")
    }

    #[test]
    fn every_media_file_exists_and_every_file_is_referenced() {
        let mut referenced = HashSet::new();
        for e in &catalog().exercises {
            for m in &e.media {
                assert!(
                    media_dir().join(&m.file).is_file(),
                    "{}: falta {}",
                    e.id,
                    m.file
                );
                referenced.insert(m.file.clone());
            }
            if let Some(c) = &e.clip {
                assert!(media_dir().join(&c.file).is_file(), "falta {}", c.file);
                referenced.insert(c.file.clone());
            }
        }
        let mut on_disk = HashSet::new();
        for dir in std::fs::read_dir(media_dir()).unwrap() {
            let dir = dir.unwrap().path();
            if !dir.is_dir() {
                continue;
            }
            for f in std::fs::read_dir(&dir).unwrap() {
                let f = f.unwrap().path();
                let rel = f
                    .strip_prefix(media_dir())
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                on_disk.insert(rel);
            }
        }
        assert_eq!(on_disk, referenced, "medios sin referenciar o ausentes");
    }

    #[test]
    fn media_stays_small() {
        let mut images = 0;
        for dir in std::fs::read_dir(media_dir()).unwrap() {
            let dir = dir.unwrap().path();
            if !dir.is_dir() {
                continue;
            }
            for f in std::fs::read_dir(&dir).unwrap() {
                let f = f.unwrap();
                let len = f.metadata().unwrap().len();
                if f.path().extension().is_some_and(|x| x == "mp4") {
                    assert!(len <= 300 * 1024, "{:?}: {len} bytes", f.path());
                } else {
                    images += len;
                }
            }
        }
        assert!(images <= 5 * 1024 * 1024, "{images} bytes");
    }

    /// Ids of the 339 exercises already published: an id never disappears, because the
    /// user's history points to it.
    const PUBLISHED_IDS: &str = include_str!("published_ids.txt");
    /// The first lines of the list are the original catalogue, with looser rules.
    const ORIGINAL: usize = 156;
    /// From this line on, and in what is added later, the app never proposes an exercise by
    /// itself.
    const ON_REQUEST_FROM: usize = 237;

    #[test]
    fn published_ids_are_kept() {
        let ids: Vec<&str> = PUBLISHED_IDS.lines().collect();
        assert_eq!(ids.len(), 339);
        for id in ids {
            assert!(catalog().exercise(id).is_some(), "{id}");
        }
    }

    #[test]
    fn exercises_added_later_are_complete() {
        let new: Vec<_> = catalog()
            .exercises
            .iter()
            .filter(|e| !PUBLISHED_IDS.lines().take(ORIGINAL).any(|id| id == e.id))
            .collect();
        let of = |k| new.iter().filter(|e| e.prescription_kind == k).count();
        assert!(of(PrescriptionKind::Mobility) >= 35);
        assert!(of(PrescriptionKind::Plyometric) >= 29);
        for e in new {
            assert!(!e.media.is_empty(), "{}: sin imagen", e.id);
            assert!(e.tutorial.is_some(), "{}: sin tutorial", e.id);
            assert!(
                !(e.regressions.is_empty() && e.variants.is_empty() && e.progressions.is_empty()),
                "{}: sin alternativa",
                e.id
            );
            assert!(e.technique.len() >= 3, "{}", e.id);
        }
    }

    #[test]
    fn every_exercise_has_a_clip_or_a_tutorial() {
        for e in &catalog().exercises {
            assert!(e.clip.is_some() || e.tutorial.is_some(), "{}", e.id);
        }
    }

    #[test]
    fn exercises_added_since_then_are_only_added_on_request() {
        let new: Vec<_> = catalog()
            .exercises
            .iter()
            .filter(|e| {
                !PUBLISHED_IDS
                    .lines()
                    .take(ON_REQUEST_FROM)
                    .any(|id| id == e.id)
            })
            .collect();
        assert_eq!(new.len(), 102);
        for e in new {
            assert!(e.is_only_on_request(), "{}", e.id);
            assert!(e.tips.len() >= 2, "{}: sin consejos", e.id);
        }
    }

    #[test]
    fn common_exercises_have_a_second_tutorial() {
        let with_two = |e: &&Exercise| e.tutorials().count() >= 2;
        let count = catalog().exercises.iter().filter(with_two).count();
        assert!(count >= 60, "{count} fichas con dos tutoriales");
        for id in ["barbell-back-squat", "barbell-bench-press", "push-up"] {
            assert!(with_two(&catalog().exercise(id).unwrap()), "{id}");
        }
    }

    #[test]
    fn every_catalog_exercise_has_an_image() {
        for e in &catalog().exercises {
            assert!(!e.media.is_empty(), "{}: sin imagen", e.id);
        }
        let bench = catalog().exercise("barbell-bench-press").unwrap();
        assert_eq!(bench.media.len(), 2);
        assert_eq!(bench.media[0].credit.license, "CC BY-SA 4.0");
        let own = &catalog().exercise("heel-walk").unwrap().media[0].credit;
        assert_eq!(own.creator, "Body OS");
    }

    #[test]
    fn flexibility_marks_are_checked() {
        for (field, value, expected) in [
            ("zones", serde_json::json!([]), "sin zona"),
            ("zones", serde_json::json!(["hips", "hips"]), "repetida"),
            ("zones", serde_json::json!(["knees"]), "unknown variant"),
            ("how", serde_json::json!(" "), "cómo hacerlo"),
            ("role", serde_json::json!("stretch"), "por tiempo"),
        ] {
            let err = with_exercise("cossack-squat", |e| e["flexibility"][field] = value.clone())
                .unwrap_err();
            assert!(err.contains(expected), "{field}: {err}");
        }
    }

    fn with_media(edit: impl FnOnce(&mut serde_json::Value)) -> Result<ExerciseCatalog, String> {
        with_exercise("barbell-bench-press", edit)
    }

    fn with_exercise(
        id: &str,
        edit: impl FnOnce(&mut serde_json::Value),
    ) -> Result<ExerciseCatalog, String> {
        let mut v: serde_json::Value = serde_json::from_str(CATALOG_JSON).unwrap();
        let e = v["exercises"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|e| e["id"] == id)
            .unwrap();
        edit(e);
        ExerciseCatalog::from_json(&v.to_string(), AnatomyCatalog::bundled())
    }

    #[test]
    fn mobility_and_plyometrics_are_checked() {
        let err = with_exercise("cat-cow", |e| e["tips"] = serde_json::json!([])).unwrap_err();
        assert!(err.contains("consejos"), "{err}");
        let err = with_exercise("cat-cow", |e| {
            e["tracking"] = serde_json::json!(["reps", "duration_s"])
        })
        .unwrap_err();
        assert!(err.contains("por tiempo o por repeticiones"), "{err}");
        let err = with_exercise("box-jump", |e| {
            e["tracking"] = serde_json::json!(["reps", "rir"])
        })
        .unwrap_err();
        assert!(err.contains("no llevan RIR"), "{err}");
        let err = with_exercise("box-jump", |e| {
            e["only_on_request"] = serde_json::Value::Bool(false)
        })
        .unwrap_err();
        assert!(err.contains("a petición"), "{err}");
        let err = with_exercise("cat-cow", |e| e["pattern"] = "rotation".into()).unwrap_err();
        assert!(err.contains("patrón"), "{err}");
    }

    #[test]
    fn rejects_disallowed_license() {
        let err = with_media(|e| e["media"][0]["credit"]["license"] = "All rights reserved".into())
            .unwrap_err();
        assert!(err.contains("licencia"), "{err}");
    }

    #[test]
    fn rejects_repeated_roles_and_wrong_files() {
        let err = with_media(|e| e["media"][1]["role"] = "start".into()).unwrap_err();
        assert!(err.contains("papeles"), "{err}");
        let err = with_media(|e| e["media"][0]["file"] = "other/start.webp".into()).unwrap_err();
        assert!(err.contains("archivo"), "{err}");
    }

    #[test]
    fn rejects_http_links_and_similar_without_note() {
        let err = with_media(|e| {
            e["media"][0]["credit"]["source_url"] = "http://example.org/x.png".into()
        })
        .unwrap_err();
        assert!(err.contains("https"), "{err}");
        let err = with_media(|e| e["media"][0]["match"] = "similar".into()).unwrap_err();
        assert!(err.contains("nota"), "{err}");
    }

    #[test]
    fn main_lifts_have_a_clip_and_common_exercises_a_tutorial() {
        let c = catalog();
        for id in ["barbell-back-squat", "barbell-bench-press", "pull-up"] {
            let clip = c.exercise(id).unwrap().clip.as_ref().unwrap();
            assert_eq!(clip.credit.license, "CC BY 3.0");
        }
        let with = c.exercises.iter().filter(|e| e.tutorial.is_some()).count();
        assert!(with >= 50, "{with} fichas con tutorial");
    }

    #[test]
    fn plyometrics_have_their_own_clip_and_say_how_to_do_it_well() {
        let of_kind = |e: &&Exercise| e.prescription_kind == PrescriptionKind::Plyometric;
        for e in catalog().exercises.iter().filter(of_kind) {
            let clip = e
                .clip
                .as_ref()
                .unwrap_or_else(|| panic!("{}: sin clip", e.id));
            assert_eq!(clip.credit.creator, "Body OS", "{}", e.id);
            assert_eq!(clip.credit.license, "CC BY-SA 4.0", "{}", e.id);
            assert!(e.coaching.is_some() && e.technique.len() >= 4, "{}", e.id);
        }
        let bound = catalog().exercise("lateral-bound").unwrap();
        assert!(bound.coaching.as_ref().unwrap().on_court.is_some());
    }

    #[test]
    fn rejects_incomplete_coaching() {
        let edit = |f: fn(&mut serde_json::Value)| with_exercise("box-jump", f).unwrap_err();
        let err = edit(|e| {
            e.as_object_mut().unwrap().remove("coaching");
        });
        assert!(err.contains("cómo hacerlo bien"), "{err}");
        let err = edit(|e| {
            e["coaching"]["mistakes"]
                .as_array_mut()
                .unwrap()
                .truncate(1);
        });
        assert!(err.contains("errores"), "{err}");
        let err = edit(|e| e["coaching"]["check"] = " ".into());
        assert!(err.contains("vacíos"), "{err}");
    }

    #[test]
    fn rejects_repeated_or_malformed_second_tutorials() {
        let err = with_media(|e| e["more_tutorials"][0] = e["tutorial"].clone()).unwrap_err();
        assert!(err.contains("repetido"), "{err}");
        let err =
            with_media(|e| e["more_tutorials"][0]["youtube_id"] = "corto".into()).unwrap_err();
        assert!(err.contains("YouTube"), "{err}");
        let err = with_media(|e| {
            e.as_object_mut().unwrap().remove("tutorial");
        })
        .unwrap_err();
        assert!(err.contains("principal"), "{err}");
    }

    #[test]
    fn rejects_malformed_tutorials_and_clips() {
        for bad in ["corto", "con espacio", "<script>abc", "demasiadolargo"] {
            let err = with_media(|e| e["tutorial"]["youtube_id"] = bad.into()).unwrap_err();
            assert!(err.contains("YouTube"), "{err}");
        }
        let err = with_media(|e| e["tutorial"]["reviewed_on"] = "ayer".into()).unwrap_err();
        assert!(err.contains("fecha"), "{err}");
        let err = with_media(|e| e["tutorial"]["channel"] = " ".into()).unwrap_err();
        assert!(err.contains("canal"), "{err}");
        let err = with_media(|e| e["clip"]["file"] = "../clip.mp4".into()).unwrap_err();
        assert!(err.contains("clip"), "{err}");
        let err = with_media(|e| e["clip"]["credit"]["license"] = "Pexels".into()).unwrap_err();
        assert!(err.contains("licencia"), "{err}");
    }
}
