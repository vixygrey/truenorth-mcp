//! Tests for the cockpit serde models.
use super::*;

const STATE_FIXTURE: &str = r#"{
  "active_flow": null,
  "active_epic": null,
  "active_story": null,
  "bug_id": null,
  "bigpowers_version": "2.88.2",
  "handoff": {"next_skill": null, "context": "some handoff context", "epic": null},
  "metrics": {"story_start": null, "story_end": null, "skill_timings": {"verify-work": {"calls": 1, "total_seconds": 1052.0}}},
  "release": {"ci_verified": true, "last_commit": "3daf6225"},
  "git": {"branch": "main"}
}"#;

const RELEASE_PLAN_FIXTURE: &str = r#"{
  "release": {"version": "2.88.2", "codename": "Foundation", "status": "released"},
  "build_order": ["e45", "e48"],
  "done_epics_summary": {"count": 67},
  "epics": [{"id": "e82", "title": "Fork Innovations", "status": "scoped"}]
}"#;

fn parse_state(json: &str) -> StateFile {
    crate::engine::validate::validate_state(json).expect("parse state fixture")
}

#[test]
fn phase_successors_form_the_lifecycle_loop() {
    for (phase, successor) in [
        (Phase::Discover, Phase::Design),
        (Phase::Design, Phase::Plan),
        (Phase::Plan, Phase::Execute),
        (Phase::Execute, Phase::Review),
        (Phase::Review, Phase::Integrate),
        (Phase::Integrate, Phase::Discover),
    ] {
        assert_eq!(phase.successor(), successor);
    }
}

#[test]
fn state_exposes_typed_accessors() {
    assert_eq!(parse_state(STATE_FIXTURE).git_branch(), Some("main"));
}

#[test]
fn state_preserves_an_arbitrary_unknown_field() {
    assert_eq!(
        parse_state(STATE_FIXTURE).get("bigpowers_version"),
        Some(&serde_json::json!("2.88.2"))
    );
}

#[test]
fn state_roundtrip_is_value_stable() {
    let before: serde_json::Value = serde_json::from_str(STATE_FIXTURE).unwrap();
    let state = parse_state(STATE_FIXTURE);
    let serialized = crate::engine::cockpit_json::to_string(&state.root).unwrap();
    let after: serde_json::Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(before, after);
}

#[test]
fn state_mutation_preserves_every_other_field() {
    let mut state = parse_state(STATE_FIXTURE);
    state.set("git", serde_json::json!({"branch": "feat/new-work"}));
    let serialized = crate::engine::cockpit_json::to_string(&state.root).unwrap();
    let reparsed = parse_state(&serialized);
    assert_eq!(reparsed.git_branch(), Some("feat/new-work"));
    for key in [
        "active_flow",
        "active_epic",
        "active_story",
        "bug_id",
        "bigpowers_version",
        "handoff",
        "metrics",
        "release",
    ] {
        assert!(reparsed.get(key).is_some(), "mutation dropped `{key}`");
    }
    assert_eq!(reparsed.get("active_epic"), Some(&serde_json::Value::Null));
}

#[test]
fn release_plan_preserves_unknown_epics_field() {
    let plan = crate::engine::validate::validate_release_plan(RELEASE_PLAN_FIXTURE).unwrap();
    assert!(plan.get("epics").is_some());
    assert_eq!(plan.build_order().map(Vec::len), Some(2));
    let serialized = crate::engine::cockpit_json::to_string(&plan.root).unwrap();
    assert!(
        crate::engine::validate::validate_release_plan(&serialized)
            .unwrap()
            .get("epics")
            .is_some()
    );
}

#[test]
fn release_plan_append_preserves_other_fields() {
    let mut plan = crate::engine::validate::validate_release_plan(RELEASE_PLAN_FIXTURE).unwrap();
    plan.push_build_order(serde_json::json!("e99"));
    assert_eq!(plan.build_order().map(Vec::len), Some(3));
    assert!(plan.get("epics").is_some());
    assert!(plan.get("release").is_some());
}
