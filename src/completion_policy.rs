use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LocationMatch { Matched, Uncertain, Different }
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImageUsability { Adequate, Limited, Unusable }
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome { NotVisible, Improved, Remains, Unverifiable }
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Concern { None, Present, Uncertain }

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DefectComparison {
    pub id: usize,
    pub outcome: Outcome,
}

/// The VLM returns observations only, not an overall decision or aggregate flags.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub location_match: LocationMatch,
    pub image_usability: ImageUsability,
    pub additional_concern: Concern,
    pub scene_change: Outcome,
    pub defect_comparisons: Vec<DefectComparison>,
}

#[derive(Debug, Serialize)]
pub struct Model {
    pub visible_issue_improved: bool,
    pub visible_issue_no_longer_observed: bool,
    pub visible_issue_still_present: bool,
    pub insufficient_completion_image: bool,
    pub additional_visible_concern: bool,
    pub location_match: LocationMatch,
    pub image_usability: ImageUsability,
    pub additional_concern: Concern,
    pub comparison_coverage: &'static str,
    pub repair_progress: &'static str,
    pub summary: String,
    pub observed_changes: Vec<String>,
    pub limitations: Vec<String>,
    pub defect_comparisons: Vec<DefectComparison>,
    pub needs_maintenance_supervisor_review: bool,
}
const REVIEW: &str = "Visual comparison only. Final acceptance requires authorized SEEFIX policy or qualified review.";
const LIMITATION: &str = "Images cannot establish hidden repair quality, safety, code compliance, installation quality, or final completion acceptance.";

impl Observation {
    /// Missing, duplicate and unknown IDs are malformed model output, not bad photographs.
    pub fn valid_for(&self, count: usize) -> bool {
        count <= 4 && self.defect_comparisons.len() == count &&
        (1..=count).all(|id| self.defect_comparisons.iter().filter(|d| d.id == id).count() == 1)
    }

    pub fn classify(mut self, count: usize, reused_before: bool) -> Model {
        self.defect_comparisons.sort_by_key(|d| d.id);
        let valid = self.valid_for(count);
        let usable = valid && !reused_before && self.location_match == LocationMatch::Matched &&
            self.image_usability != ImageUsability::Unusable;
        // When recorded defect IDs exist, only their observations determine aggregate progress.
        // Without IDs, a scene-level observation can describe improvement but never full resolution.
        let outcomes: Vec<Outcome> = if !usable { vec![] }
            else if count == 0 { vec![self.scene_change] }
            else { self.defect_comparisons.iter().map(|d| d.outcome).collect() };
        let gone = outcomes.iter().filter(|&&x| x == Outcome::NotVisible).count();
        let improved = outcomes.iter().filter(|&&x| x == Outcome::Improved).count();
        let remains = outcomes.iter().filter(|&&x| x == Outcome::Remains).count();
        let unverifiable = outcomes.iter().filter(|&&x| x == Outcome::Unverifiable).count();
        let observed = gone + improved + remains;
        let positive = gone + improved > 0;
        let still_present = improved + remains > 0;
        let full_coverage = usable && count > 0 && unverifiable == 0 &&
            self.image_usability == ImageUsability::Adequate;
        let resolved = full_coverage && gone == count && self.additional_concern == Concern::None;
        let progress = if resolved { "resolved" }
            else if positive && still_present { "partial" }
            else if positive { "improved" }
            else if remains > 0 { "unchanged" }
            else { "unverifiable" };
        let coverage = if full_coverage { "full" } else if observed > 0 { "partial" } else { "none" };
        let mut limitations = Vec::new();
        if reused_before {
            limitations.push("An original image was reused as completion evidence. Submit new completion photographs.".to_owned());
        }
        if !valid {
            limitations.push("The model did not return a complete, unique comparison for each recorded finding.".to_owned());
        }
        match self.location_match {
            LocationMatch::Different => limitations.push("The submitted views appear to show a different location.".to_owned()),
            LocationMatch::Uncertain => limitations.push("The corresponding location could not be established from the visible features.".to_owned()),
            _ => {}
        }
        match self.image_usability {
            ImageUsability::Limited => limitations.push("The photographs support only a limited comparison of the affected areas.".to_owned()),
            ImageUsability::Unusable => limitations.push("The affected areas cannot be meaningfully compared in these photographs.".to_owned()),
            _ => {}
        }
        if count == 0 {
            limitations.push("No individual original defect findings were recorded; full defect coverage cannot be established.".to_owned());
        } else if unverifiable > 0 {
            limitations.push(format!("{unverifiable} recorded finding(s) could not be verified from the submitted views."));
        }
        if self.additional_concern == Concern::Uncertain {
            limitations.push("Other visible concerns could not be ruled out.".to_owned());
        }
        limitations.push(LIMITATION.to_owned());
        let summary = match progress {
            "resolved" => "All recorded visible findings are no longer apparent in the comparable submitted views.",
            "partial" => "The submitted views show visible improvement, but some original damage remains apparent.",
            "improved" => "The submitted views show visible improvement; full disappearance of every original defect is not established.",
            "unchanged" => "Original damage remains apparent in the comparable submitted views.",
            _ if self.location_match == LocationMatch::Different => "The submitted views appear to show a different location; repair progress cannot be verified.",
            _ => "The submitted photographs do not establish a meaningful comparison of the original damage.",
        };
        let observed_changes = if count > 0 && usable {
            let mut changes = Vec::new();
            if gone > 0 { changes.push(format!("{gone} recorded finding(s): original damage no longer apparent in comparable areas.")); }
            if improved > 0 { changes.push(format!("{improved} recorded finding(s): damage appears partly improved.")); }
            if remains > 0 { changes.push(format!("{remains} recorded finding(s): damage remains apparent.")); }
            changes
        } else { vec![] };
        // Do not preserve unsupported positive/negative findings for unrelated or reused images.
        if !usable { for d in &mut self.defect_comparisons { d.outcome = Outcome::Unverifiable; } }
        Model {
            visible_issue_improved: positive, visible_issue_no_longer_observed: resolved,
            visible_issue_still_present: still_present, insufficient_completion_image: observed == 0,
            additional_visible_concern: usable && self.additional_concern == Concern::Present,
            location_match: self.location_match, image_usability: self.image_usability,
            additional_concern: self.additional_concern, comparison_coverage: coverage, repair_progress: progress,
            summary: format!("{summary} {REVIEW}"), observed_changes, limitations,
            defect_comparisons: self.defect_comparisons, needs_maintenance_supervisor_review: true,
        }
    }
}

impl Model {
    // Preserve the existing database/API vocabulary. V9's separate repair_progress
    // and comparison_coverage fields distinguish partial progress and resolution.
    pub fn visual_result(&self) -> &'static str {
        if self.insufficient_completion_image { "INSUFFICIENT_IMAGE" }
        else if self.additional_visible_concern { "ADDITIONAL_CONCERN" }
        else if self.visible_issue_improved { "VISIBLE_IMPROVEMENT" }
        else if self.visible_issue_still_present { "ISSUE_STILL_VISIBLE" }
        else { "SUPERVISOR_REVIEW_REQUIRED" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn observation(outcomes: &[Outcome]) -> Observation {
        Observation { location_match: LocationMatch::Matched, image_usability: ImageUsability::Adequate,
            additional_concern: Concern::None, scene_change: Outcome::Unverifiable,
            defect_comparisons: outcomes.iter().enumerate().map(|(i,&outcome)| DefectComparison{id:i+1,outcome}).collect() }
    }

    #[test]
    fn wo_2026_000012_three_not_visible_findings_with_limited_angle() {
        // Replays the actual stored V8 per-finding outcomes, with a limited after view.
        // Contradictory V8 aggregate flags and truncated prose are no longer model inputs.
        let mut o = observation(&[Outcome::NotVisible; 3]);
        o.image_usability = ImageUsability::Limited;
        let m = o.classify(3,false);
        assert_eq!(m.visual_result(),"VISIBLE_IMPROVEMENT");
        assert_eq!(m.repair_progress,"improved");
        assert!(!m.visible_issue_still_present && !m.insufficient_completion_image && !m.visible_issue_no_longer_observed);
        assert_eq!(m.comparison_coverage,"partial");
    }

    #[test]
    fn full_comparable_disappearance_never_waives_review() {
        let m = observation(&[Outcome::NotVisible; 2]).classify(2,false);
        assert_eq!(m.repair_progress,"resolved");
        assert!(m.visible_issue_no_longer_observed && m.needs_maintenance_supervisor_review);
        assert!(m.limitations.iter().any(|x| x.contains("safety")));
    }

    #[test]
    fn partial_and_unknown_are_not_confused_with_unrepaired() {
        let m = observation(&[Outcome::NotVisible,Outcome::Unverifiable]).classify(2,false);
        assert_eq!(m.repair_progress,"improved");
        assert!(!m.visible_issue_still_present && !m.insufficient_completion_image);
        let m = observation(&[Outcome::Improved,Outcome::Remains]).classify(2,false);
        assert_eq!(m.repair_progress,"partial");
        assert!(m.visible_issue_still_present && m.visible_issue_improved);
        let m = observation(&[Outcome::Remains]).classify(1,false);
        assert_eq!(m.visual_result(),"ISSUE_STILL_VISIBLE");
        let m = observation(&[Outcome::Unverifiable]).classify(1,false);
        assert_eq!(m.visual_result(),"INSUFFICIENT_IMAGE");
        assert!(!m.visible_issue_still_present);
    }

    #[test]
    fn unrelated_reused_unusable_and_uncertain_location_cannot_claim_progress() {
        for (location,quality,reuse) in [(LocationMatch::Different,ImageUsability::Adequate,false),
            (LocationMatch::Uncertain,ImageUsability::Adequate,false),
            (LocationMatch::Matched,ImageUsability::Unusable,false),
            (LocationMatch::Matched,ImageUsability::Adequate,true)] {
            let mut o=observation(&[Outcome::NotVisible]);
            o.location_match=location; o.image_usability=quality;
            let m=o.classify(1,reuse);
            assert_eq!(m.visual_result(),"INSUFFICIENT_IMAGE");
            assert!(!m.visible_issue_improved && !m.visible_issue_still_present);
            assert_eq!(m.defect_comparisons[0].outcome,Outcome::Unverifiable);
        }
    }

    #[test]
    fn additional_or_uncertain_concerns_block_full_disappearance() {
        for concern in [Concern::Present,Concern::Uncertain] {
            let mut o=observation(&[Outcome::NotVisible]); o.additional_concern=concern;
            let m=o.classify(1,false);
            assert!(!m.visible_issue_no_longer_observed);
            assert_eq!(m.additional_visible_concern,concern==Concern::Present);
        }
    }

    #[test]
    fn invalid_ids_and_no_original_findings_do_not_authorize_resolution() {
        let mut o=observation(&[Outcome::NotVisible,Outcome::NotVisible]);
        o.defect_comparisons[1].id=1;
        assert!(!o.valid_for(2));
        assert_eq!(o.classify(2,false).visual_result(),"INSUFFICIENT_IMAGE");
        let mut o=observation(&[]); o.scene_change=Outcome::NotVisible;
        let m=o.classify(0,false);
        assert_eq!(m.repair_progress,"improved");
        assert!(!m.visible_issue_no_longer_observed);
    }
}
