//! Setting Comida up: what is asked, the daily target and bringing the data of Food OS.

use body_os_domain::profile::{Sex, UserProfile};
use body_os_food::db::repo::{self, DailyTargetsVersion};
use body_os_food::domain::cooking::PrepTime;
use body_os_food::domain::foods::{Allergen, DietaryPattern};
use body_os_food::domain::meals::MealInput;
use body_os_food::domain::profile::{
    ActivityLevel, DailyActivity, Goal, Goals, LengthUnit, MassUnit, Profile, Sex as FoodSex,
};
use body_os_food::domain::starter::{schedule, MEAL_COUNTS};
use body_os_food::error::{AppError as EngineError, AppResult as EngineResult};
use body_os_food::rusqlite::Connection;
use body_os_food::setup as rules;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

use super::store::FoodDataStatus;
use crate::commands::AppState;
use crate::error::{AppError, AppErrorKind};

const ADULTS_ONLY: &str = "Los objetivos de Comida son solo para personas adultas. Si tienes menos de 18 años, consulta con un profesional sanitario qué necesitas comer.";
const ADULT_AGE: u8 = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FoodStatus {
    /// Its data cannot be opened; `message` says why.
    Unavailable,
    AdultsOnly,
    NeedsSetup,
    Ready,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct MealTime {
    pub name: String,
    /// `HH:MM`, local time.
    pub time: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FoodTarget {
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
    pub carbs_g: Option<f64>,
    pub fat_g: Option<f64>,
}

impl From<&DailyTargetsVersion> for FoodTarget {
    fn from(t: &DailyTargetsVersion) -> Self {
        let v = &t.targets.values;
        Self {
            energy_kcal: v.energy_kcal,
            protein_g: v.protein_g,
            carbs_g: v.carbs_g,
            fat_g: v.fat_g,
        }
    }
}

/// What the user answered, to show it again and change it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FoodSettings {
    pub goal: Goal,
    pub activity_level: ActivityLevel,
    pub pattern: DietaryPattern,
    pub allergens: Vec<Allergen>,
    /// What else is never proposed and came with the data of Food OS, in words.
    pub also_excluded: Vec<String>,
    pub meals: Vec<MealTime>,
    pub cooking_time: PrepTime,
    pub repeat_meals: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FoodState {
    pub status: FoodStatus,
    pub message: Option<String>,
    pub data: FoodDataStatus,
    /// There is data of Food OS on this computer and nothing here yet.
    pub adoptable: bool,
    pub settings: Option<FoodSettings>,
    pub target: Option<FoodTarget>,
    /// The meals of a day the setup offers, one list per number of meals.
    pub schedules: Vec<Vec<MealTime>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct FoodTargetPreview {
    pub suggested_kcal: f64,
    pub suggested_protein_g: f64,
    pub energy_kcal: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    /// How the suggestion was calculated, one sentence for each step.
    pub how: Vec<String>,
    pub warnings: Vec<String>,
}

impl From<rules::TargetPreview> for FoodTargetPreview {
    fn from(p: rules::TargetPreview) -> Self {
        Self {
            suggested_kcal: p.suggested_kcal,
            suggested_protein_g: p.suggested_protein_g,
            energy_kcal: p.macros.energy_kcal,
            protein_g: p.macros.protein_g,
            carbs_g: p.macros.carbs_g,
            fat_g: p.macros.fat_g,
            how: p.how,
            warnings: p.warnings,
        }
    }
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct FoodSetupInput {
    pub goal: Goal,
    pub activity_level: ActivityLevel,
    pub energy_kcal: f64,
    pub protein_g: f64,
    pub pattern: DietaryPattern,
    pub allergens: Vec<Allergen>,
    /// Time of each meal, `HH:MM`, in order.
    pub meal_times: Vec<String>,
    pub cooking_time: PrepTime,
    pub repeat_meals: bool,
}

/// The profile of the engine with the body data of the app; what only Food knows is kept.
fn merged(own: Option<Profile>, p: &UserProfile) -> Profile {
    let base = own.unwrap_or(Profile {
        nickname: String::new(),
        age_years: 0,
        sex: None,
        height_cm: 0.0,
        weight_kg: 0.0,
        target_weight_kg: None,
        waist_cm: None,
        activity_level: ActivityLevel::SedentaryLight,
        occupation: None,
        daily_activity: DailyActivity::Mixed,
        training_days_per_week: 0,
        strength_training: true,
        weight_goal: rules::weight_goal(Goal::WeightMaintenance),
        mass_unit: MassUnit::Kg,
        length_unit: LengthUnit::Cm,
    });
    Profile {
        nickname: p.display_name.trim().chars().take(40).collect(),
        age_years: u32::from(p.age_years),
        sex: p.sex.map(|s| match s {
            Sex::Female => FoodSex::Female,
            Sex::Male => FoodSex::Male,
        }),
        height_cm: (p.height_m * 1000.0).round() / 10.0,
        weight_kg: p.body_mass_kg,
        training_days_per_week: p.available_days.len() as u32,
        // The days of the profile are the ones of its strength plan.
        strength_training: !p.available_days.is_empty(),
        ..base
    }
}

fn is_set_up(conn: &Connection) -> EngineResult<bool> {
    Ok(repo::get_step(conn)?.1.is_some())
}

fn times(meals: &[MealInput]) -> Vec<MealTime> {
    meals
        .iter()
        .map(|m| MealTime {
            name: m.name.clone(),
            time: m.time_hhmm.clone(),
        })
        .collect()
}

fn settings(conn: &Connection) -> EngineResult<Option<FoodSettings>> {
    let (Some(goals), Some(profile), Some(cooking)) = (
        repo::get_goals(conn)?,
        repo::get_profile(conn)?,
        repo::get_cooking(conn)?,
    ) else {
        return Ok(None);
    };
    let restrictions = repo::get_restrictions(conn)?;
    Ok(Some(FoodSettings {
        goal: goals.primary,
        activity_level: profile.activity_level,
        pattern: restrictions.pattern.pattern,
        allergens: restrictions.allergies.allergens,
        also_excluded: rules::other_restrictions(conn)?,
        meals: times(&repo::get_meal_inputs(conn)?),
        cooking_time: cooking.max_prep_time,
        repeat_meals: cooking.repeat_meals_ok,
    }))
}

/// The meals of the day at `at`. With as many as now, they keep their names and shares.
fn meals_at(conn: &Connection, at: &[String]) -> EngineResult<Vec<MealInput>> {
    let own = repo::get_meal_inputs(conn)?;
    if own.is_empty() || own.len() != at.len() {
        return schedule(at.len(), Some(at));
    }
    if at.windows(2).any(|w| w[0] >= w[1]) {
        return Err(EngineError::validation(
            "mealTimes",
            "Las horas de las comidas tienen que ir en orden.",
        ));
    }
    Ok(own
        .into_iter()
        .zip(at)
        .map(|(m, t)| MealInput {
            time_hhmm: t.clone(),
            ..m
        })
        .collect())
}

impl AppState {
    fn food_owner(&self) -> Result<UserProfile, AppError> {
        self.get_user_profile()?
            .ok_or_else(|| AppError::unavailable("Completa antes tu perfil."))
    }

    /// Copies the body data of the profile to the food database, if they changed. The target
    /// does not change: Nutrición offers to calculate it again.
    pub(super) fn sync_food_profile(&self) -> Result<(), AppError> {
        let owner = self.food_owner()?;
        self.food(|c| {
            let Some(own) = repo::get_profile(c)? else {
                return Ok(());
            };
            match rules::sync_profile(c, merged(Some(own), &owner)) {
                // Out of the ranges of the engine: the last valid data stay.
                Ok(_) | Err(EngineError::Validation { .. }) => Ok(()),
                Err(e) => Err(e),
            }
        })
    }

    /// `true` when Comida is set up and the profile is of an adult.
    pub(crate) fn food_ready(&self) -> Result<bool, AppError> {
        Ok(self
            .get_user_profile()?
            .is_some_and(|p| p.age_years >= ADULT_AGE)
            && self.food(|c| is_set_up(c))?)
    }

    pub fn get_food_state(&self) -> Result<FoodState, AppError> {
        let mut out = FoodState {
            status: FoodStatus::Unavailable,
            message: None,
            data: FoodDataStatus::Failed,
            adoptable: false,
            settings: None,
            target: None,
            schedules: MEAL_COUNTS
                .iter()
                .filter_map(|n| schedule(*n, None).ok())
                .map(|m| times(&m))
                .collect(),
        };
        let read = self.food(|c| {
            Ok((
                is_set_up(c)?,
                settings(c)?,
                repo::current_targets(c)?.as_ref().map(FoodTarget::from),
            ))
        });
        let (done, settings, target) = match read {
            Ok(x) => x,
            Err(e) if e.kind == AppErrorKind::Unavailable => {
                out.message = Some(e.message);
                return Ok(out);
            }
            Err(e) => return Err(e),
        };
        let store = self.food_store()?;
        out.data = store.data();
        if self.food_owner()?.age_years < ADULT_AGE {
            out.status = FoodStatus::AdultsOnly;
            out.message = Some(ADULTS_ONLY.into());
        } else if done {
            out.status = FoodStatus::Ready;
            out.settings = settings;
            out.target = target;
        } else {
            out.status = FoodStatus::NeedsSetup;
            out.adoptable = store.can_adopt();
        }
        Ok(out)
    }

    fn require_adult(&self) -> Result<UserProfile, AppError> {
        let p = self.food_owner()?;
        if p.age_years < ADULT_AGE {
            return Err(AppError {
                kind: AppErrorKind::Validation,
                field: Some("age_years".into()),
                message: ADULTS_ONLY.into(),
            });
        }
        Ok(p)
    }

    pub fn adopt_food_data(&self) -> Result<FoodState, AppError> {
        self.require_adult()?;
        self.food_store()?.adopt(|c| {
            if is_set_up(c)? {
                return Err(AppError::stale(
                    "Comida ya tiene tus datos: no se han copiado los de Food OS.",
                ));
            }
            Ok(())
        })?;
        self.sync_food_profile()?;
        self.get_food_state()
    }

    /// The target for these answers, with the chosen energy and protein or the suggested ones.
    pub fn preview_food_target(
        &self,
        goal: Goal,
        activity_level: ActivityLevel,
        energy_kcal: Option<f64>,
        protein_g: Option<f64>,
    ) -> Result<FoodTargetPreview, AppError> {
        let owner = self.require_adult()?;
        self.food(|c| {
            let profile = Profile {
                activity_level,
                weight_goal: rules::weight_goal(goal),
                ..merged(repo::get_profile(c)?, &owner)
            }
            .validated()?;
            let goals = Goals {
                primary: goal,
                secondary: vec![],
            };
            Ok(rules::preview_target(&profile, &goals, energy_kcal, protein_g)?.into())
        })
    }

    /// Saves every answer at once, the first time or to change them.
    pub fn complete_food_setup(&self, input: FoodSetupInput) -> Result<FoodState, AppError> {
        let owner = self.require_adult()?;
        self.food(|c| {
            let profile = Profile {
                activity_level: input.activity_level,
                weight_goal: rules::weight_goal(input.goal),
                ..merged(repo::get_profile(c)?, &owner)
            };
            let meals = meals_at(c, &input.meal_times)?;
            rules::complete_setup(
                c,
                rules::SetupInput {
                    profile,
                    goal: input.goal,
                    energy_kcal: input.energy_kcal,
                    protein_g: input.protein_g,
                    pattern: input.pattern,
                    allergens: input.allergens,
                    meals,
                    max_prep_time: input.cooking_time,
                    repeat_meals: input.repeat_meals,
                },
            )
        })?;
        self.get_food_state()
    }

    /// A new version of the target; the days before today keep theirs.
    pub fn save_food_target(
        &self,
        energy_kcal: f64,
        protein_g: f64,
    ) -> Result<FoodTarget, AppError> {
        let owner = self.require_adult()?;
        self.food(|c| {
            let (Some(own), Some(goals)) = (repo::get_profile(c)?, repo::get_goals(c)?) else {
                return Err(EngineError::validation(
                    "goal",
                    "Configura antes Comida para tener un objetivo.",
                ));
            };
            let profile = merged(Some(own), &owner);
            rules::save_target(c, profile, goals.primary, energy_kcal, protein_g)?;
            repo::current_targets(c)?
                .as_ref()
                .map(FoodTarget::from)
                .ok_or_else(|| EngineError::State("target not saved".into()))
        })
    }
}

#[tauri::command(async)]
pub fn get_food_state(state: State<'_, AppState>) -> Result<FoodState, AppError> {
    state.get_food_state()
}

#[tauri::command(async)]
pub fn adopt_food_data(state: State<'_, AppState>) -> Result<FoodState, AppError> {
    state.adopt_food_data()
}

#[tauri::command(async)]
pub fn preview_food_target(
    state: State<'_, AppState>,
    goal: Goal,
    activity_level: ActivityLevel,
    energy_kcal: Option<f64>,
    protein_g: Option<f64>,
) -> Result<FoodTargetPreview, AppError> {
    state.preview_food_target(goal, activity_level, energy_kcal, protein_g)
}

#[tauri::command(async)]
pub fn complete_food_setup(
    state: State<'_, AppState>,
    setup: FoodSetupInput,
) -> Result<FoodState, AppError> {
    state.complete_food_setup(setup)
}

#[tauri::command(async)]
pub fn save_food_target(
    state: State<'_, AppState>,
    energy_kcal: f64,
    protein_g: f64,
) -> Result<FoodTarget, AppError> {
    state.save_food_target(energy_kcal, protein_g)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{allergic_to, answers, new_state, ready, MONDAY};
    use super::super::FoodStore;
    use super::*;
    use body_os_domain::profile::{GoalId, UserProfileInput};
    use body_os_food::db::open;
    use body_os_food::domain::planner::EntryStatus;
    use body_os_food::domain::recipes::RecipePreference;

    fn edit_profile(s: &AppState, f: impl FnOnce(&mut UserProfileInput)) {
        let p = s.get_user_profile().unwrap().unwrap();
        let mut input = UserProfileInput {
            display_name: p.display_name,
            age_years: p.age_years,
            sex: p.sex,
            height_m: p.height_m,
            body_mass_kg: p.body_mass_kg,
            waist_circumference_m: p.waist_circumference_m,
            training_experience: p.training_experience,
            equipment: p.equipment,
            goals: p.goals,
            primary_goal: p.primary_goal,
            available_days: p.available_days,
            preferred_session_duration_s: p.preferred_session_duration_s,
            max_session_duration_s: p.max_session_duration_s,
        };
        f(&mut input);
        s.save_user_profile(input, "t9").unwrap();
    }

    #[test]
    fn the_first_time_it_asks_and_nothing_is_saved_until_the_end() {
        let s = new_state(false);
        let st = s.get_food_state().unwrap();
        assert_eq!(st.status, FoodStatus::NeedsSetup);
        assert!(st.settings.is_none() && st.target.is_none() && !st.adoptable);
        let counts: Vec<usize> = st.schedules.iter().map(Vec::len).collect();
        assert_eq!(counts, [2, 3, 4, 5]);
        // The body data come from the profile; looking at the target saves nothing.
        let p = s
            .preview_food_target(
                Goal::WeightMaintenance,
                ActivityLevel::SedentaryLight,
                None,
                None,
            )
            .unwrap();
        assert!(p.how[0].starts_with("Gastas entre"), "sin sexo, un rango");
        assert_eq!(p.energy_kcal, p.suggested_kcal);
        assert_eq!(p.protein_g, 119.0, "1,6 g/kg × 74,5 kg");
        assert_eq!(s.get_food_state().unwrap(), st);

        let st = s.complete_food_setup(answers()).unwrap();
        assert_eq!(st.status, FoodStatus::Ready);
        let set = st.settings.unwrap();
        assert_eq!(set.meals.len(), 3);
        assert_eq!(set.meals[1].name, "Comida");
        assert_eq!(st.target.unwrap().energy_kcal, Some(2400.0));
    }

    #[test]
    fn a_low_energy_shows_its_warning_before_saving() {
        let s = new_state(false);
        let p = s
            .preview_food_target(
                Goal::FatLoss,
                ActivityLevel::SedentaryLight,
                Some(1200.0),
                None,
            )
            .unwrap();
        assert!(p.warnings.iter().any(|w| w.contains("metabolismo basal")));
        let e = s
            .preview_food_target(
                Goal::FatLoss,
                ActivityLevel::SedentaryLight,
                Some(90.0),
                None,
            )
            .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("energy_kcal"));
    }

    #[test]
    fn a_minor_gets_no_target() {
        let s = new_state(false);
        edit_profile(&s, |p| p.age_years = 17);
        let st = s.get_food_state().unwrap();
        assert_eq!(st.status, FoodStatus::AdultsOnly);
        assert!(st.message.unwrap().contains("profesional sanitario"));
        assert!(s.complete_food_setup(answers()).is_err());
        assert!(s.save_food_target(2400.0, 120.0).is_err());
        assert!(s
            .preview_food_target(Goal::FatLoss, ActivityLevel::Vigorous, None, None)
            .is_err());
        // Nor its data are used if the age was corrected later.
        let s = new_state(false);
        s.complete_food_setup(answers()).unwrap();
        edit_profile(&s, |p| p.age_years = 17);
        assert_eq!(s.get_food_state().unwrap().status, FoodStatus::AdultsOnly);
        assert!(!s.food_ready().unwrap());
        assert!(s.fill_meal_week(MONDAY, MONDAY, false, 0).is_err());
        assert!(s.get_nutrition_week(MONDAY).is_err());
    }

    #[test]
    fn a_bad_answer_saves_nothing() {
        let s = new_state(false);
        for times in [
            vec!["14:00", "08:30"],
            vec!["08:30"],
            vec!["08:30", "25:00"],
        ] {
            let mut a = answers();
            a.meal_times = times.into_iter().map(String::from).collect();
            assert!(s.complete_food_setup(a).is_err());
        }
        assert_eq!(s.get_food_state().unwrap().status, FoodStatus::NeedsSetup);
    }

    #[test]
    fn changing_the_answers_keeps_the_rest() {
        let s = new_state(false);
        s.complete_food_setup(answers()).unwrap();
        let mut a = allergic_to(vec![Allergen::Fish]);
        a.meal_times = vec!["07:15".into(), "13:30".into(), "20:45".into()];
        let set = s.complete_food_setup(a).unwrap().settings.unwrap();
        assert_eq!(set.allergens, [Allergen::Fish]);
        assert_eq!(
            set.meals
                .iter()
                .map(|m| m.time.as_str())
                .collect::<Vec<_>>(),
            ["07:15", "13:30", "20:45"]
        );
        let mut a = answers();
        a.meal_times = vec!["14:00".into(), "08:30".into(), "21:00".into()];
        let e = s.complete_food_setup(a).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("meal_times"));
    }

    #[test]
    fn a_new_weight_offers_another_target_without_changing_it() {
        let s = new_state(false);
        let p = s
            .preview_food_target(
                Goal::WeightMaintenance,
                ActivityLevel::SedentaryLight,
                None,
                None,
            )
            .unwrap();
        let mut a = answers();
        (a.energy_kcal, a.protein_g) = (p.energy_kcal, p.protein_g);
        s.complete_food_setup(a).unwrap();
        assert!(s
            .get_nutrition_week(MONDAY)
            .unwrap()
            .recalculation
            .is_none());
        std::thread::sleep(std::time::Duration::from_millis(5));
        edit_profile(&s, |p| p.body_mass_kg = 70.0);
        let w = s.get_nutrition_week(MONDAY).unwrap();
        let r = w.recalculation.unwrap();
        assert_eq!(r.before.protein_g, Some(119.0));
        assert_eq!(r.after.protein_g, 112.0);
        assert_eq!(w.target.unwrap().protein_g, Some(119.0));
        assert_eq!(
            s.get_food_state().unwrap().target.unwrap().energy_kcal,
            Some(p.energy_kcal)
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        let t = s
            .save_food_target(r.after.energy_kcal, r.after.protein_g)
            .unwrap();
        assert_eq!(t.protein_g, Some(112.0));
        assert!(s
            .get_nutrition_week(MONDAY)
            .unwrap()
            .recalculation
            .is_none());
    }

    #[test]
    fn without_its_database_comida_says_so_and_the_rest_works() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("food.sqlite3");
        std::fs::write(&path, "no es una base de datos").unwrap();
        let s = crate::plan::tests::state_with_profile(GoalId::Strength, 5400)
            .with_food(FoodStore::open(path, None));
        let st = s.get_food_state().unwrap();
        assert_eq!(st.status, FoodStatus::Unavailable);
        assert!(st.message.is_some());
        let w = s.get_week(MONDAY, MONDAY, "t").unwrap();
        assert_eq!(w.meals_status, crate::week::MealsStatus::Failed);
        assert!(w.meals.is_empty());
        assert!(s.get_calendar(MONDAY, "2026-12-21", MONDAY, "t").is_ok());
    }

    /// The age is corrected after setting Comida up: nothing else is saved.
    #[test]
    fn a_minor_changes_nothing() {
        let s = ready();
        let m = super::super::testing::plan(&s, MONDAY, 1, "lentil-stew", 1.0);
        let item = s.get_shopping_list(MONDAY).unwrap().items[0].id;
        edit_profile(&s, |p| p.age_years = 17);
        assert_eq!(s.get_food_state().unwrap().status, FoodStatus::AdultsOnly);
        assert!(s.move_meal(m.id, MONDAY, 900).is_err());
        assert!(s.update_meal(m.id, Some(2.0), None).is_err());
        assert!(s.log_meal(m.id).is_err());
        assert!(s.undo_meal_log(m.id).is_err());
        assert!(s.remove_meal(m.id).is_err());
        assert!(s.set_shopping_item(item, Some(true), None).is_err());
        assert!(s
            .set_recipe_preference("lentil-stew", Some(RecipePreference::Favorite))
            .is_err());
        assert!(s.confirm_ingredient_reviews(vec![]).is_err());
        assert!(s.complete_food_setup(answers()).is_err());
        assert!(s.save_food_target(2000.0, 100.0).is_err());
        edit_profile(&s, |p| p.age_years = 30);
        let w = s.get_week(MONDAY, MONDAY, "t").unwrap();
        assert_eq!(w.meals.len(), 1);
        assert_eq!((w.meals[0].start_min, w.meals[0].servings), (840, 1.0));
    }

    /// Food OS with one planned meal, one eaten and one preference.
    #[test]
    fn the_data_of_food_os_arrive_and_the_original_does_not_change() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("food-os.sqlite3");
        {
            let other = ready();
            // In Food OS the user weighed something else.
            edit_profile(&other, |p| p.body_mass_kg = 80.0);
            other.save_food_target(2222.0, 111.0).unwrap();
            other
                .set_recipe_preference("lentil-stew", Some(RecipePreference::Favorite))
                .unwrap();
            super::super::testing::plan(&other, MONDAY, 1, "lentil-stew", 1.5);
            let eaten =
                super::super::testing::plan(&other, MONDAY, 2, "salmon-teriyaki-plate", 1.0);
            other.log_meal(eaten.id).unwrap();
            other
                .food(|c| {
                    c.execute("VACUUM INTO ?1", [source.to_str().unwrap()])?;
                    Ok(())
                })
                .unwrap();
        }
        let before = std::fs::read(&source).unwrap();
        // The database of Comida exists, without foods and without answers.
        let path = dir.path().join("food.sqlite3");
        drop(open(&path).unwrap());
        let s = crate::plan::tests::state_with_profile(GoalId::Strength, 5400)
            .with_food(FoodStore::with_source(path, source.clone()));
        assert!(s.get_food_state().unwrap().adoptable);
        let st = s.adopt_food_data().unwrap();
        assert_eq!(st.status, FoodStatus::Ready);
        assert!(!st.adoptable);
        let meals = s.get_week(MONDAY, MONDAY, "t").unwrap().meals;
        assert_eq!(meals.len(), 2);
        assert_eq!((meals[0].servings, meals[0].start_min), (1.5, 840));
        assert_eq!(meals[0].status, EntryStatus::Planned);
        assert_eq!(meals[1].status, EntryStatus::Completed);
        let target = st.target.unwrap();
        assert_eq!(
            (target.energy_kcal, target.protein_g),
            (Some(2222.0), Some(111.0))
        );
        assert_eq!(
            s.get_recipe(Some("lentil-stew".into()), None, None)
                .unwrap()
                .preference,
            Some(RecipePreference::Favorite)
        );
        // The profile is the one of this app, here and in Comida.
        assert_eq!(s.get_user_profile().unwrap().unwrap().body_mass_kg, 74.5);
        let own = s.food(|c| repo::get_profile(c)).unwrap().unwrap();
        assert_eq!(own.weight_kg, 74.5);
        assert_eq!(std::fs::read(&source).unwrap(), before);
        // Only once.
        let e = s.adopt_food_data().unwrap_err();
        assert_eq!(e.kind, AppErrorKind::Stale);
        assert_eq!(s.get_week(MONDAY, MONDAY, "t").unwrap().meals.len(), 2);
    }

    #[test]
    fn damaged_or_newer_data_are_refused_and_it_can_start_from_zero() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("food-os.sqlite3");
        let path = dir.path().join("food.sqlite3");
        drop(open(&path).unwrap());
        std::fs::write(&source, "dañado").unwrap();
        let s = crate::plan::tests::state_with_profile(GoalId::Strength, 5400)
            .with_food(FoodStore::with_source(path, source.clone()));
        let e = s.adopt_food_data().unwrap_err();
        assert!(e.message.contains("dañados"), "{e:?}");
        std::fs::remove_file(&source).unwrap();
        body_os_food::rusqlite::Connection::open(&source)
            .unwrap()
            .pragma_update(None, "user_version", 999)
            .unwrap();
        let e = s.adopt_food_data().unwrap_err();
        assert!(e.message.contains("Actualiza Plan OS"), "{e:?}");
        assert_eq!(s.get_food_state().unwrap().status, FoodStatus::NeedsSetup);
        assert!(s.complete_food_setup(answers()).is_ok());
    }
}
