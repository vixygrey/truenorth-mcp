//! Tests for the lifecycle tool validation (task 9.2).
//!
//! Included from `lifecycle.rs` via `#[path]`, so `super` is the lifecycle module. The
//! tool methods need a live `Peer`, so these tests drive the pure validation helpers
//! where Requirement 2.11 lives. The write behavior is covered by the cockpit engine
//! tests.
//!
//! Requirements: 2.2, 2.4, 2.11.

use super::*;

#[test]
fn parse_phase_accepts_six_phase_names() {
    assert_eq!(
        parse_phase("discover", "from_phase").unwrap(),
        Phase::Discover
    );
    assert_eq!(
        parse_phase("integrate", "to_phase").unwrap(),
        Phase::Integrate
    );
}

#[test]
fn parse_phase_accepts_legacy_names() {
    // Legacy names map, so an existing flow keeps working.
    assert_eq!(parse_phase("build", "from_phase").unwrap(), Phase::Execute);
    assert_eq!(parse_phase("verify", "to_phase").unwrap(), Phase::Review);
}

#[test]
fn parse_phase_rejects_unknown_naming_the_field() {
    // Requirement 2.11: the error names the offending field.
    let error = parse_phase("shipping", "to_phase").expect_err("unknown phase");
    assert!(error.message.contains("to_phase"));
    assert!(error.message.contains("shipping"));
}

#[test]
fn check_len_enforces_bounds() {
    assert!(check_len("ok", 1, 10, "field").is_ok());
    // Empty violates the min.
    assert!(check_len("", 1, 10, "artifacts_summary").is_err());
    // Over the max.
    let long = "x".repeat(11);
    let error = check_len(&long, 1, 10, "artifacts_summary").expect_err("too long");
    assert!(error.message.contains("artifacts_summary"));
    assert!(error.message.contains("1 to 10"));
}

#[test]
fn check_len_counts_characters_not_bytes() {
    // A 2-char multi-byte string is within a 2-char cap.
    assert!(check_len("éé", 1, 2, "field").is_ok());
}

#[test]
fn check_epic_id_accepts_valid_ids() {
    for id in ["e1", "e80", "e80s01", "e12-fork-innovations"] {
        assert!(check_epic_id(id).is_ok(), "`{id}` should be valid");
    }
}

#[test]
fn check_epic_id_rejects_invalid_ids() {
    // Requirement 2.4: the pattern rejects these, and the error names the field.
    for id in ["epic1", "80", "E80", "e", "e80_bad"] {
        let error = check_epic_id(id).expect_err("invalid id");
        assert!(
            error.message.contains("epic_id"),
            "`{id}` error names the field"
        );
    }
}

/// Build a RecordTaskArgs with the given grouping fields and fixed task/verify.
fn args(group_id: Option<&str>, group_kind: Option<&str>, epic_id: Option<&str>) -> RecordTaskArgs {
    RecordTaskArgs {
        group_id: group_id.map(str::to_string),
        group_kind: group_kind.map(str::to_string),
        epic_id: epic_id.map(str::to_string),
        task_name: "Wire the gate".to_string(),
        verify_command: "cargo test".to_string(),
    }
}

#[test]
fn resolve_grouping_maps_a_legacy_epic_id() {
    // Requirement 4.7: a legacy epic_id maps to group_kind=epic, so a legacy call works.
    let grouping = resolve_grouping(&args(None, None, Some("e80"))).expect("mapped");
    assert_eq!(grouping.id.as_deref(), Some("e80"));
    assert_eq!(grouping.kind.as_deref(), Some("epic"));
}

#[test]
fn resolve_grouping_accepts_optional_omission() {
    // Requirement 4.2: grouping is optional, so an omitted grouping key passes.
    let grouping = resolve_grouping(&args(None, None, None)).expect("optional");
    assert!(grouping.id.is_none());
    assert!(grouping.kind.is_none());
}

#[test]
fn resolve_grouping_rejects_an_over_long_group_id() {
    // Requirement 4.4: a group_id over 200 chars is rejected, naming the field.
    let long = "x".repeat(201);
    let error = resolve_grouping(&args(Some(&long), None, None)).expect_err("too long");
    assert!(error.message.contains("group_id"));
}

#[test]
fn resolve_grouping_rejects_any_group_kind_but_ticket() {
    // Requirements 4.5, 4.6: one workflow, so a supplied group_kind must be `ticket`.
    for kind in ["epic", "milestone", "sprint", "saga"] {
        let error = resolve_grouping(&args(Some("g1"), Some(kind), None)).expect_err(kind);
        assert!(
            error.message.contains("must be `ticket`"),
            "{}",
            error.message
        );
    }
}

#[test]
fn resolve_grouping_accepts_the_ticket_kind() {
    let grouping = resolve_grouping(&args(Some("t1"), Some("ticket"), None)).expect("ticket");
    assert_eq!(grouping.id.as_deref(), Some("t1"));
    assert_eq!(grouping.kind.as_deref(), Some("ticket"));
}

#[test]
fn cockpit_validation_error_maps_to_invalid_params() {
    let error = cockpit_error(CockpitError::Validation(ValidationError::Schema {
        file: "state.yaml",
        detail: "bad".to_string(),
    }));
    // invalid_params carries code -32602.
    assert_eq!(error.code.0, -32602);
}

#[test]
fn resolve_grouping_rejects_empty_id_and_invalid_legacy_id() {
    let empty = resolve_grouping(&args(Some(""), None, None)).expect_err("empty group id");
    assert!(empty.message.contains("group_id"));
    let invalid_legacy =
        resolve_grouping(&args(None, None, Some("epic-80"))).expect_err("invalid legacy epic id");
    assert!(invalid_legacy.message.contains("epic_id"));
}

#[test]
fn explicit_neutral_grouping_takes_precedence_over_legacy_field() {
    let grouping = resolve_grouping(&args(
        Some("t90"),
        Some("ticket"),
        Some("not-a-valid-legacy-id"),
    ))
    .expect("neutral fields win");
    assert_eq!(grouping.id.as_deref(), Some("t90"));
    assert_eq!(grouping.kind.as_deref(), Some("ticket"));
}

#[test]
fn lifecycle_error_mapping_covers_request_write_and_io_failures() {
    let transition = cockpit_error(CockpitError::Transition {
        current: "discover",
        from: "design",
        to: "plan",
        expected: "design",
    });
    assert_eq!(transition.code.0, -32600);

    let invalid_phase = cockpit_error(CockpitError::InvalidPhase {
        actual: "[]".to_string(),
    });
    assert_eq!(invalid_phase.code.0, -32600);

    let write = cockpit_error(CockpitError::Write(
        crate::engine::agent_ws::WriteGuardError::OutsideAgent {
            target: "../state.yml".to_string(),
        },
    ));
    assert_eq!(write.code.0, -32603);

    let io = cockpit_error(CockpitError::Io {
        file: ".agent/tasks/state.json".to_string(),
        source: std::io::Error::other("read failed"),
    });
    assert_eq!(io.code.0, -32603);
}

#[test]
fn receipt_errors_are_internal_errors() {
    let error = receipt_error("digest unavailable".to_string());
    assert_eq!(error.code.0, -32603);
    assert!(error.message.contains("mutation receipt"));
}
