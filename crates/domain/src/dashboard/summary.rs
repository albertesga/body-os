//! Descriptive summary: five lists of cards. It never counts, averages or scores:
//! each item names one card and carries the values that put it there.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::card::{ChangeClass, MetricCard, SeriesPoint, TrendBasis};
use super::dimensions::{DimensionId, DimensionMap};
use super::targets::{TargetState, TargetStatus};
use crate::assessment::compare::ErrorVerdict;
use crate::assessment::{AssessmentCatalog, DisplayUnit};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SummaryItem {
    pub card_key: String,
    pub name: String,
    pub dimension: DimensionId,
    pub display_unit: DisplayUnit,
    pub from: Option<SeriesPoint>,
    pub to: Option<SeriesPoint>,
    pub verdict: ErrorVerdict,
    /// Training strength: the numbers of the stagnation rule.
    pub trend: Option<TrendBasis>,
}

/// A metric or subdimension without a value in the period.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MissingItem {
    pub dimension: DimensionId,
    pub subdimension: String,
    pub subdimension_name: String,
    /// None: the subdimension has no metric in the catalog.
    pub metric_id: Option<String>,
    pub name: String,
    /// Card that shows the metric (the first side for per-side metrics).
    pub card_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TargetItem {
    pub card_key: String,
    pub name: String,
    pub display_unit: DisplayUnit,
    pub status: TargetStatus,
    pub current: Option<SeriesPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Summary {
    pub improved: Vec<SummaryItem>,
    pub maintained: Vec<SummaryItem>,
    pub worsened: Vec<SummaryItem>,
    /// Neutral metrics without target that went up or down.
    pub neutral_changes: Vec<SummaryItem>,
    pub not_measured: Vec<MissingItem>,
    pub targets_near: Vec<TargetItem>,
}

fn item(c: &MetricCard) -> SummaryItem {
    SummaryItem {
        card_key: c.key.clone(),
        name: c.name.clone(),
        dimension: c.dimension,
        display_unit: c.display_unit,
        from: c.previous.clone(),
        to: c.current.clone(),
        verdict: c.verdict,
        trend: c.trend.clone(),
    }
}

pub fn summarize(cards: &[MetricCard], map: &DimensionMap, catalog: &AssessmentCatalog) -> Summary {
    let mut s = Summary {
        improved: vec![],
        maintained: vec![],
        worsened: vec![],
        neutral_changes: vec![],
        not_measured: vec![],
        targets_near: vec![],
    };
    for c in cards {
        match c.classification {
            ChangeClass::Improved => s.improved.push(item(c)),
            ChangeClass::Maintained => s.maintained.push(item(c)),
            ChangeClass::Worsened => s.worsened.push(item(c)),
            ChangeClass::NeutralChange => s.neutral_changes.push(item(c)),
            ChangeClass::InsufficientData | ChangeClass::NotMeasured => {}
        }
        if let Some(t) = &c.target {
            if matches!(t.state, TargetState::Near) {
                s.targets_near.push(TargetItem {
                    card_key: c.key.clone(),
                    name: c.name.clone(),
                    display_unit: c.display_unit,
                    status: t.clone(),
                    current: c.current.clone(),
                });
            }
        }
    }
    // Catalog metrics of the map without a value in the period, and subdimensions
    // without any catalog metric.
    for d in &map.dimensions {
        for sub in &d.subdimensions {
            if sub.metrics.is_empty() && !sub.training_e1rm {
                s.not_measured.push(MissingItem {
                    dimension: d.id,
                    subdimension: sub.id.clone(),
                    subdimension_name: sub.name.clone(),
                    metric_id: None,
                    name: sub.name.clone(),
                    card_key: None,
                });
            }
            for m in &sub.metrics {
                let measured = cards.iter().any(|c| {
                    c.ref_id == *m
                        && c.current.is_some()
                        && c.source == super::CardSource::Assessment
                });
                let Some(def) = catalog.metric(m).filter(|d| !d.deprecated) else {
                    continue;
                };
                if !measured {
                    s.not_measured.push(MissingItem {
                        dimension: d.id,
                        subdimension: sub.id.clone(),
                        subdimension_name: sub.name.clone(),
                        metric_id: Some(m.clone()),
                        name: def.name.es.clone(),
                        card_key: cards
                            .iter()
                            .find(|c| c.ref_id == *m && c.source == super::CardSource::Assessment)
                            .map(|c| c.key.clone()),
                    });
                }
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assessment::Direction;
    use crate::dashboard::card::build_card;
    use crate::dashboard::card::tests::{input, period, pt};
    use crate::dashboard::period::PeriodKind;

    #[test]
    fn lists_without_any_score() {
        let mut a = input(
            DisplayUnit::Cm,
            Direction::HigherBetter,
            vec![pt("2026-07-20", 0.38), pt("2026-11-18", 0.41)],
        );
        a.ref_id = "countermovement-jump".into();
        a.key = "assessment:countermovement-jump:none".into();
        let mut b = input(
            DisplayUnit::S,
            Direction::LowerBetter,
            vec![pt("2026-10-01", 1.90), pt("2026-12-01", 1.93)],
        );
        b.ref_id = "sprint-10m".into();
        let cards = vec![
            build_card(a, &period(PeriodKind::All), None),
            build_card(b, &period(PeriodKind::All), None),
        ];
        let s = summarize(
            &cards,
            DimensionMap::bundled(),
            AssessmentCatalog::bundled(),
        );
        assert_eq!(s.improved.len(), 1);
        let cmj = &s.improved[0];
        assert_eq!(cmj.from.as_ref().unwrap().value, 0.38);
        assert_eq!(cmj.to.as_ref().unwrap().value, 0.41);
        assert_eq!(s.worsened[0].card_key, "assessment:x:none");
        // Unmeasured: every other catalog metric plus the three empty subdimensions.
        assert!(s
            .not_measured
            .iter()
            .any(|m| m.metric_id.as_deref() == Some("vo2max-lab")));
        assert!(!s
            .not_measured
            .iter()
            .any(|m| m.metric_id.as_deref() == Some("sprint-10m")));
        let empty: Vec<&str> = s
            .not_measured
            .iter()
            .filter(|m| m.metric_id.is_none())
            .map(|m| m.subdimension.as_str())
            .collect();
        assert_eq!(empty, ["hypertrophy", "reactivity", "balance"]);
    }

    #[test]
    fn summary_type_has_no_score_field() {
        let card = build_card(
            input(
                DisplayUnit::Cm,
                Direction::HigherBetter,
                vec![pt("2026-07-20", 0.38), pt("2026-11-18", 0.41)],
            ),
            &period(PeriodKind::All),
            None,
        );
        let json = serde_json::to_string(&summarize(
            &[card],
            DimensionMap::bundled(),
            AssessmentCatalog::bundled(),
        ))
        .unwrap();
        for word in [
            "\"score",
            "\"mean",
            "\"average",
            "\"rank",
            "\"total",
            "\"percent",
            "\"overall",
        ] {
            assert!(!json.contains(word), "{word}");
        }
    }
}
