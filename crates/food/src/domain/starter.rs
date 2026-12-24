//! Horario de partida del alta: nombre, hora, tipo y parte del objetivo de cada comida del día.
//! *Criterio de producto* (heredado de Food OS), sin referencia científica: el usuario lo cambia.
use super::meals::{valid_hhmm, MealInput, MealType, NutrientValues};
use crate::error::{AppError, AppResult};

pub const MEAL_COUNTS: [usize; 4] = [2, 3, 4, 5];

type Row = (&'static str, &'static str, MealType, f64);

fn rows(count: usize) -> Option<&'static [Row]> {
    use MealType::*;
    Some(match count {
        2 => &[
            ("Comida", "14:00", MainMeal, 55.0),
            ("Cena", "21:00", Dinner, 45.0),
        ],
        3 => &[
            ("Desayuno", "08:30", Breakfast, 25.0),
            ("Comida", "14:00", MainMeal, 40.0),
            ("Cena", "21:00", Dinner, 35.0),
        ],
        4 => &[
            ("Desayuno", "08:30", Breakfast, 25.0),
            ("Comida", "14:00", MainMeal, 35.0),
            ("Merienda", "17:30", Snack, 10.0),
            ("Cena", "21:00", Dinner, 30.0),
        ],
        5 => &[
            ("Desayuno", "08:00", Breakfast, 20.0),
            ("Media mañana", "11:00", Snack, 10.0),
            ("Comida", "14:00", MainMeal, 35.0),
            ("Merienda", "17:30", Snack, 10.0),
            ("Cena", "21:00", Dinner, 25.0),
        ],
        _ => return None,
    })
}

/// Horario de `count` comidas. Con `times`, a esas horas: una por comida y en orden.
pub fn schedule(count: usize, times: Option<&[String]>) -> AppResult<Vec<MealInput>> {
    let rows =
        rows(count).ok_or_else(|| AppError::validation("meals", "Elige entre 2 y 5 comidas."))?;
    if let Some(t) = times {
        if t.len() != count {
            return Err(AppError::validation(
                "times",
                "Falta la hora de una comida.",
            ));
        }
        if let Some(i) = t.iter().position(|t| !valid_hhmm(t)) {
            return Err(AppError::validation(
                format!("times.{i}"),
                "Hora no válida (HH:MM).",
            ));
        }
        if t.windows(2).any(|w| w[0] >= w[1]) {
            return Err(AppError::validation(
                "times",
                "Las horas de las comidas tienen que ir en orden.",
            ));
        }
    }
    Ok(rows
        .iter()
        .enumerate()
        .map(|(i, (name, time, meal_type, share))| MealInput {
            name: (*name).into(),
            time_hhmm: times.map_or_else(|| (*time).into(), |t| t[i].clone()),
            meal_type: *meal_type,
            energy_share_pct: Some(*share),
            manual: NutrientValues::default(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_horario_reparte_todo_el_objetivo_y_va_en_orden() {
        for n in MEAL_COUNTS {
            let s = schedule(n, None).unwrap();
            assert_eq!(s.len(), n);
            let share: f64 = s.iter().filter_map(|m| m.energy_share_pct).sum();
            assert_eq!(share, 100.0, "{n}");
            assert!(s.windows(2).all(|w| w[0].time_hhmm < w[1].time_hhmm));
        }
        assert!(schedule(1, None).is_err() && schedule(6, None).is_err());
    }

    #[test]
    fn horas_del_usuario() {
        let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let s = schedule(2, Some(&t(&["13:15", "20:45"]))).unwrap();
        assert_eq!(s[1].time_hhmm, "20:45");
        assert!(schedule(2, Some(&t(&["13:15"]))).is_err());
        assert!(schedule(2, Some(&t(&["20:45", "13:15"]))).is_err());
        assert!(schedule(2, Some(&t(&["13:15", "25:00"]))).is_err());
    }
}
