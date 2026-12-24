//! Knowledge graph rules (Phase 9): relationship types, normalization of symmetric ones, the
//! "cross-domain" mark, filters and neighborhood search. Pure logic. Nothing here infers
//! relationships: edges come only from the user or from existing data (see `db::graph`).
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::Issue;

pub const EXPLANATION_MAX: usize = 1000;
pub const DEFAULT_MAX_NODES: usize = 300;
pub const MAX_HOPS: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum NodeKind {
    Card,
    Topic,
    Source,
}

impl NodeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Card => "card",
            Self::Topic => "topic",
            Self::Source => "source",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Self::Card, Self::Topic, Self::Source]
            .into_iter()
            .find(|k| k.as_str() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[ts(export, export_to = "learn/")]
pub struct NodeRef {
    pub kind: NodeKind,
    pub id: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/")]
pub enum RelationType {
    RelatedTo,
    PartOf,
    InfluencedBy,
    ExampleOf,
    OppositeOf,
    OccurredBefore,
    CausedBy,
    DerivedFrom,
    UsedIn,
    AssociatedWith,
}

impl RelationType {
    pub const ALL: [RelationType; 10] = [
        Self::RelatedTo,
        Self::PartOf,
        Self::InfluencedBy,
        Self::ExampleOf,
        Self::OppositeOf,
        Self::OccurredBefore,
        Self::CausedBy,
        Self::DerivedFrom,
        Self::UsedIn,
        Self::AssociatedWith,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::RelatedTo => "related_to",
            Self::PartOf => "part_of",
            Self::InfluencedBy => "influenced_by",
            Self::ExampleOf => "example_of",
            Self::OppositeOf => "opposite_of",
            Self::OccurredBefore => "occurred_before",
            Self::CausedBy => "caused_by",
            Self::DerivedFrom => "derived_from",
            Self::UsedIn => "used_in",
            Self::AssociatedWith => "associated_with",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == s)
    }

    /// Symmetric relations have no direction: A–B is the same as B–A.
    pub fn is_symmetric(self) -> bool {
        matches!(
            self,
            Self::RelatedTo | Self::OppositeOf | Self::AssociatedWith
        )
    }

    /// Spanish verb phrase read as "<origin> <label> <destination>".
    pub fn label(self) -> &'static str {
        match self {
            Self::RelatedTo => "está relacionado con",
            Self::PartOf => "es parte de",
            Self::InfluencedBy => "fue influido por",
            Self::ExampleOf => "es ejemplo de",
            Self::OppositeOf => "es opuesto a",
            Self::OccurredBefore => "ocurrió antes que",
            Self::CausedBy => "fue causado por",
            Self::DerivedFrom => "deriva de",
            Self::UsedIn => "se usa en",
            Self::AssociatedWith => "está asociado con",
        }
    }
}

/// Canonical (from, to) of a relation: symmetric ones are stored with the smaller node first.
pub fn normalize(from: NodeRef, to: NodeRef, t: RelationType) -> (NodeRef, NodeRef) {
    if t.is_symmetric() && to < from {
        (to, from)
    } else {
        (from, to)
    }
}

pub fn validate_link(from: NodeRef, to: NodeRef, explanation: &str) -> Vec<Issue> {
    let mut v = Vec::new();
    if from == to {
        v.push(Issue::new(
            "toId",
            "Un nodo no puede relacionarse consigo mismo",
        ));
    }
    if explanation.chars().count() > EXPLANATION_MAX {
        v.push(Issue::new(
            "explanation",
            "La explicación admite hasta 1000 caracteres",
        ));
    }
    v
}

/// A relation is cross-domain when both nodes have domains and the two sets are disjoint.
/// A node without domains (e.g. a topic of no domain, a source nobody cites) is transversal.
pub fn is_cross_domain(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    !a.is_empty() && !b.is_empty() && a.is_disjoint(b)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "learn/", rename = "LinkOrigin")]
pub enum Origin {
    Manual,
    Derived,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub key: String,
    pub from: NodeRef,
    pub to: NodeRef,
    pub relation: RelationType,
    pub origin: Origin,
    pub cross_domain: bool,
}

/// Nodes at distance <= `hops` (max 3) from `center`, treating edges as undirected.
pub fn neighborhood(center: NodeRef, hops: u8, edges: &[Edge]) -> BTreeSet<NodeRef> {
    let hops = hops.clamp(1, MAX_HOPS);
    let mut adj: BTreeMap<NodeRef, Vec<NodeRef>> = BTreeMap::new();
    for e in edges {
        adj.entry(e.from).or_default().push(e.to);
        adj.entry(e.to).or_default().push(e.from);
    }
    let mut seen = BTreeSet::from([center]);
    let mut queue = VecDeque::from([(center, 0u8)]);
    while let Some((n, d)) = queue.pop_front() {
        if d == hops {
            continue;
        }
        for m in adj.get(&n).into_iter().flatten() {
            if seen.insert(*m) {
                queue.push_back((*m, d + 1));
            }
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(kind: NodeKind, id: i64) -> NodeRef {
        NodeRef { kind, id }
    }
    fn set(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
    fn edge(a: NodeRef, b: NodeRef) -> Edge {
        Edge {
            key: format!("{a:?}{b:?}"),
            from: a,
            to: b,
            relation: RelationType::RelatedTo,
            origin: Origin::Manual,
            cross_domain: false,
        }
    }

    #[test]
    fn ten_types_with_stable_keys_round_trip() {
        assert_eq!(RelationType::ALL.len(), 10);
        for t in RelationType::ALL {
            assert_eq!(RelationType::parse(t.as_str()), Some(t));
            assert!(!t.label().is_empty());
        }
        assert!(RelationType::parse("similar_to").is_none());
    }

    #[test]
    fn only_three_types_are_symmetric() {
        let sym: Vec<_> = RelationType::ALL
            .into_iter()
            .filter(|t| t.is_symmetric())
            .collect();
        assert_eq!(
            sym,
            vec![
                RelationType::RelatedTo,
                RelationType::OppositeOf,
                RelationType::AssociatedWith
            ]
        );
    }

    #[test]
    fn symmetric_relations_normalize_both_directions_to_one() {
        let a = n(NodeKind::Card, 1);
        let b = n(NodeKind::Card, 2);
        assert_eq!(
            normalize(a, b, RelationType::OppositeOf),
            normalize(b, a, RelationType::OppositeOf)
        );
        // Directed relations keep their direction.
        assert_eq!(normalize(b, a, RelationType::InfluencedBy), (b, a));
    }

    #[test]
    fn self_relation_and_long_explanation_are_rejected() {
        let a = n(NodeKind::Card, 1);
        assert_eq!(validate_link(a, a, "").len(), 1);
        assert_eq!(
            validate_link(a, n(NodeKind::Topic, 1), &"x".repeat(1001)).len(),
            1
        );
        assert!(validate_link(a, n(NodeKind::Topic, 1), "ok").is_empty());
    }

    #[test]
    fn cross_domain_needs_disjoint_non_empty_sets() {
        assert!(is_cross_domain(&set(&["history"]), &set(&["rhetoric"])));
        assert!(!is_cross_domain(
            &set(&["history"]),
            &set(&["history", "rhetoric"])
        ));
        assert!(!is_cross_domain(&set(&[]), &set(&["rhetoric"])));
        // A documentary cited by history cards is cross-domain with an English expression.
        assert!(is_cross_domain(&set(&["history"]), &set(&["english"])));
    }

    #[test]
    fn neighborhood_respects_hops_and_ignores_direction() {
        let c: Vec<_> = (1..=5).map(|i| n(NodeKind::Card, i)).collect();
        let edges = vec![
            edge(c[0], c[1]),
            edge(c[2], c[1]),
            edge(c[2], c[3]),
            edge(c[3], c[4]),
        ];
        assert_eq!(neighborhood(c[0], 1, &edges), BTreeSet::from([c[0], c[1]]));
        assert_eq!(
            neighborhood(c[0], 2, &edges),
            BTreeSet::from([c[0], c[1], c[2]])
        );
        assert_eq!(neighborhood(c[0], 3, &edges).len(), 4);
        // Capped at 3 hops.
        assert_eq!(neighborhood(c[0], 9, &edges).len(), 4);
    }
}
