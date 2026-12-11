//! Tests for the skills tools (task 8a).
//!
//! Included from `skills.rs` via `#[path]`, so `super` is the skills module.
//!
//! Requirements: 6.1, 6.3.

use super::*;
use std::fs;
use tempfile::tempdir;

use crate::engine::features::{Features, TokenCaps};
use crate::server::ServerContext;

fn make_skill(root: &std::path::Path, name: &str, body: &str) {
    let dir = root.join("skills").join(name);
    fs::create_dir_all(&dir).expect("create skill dir");
    fs::write(dir.join("SKILL.md"), body).expect("write SKILL.md");
}

fn server_with_cap(root: &std::path::Path, tool_payload_tokens: usize) -> TrueNorthServer {
    TrueNorthServer::from_context(ServerContext::with_config(
        root.to_path_buf(),
        Features::default(),
        TokenCaps {
            tool_payload_tokens,
        },
    ))
}

#[test]
fn resolve_reads_the_skill_markdown() {
    // The resolution path a get_skill call takes: read the raw markdown.
    let dir = tempdir().expect("temp dir");
    let root = dir.path();
    make_skill(root, "develop-tdd", "# TDD\n\nBody.\n");
    let raw = resolve_for_test(root, "develop-tdd").expect("resolve");
    assert!(raw.markdown.contains("# TDD"));
}

#[test]
fn resolve_errors_on_unresolved_name() {
    // Requirement 6.3: an unresolved name yields an error, mapped to invalid params.
    let dir = tempdir().expect("temp dir");
    let error = resolve_for_test(dir.path(), "absent").expect_err("missing skill");
    let mcp = skill_error(error);
    assert!(mcp.message.contains("not found"), "{}", mcp.message);
    assert!(mcp.message.contains("absent"), "{}", mcp.message);
}

#[tokio::test]
async fn get_skill_returns_the_markdown_as_written() {
    let repo = tempdir().expect("temporary repository");
    let markdown = "# Skill\n\n<thinking>kept</thinking>\n- [ ] Do the work.\n";
    make_skill(repo.path(), "plain-skill", markdown);
    let result = server_with_cap(repo.path(), 4_000)
        .get_skill(Parameters(GetSkillArgs {
            name: "plain-skill".into(),
            tier: None,
        }))
        .await
        .expect("skill reads");
    assert!(matches!(&result.content[0], ContentBlock::Text(text) if text.text == markdown));
}

#[tokio::test]
async fn get_skill_rejects_the_removed_tier_argument() {
    let repo = tempdir().expect("temporary repository");
    make_skill(repo.path(), "plain-skill", "# Skill\n");
    for tier in [serde_json::json!("lean"), serde_json::json!("full")] {
        let error = server_with_cap(repo.path(), 4_000)
            .get_skill(Parameters(GetSkillArgs {
                name: "plain-skill".into(),
                tier: Some(tier),
            }))
            .await
            .expect_err("a tier argument is rejected");
        assert!(
            error.message.contains("removed in TrueNorth-MCP 3.0.0"),
            "{}",
            error.message
        );
    }
}

#[test]
fn get_skill_schema_does_not_advertise_tier() {
    let schema = serde_json::to_value(schemars::schema_for!(GetSkillArgs)).expect("schema");
    assert!(schema["properties"].get("name").is_some(), "{schema}");
    assert!(schema["properties"].get("tier").is_none(), "{schema}");
}

#[tokio::test]
async fn oversized_skill_fails_without_truncation() {
    let repo = tempdir().expect("temporary repository");
    let markdown = format!("# Skill\n{}\n", "ordinary instruction line\n".repeat(100));
    make_skill(repo.path(), "large-skill", &markdown);
    let error = server_with_cap(repo.path(), 100)
        .get_skill(Parameters(GetSkillArgs {
            name: "large-skill".into(),
            tier: None,
        }))
        .await
        .expect_err("an oversized skill must fail");
    assert!(error.message.contains("token cap"), "{}", error.message);
    assert!(!error.message.contains("tier"), "{}", error.message);
}
