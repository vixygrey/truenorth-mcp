//! Tests for model and harness agnosticism (task 16.2).
//!
//! Included from `agnostic.rs` via `#[path]`, so `super` is the agnostic module.
//!
//! Requirements: 11.1, 11.2, 11.3, 11.5.

use super::*;

#[test]
fn detects_anthropic_xml_wrappers() {
    assert!(has_vendor_scaffolding("<thinking>reason here</thinking>"));
    assert!(has_vendor_scaffolding("some <reasoning> tag"));
}

#[test]
fn detects_vendor_directed_meta() {
    assert!(has_vendor_scaffolding("You are Claude, an AI assistant."));
    assert!(has_vendor_scaffolding("Respond as ChatGPT would."));
    assert!(has_vendor_scaffolding("as Gemini, summarize this."));
}

#[test]
fn plain_skill_content_has_no_scaffolding() {
    // Requirement 11.1: ordinary skill prose carries no vendor scaffolding.
    let plain = "# Develop TDD\n\n- [ ] Write a failing test.\n\nverify: `cargo test`\n";
    assert!(!has_vendor_scaffolding(plain));
}

#[test]
fn shipped_skills_carry_no_vendor_scaffolding() {
    // Requirement 11.1: get_skill returns a skill as written, so the source must be
    // agnostic.
    let skills = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../skills");
    let mut checked = 0;
    for entry in std::fs::read_dir(&skills).expect("read skills") {
        let path = entry.expect("skill entry").path().join("SKILL.md");
        if let Ok(text) = std::fs::read_to_string(&path) {
            assert!(
                !has_vendor_scaffolding(&text),
                "{} carries vendor scaffolding",
                path.display()
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no skills found under {}", skills.display());
}

#[test]
fn adaptation_note_states_no_adaptation() {
    // Requirement 11.5: the note makes the no-adaptation contract explicit.
    assert!(ADAPTATION_NOTE.contains("No model-specific or harness-specific adaptation"));
    // The note itself carries no vendor scaffolding.
    assert!(!has_vendor_scaffolding(ADAPTATION_NOTE));
}
