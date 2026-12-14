//! A read-only decision agent operating on validated maintenance facts.
//! AI visual assessment supplies the evidence; deterministic selection prevents
//! the language model from inventing workers, purchases or duplicate incidents.
use axum::Json;
use serde::{Deserialize, Serialize};

pub const VERSION: &str = "maintenance-decision-v1";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facts {
    pub assessment_complete: bool,
    pub safety_review_required: bool,
    pub evidence_supported: bool,
    pub verified_duplicate: bool,
    pub verified_no_action: bool,
    pub repair_scope_supported: bool,
    pub request_ready: bool,
    pub internal_capability_available: bool,
    pub procurement_permitted: bool,
    pub procurement_required: bool,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Decision {
    Internal,
    Procurement,
    NoAction,
    Duplicate,
    HumanReview,
    WaitDependency,
}

#[derive(Serialize)]
pub struct Recommendation {
    action: Decision,
    reason: &'static str,
    version: &'static str,
    execution_authorized: bool,
}

pub fn recommend(facts: &Facts) -> Recommendation {
    let (action, reason) = if !facts.assessment_complete {
        (Decision::WaitDependency, "Awaiting the completed AI assessment.")
    } else if facts.safety_review_required || !facts.evidence_supported {
        (Decision::HumanReview, "Safety or evidence is not established.")
    } else if facts.verified_duplicate && facts.verified_no_action {
        (Decision::HumanReview, "Conflicting verified dispositions.")
    } else if facts.verified_duplicate {
        (Decision::Duplicate, "Verified same active incident.")
    } else if facts.verified_no_action {
        (Decision::NoAction, "Independent evidence establishes no maintenance action is necessary.")
    } else if !facts.request_ready {
        (Decision::WaitDependency, "Awaiting the current maintenance request.")
    } else if !facts.repair_scope_supported {
        (Decision::HumanReview, "Repair scope is not established.")
    } else if facts.procurement_required && facts.procurement_permitted {
        (Decision::Procurement, "Approved scope requires procurement or external resources.")
    } else if !facts.procurement_required && facts.internal_capability_available {
        (Decision::Internal, "Supported repair scope and verified internal capability; schedule qualified personnel.")
    } else if facts.procurement_permitted {
        (Decision::Procurement, "Supported maintenance scope lacks internal resources; forward for procurement evaluation.")
    } else {
        (Decision::WaitDependency, "No permitted resource path is currently available.")
    };
    Recommendation { action, reason, version: VERSION, execution_authorized: false }
}

pub async fn decide(Json(facts): Json<Facts>) -> Json<Recommendation> {
    Json(recommend(&facts))
}
