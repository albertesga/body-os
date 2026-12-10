//! Sections of the monthly report (prompt 8, in its order) and where each dashboard
//! subdimension and each custom-metric category goes. The dashboard's versioned
//! dimension map stays the single source of which metric is where.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::assessment::MetricCategory;
use crate::dashboard::dimensions::DimensionId;

vocabulary!(
    ReportSectionId {
        Summary => "summary",
        Training => "training",
        Adherence => "adherence",
        Strength => "strength",
        Muscular => "muscular",
        Power => "power",
        Speed => "speed",
        Cardio => "cardio",
        Mobility => "mobility",
        Balance => "balance",
        BodyComposition => "body-composition",
        Goals => "goals",
        Records => "records",
        Missing => "missing",
        Priorities => "priorities",
    }
);

/// The metric sections (4–11), in report order.
pub const METRIC_SECTIONS: [ReportSectionId; 8] = [
    ReportSectionId::Strength,
    ReportSectionId::Muscular,
    ReportSectionId::Power,
    ReportSectionId::Speed,
    ReportSectionId::Cardio,
    ReportSectionId::Mobility,
    ReportSectionId::Balance,
    ReportSectionId::BodyComposition,
];

impl ReportSectionId {
    pub fn title(self) -> &'static str {
        use ReportSectionId::*;
        match self {
            Summary => "Resumen",
            Training => "Entrenamientos realizados",
            Adherence => "Adherencia semanal",
            Strength => "Evolución de fuerza",
            Muscular => "Evolución muscular",
            Power => "Potencia",
            Speed => "Velocidad",
            Cardio => "Cardio y VO2max",
            Mobility => "Movilidad",
            Balance => "Equilibrio",
            BodyComposition => "Composición corporal",
            Goals => "Objetivos y retos",
            Records => "Marcas personales",
            Missing => "Métricas que faltan por medir",
            Priorities => "Próximas prioridades",
        }
    }

    /// Section of a dashboard subdimension.
    pub fn for_subdimension(dimension: DimensionId, subdimension: &str) -> Self {
        use ReportSectionId::*;
        match dimension {
            DimensionId::Muscular => match subdimension {
                "strength" => Strength,
                "power" => Power,
                _ => Muscular,
            },
            DimensionId::Cardiorespiratory => Cardio,
            DimensionId::SpeedAgility => Speed,
            DimensionId::MobilityBalance => match subdimension {
                "balance" => Balance,
                _ => Mobility,
            },
            DimensionId::BodyComposition => BodyComposition,
        }
    }

    /// Section of a custom metric, by its category.
    pub fn for_category(c: MetricCategory) -> Self {
        use MetricCategory::*;
        match c {
            StrengthEndurance | SkillsCalisthenics => ReportSectionId::Muscular,
            PowerJumps => ReportSectionId::Power,
            SpeedAgility => ReportSectionId::Speed,
            Cardio => ReportSectionId::Cardio,
            Mobility => ReportSectionId::Mobility,
            BalanceCoordination => ReportSectionId::Balance,
            BodyComposition => ReportSectionId::BodyComposition,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dashboard::DimensionMap;

    #[test]
    fn fifteen_sections_in_prompt_order() {
        assert_eq!(ReportSectionId::ALL.len(), 15);
        assert_eq!(ReportSectionId::ALL[0], ReportSectionId::Summary);
        assert_eq!(ReportSectionId::ALL[14], ReportSectionId::Priorities);
        assert_eq!(&ReportSectionId::ALL[3..11], &METRIC_SECTIONS);
    }

    #[test]
    fn every_subdimension_has_a_metric_section() {
        let map = DimensionMap::bundled();
        for d in &map.dimensions {
            for s in &d.subdimensions {
                let sec = ReportSectionId::for_subdimension(d.id, &s.id);
                assert!(METRIC_SECTIONS.contains(&sec), "{}", s.id);
            }
        }
        assert_eq!(
            ReportSectionId::for_subdimension(DimensionId::MobilityBalance, "balance"),
            ReportSectionId::Balance
        );
        assert_eq!(
            ReportSectionId::for_subdimension(DimensionId::Muscular, "strength"),
            ReportSectionId::Strength
        );
        for c in MetricCategory::ALL {
            assert!(METRIC_SECTIONS.contains(&ReportSectionId::for_category(*c)));
        }
    }
}
