//! Contract for a future AI assistant. Only a contract: there is no remote
//! implementation, no network call, no IPC command and no new dependency.
//!
//! Rules of the contract:
//! - The assistant only *explains* recommendations the deterministic engine already
//!   computed. It never creates, deletes, reorders or changes recommendations,
//!   thresholds, decisions or the plan; the engine stays the source of truth and the
//!   app keeps working fully offline without it.
//! - The request carries the recommendations (with their evidence) and an optional
//!   question; never the profile or any data outside that evidence.
//! - The reply is text plus the keys it cites; a reply citing a key that was not in
//!   the request is rejected (`validate_reply`).
//! - A remote implementation will need an explicit decision and the user's consent
//!   (CLAUDE.md: no network by default, no data leaves the device).

use super::RuleRecommendation;

/// Longest question and reply accepted (product limits).
pub const MAX_QUESTION_CHARS: usize = 1000;
pub const MAX_REPLY_CHARS: usize = 4000;

#[derive(Debug, Clone, PartialEq)]
pub struct AssistantRequest {
    pub recommendations: Vec<RuleRecommendation>,
    pub question: Option<String>,
    /// "es" or "en".
    pub locale: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AssistantReply {
    pub text: String,
    pub cited_keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssistantError {
    /// No assistant is available (the default, offline).
    Unavailable,
    /// The reply breaks the contract.
    InvalidReply(&'static str),
}

pub trait RecommendationAssistant {
    fn explain(&self, req: &AssistantRequest) -> Result<AssistantReply, AssistantError>;
}

/// Default: no assistant. Recommendations work the same without it.
pub struct OfflineAssistant;

impl RecommendationAssistant for OfflineAssistant {
    fn explain(&self, _req: &AssistantRequest) -> Result<AssistantReply, AssistantError> {
        Err(AssistantError::Unavailable)
    }
}

/// Checks a reply against the request it answers.
pub fn validate_reply(
    req: &AssistantRequest,
    reply: AssistantReply,
) -> Result<AssistantReply, AssistantError> {
    if reply.text.trim().is_empty() || reply.text.chars().count() > MAX_REPLY_CHARS {
        return Err(AssistantError::InvalidReply("text"));
    }
    if !reply
        .cited_keys
        .iter()
        .all(|k| req.recommendations.iter().any(|r| &r.key == k))
    {
        return Err(AssistantError::InvalidReply("cited_keys"));
    }
    Ok(reply)
}

/// Asks an assistant and validates its reply; the question is checked first.
pub fn ask(
    a: &dyn RecommendationAssistant,
    req: &AssistantRequest,
) -> Result<AssistantReply, AssistantError> {
    if req
        .question
        .as_ref()
        .is_some_and(|q| q.chars().count() > MAX_QUESTION_CHARS)
    {
        return Err(AssistantError::InvalidReply("question"));
    }
    validate_reply(req, a.explain(req)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recommend::feedback::tests::rec;

    struct Echo(Vec<String>);
    impl RecommendationAssistant for Echo {
        fn explain(&self, _: &AssistantRequest) -> Result<AssistantReply, AssistantError> {
            Ok(AssistantReply {
                text: "Explicación".into(),
                cited_keys: self.0.clone(),
            })
        }
    }

    fn req() -> AssistantRequest {
        AssistantRequest {
            recommendations: vec![rec("recovery-decline:recovery", "a")],
            question: None,
            locale: "es".into(),
        }
    }

    #[test]
    fn default_assistant_is_unavailable() {
        assert_eq!(
            ask(&OfflineAssistant, &req()),
            Err(AssistantError::Unavailable)
        );
    }

    #[test]
    fn unknown_cited_keys_are_rejected() {
        let bad = Echo(vec!["power-decline:x".into()]);
        assert_eq!(
            ask(&bad, &req()),
            Err(AssistantError::InvalidReply("cited_keys"))
        );
        let good = Echo(vec!["recovery-decline:recovery".into()]);
        assert!(ask(&good, &req()).is_ok());
    }
}
