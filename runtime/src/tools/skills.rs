//! Skills tools: the `get_skill` tool (task 8a).
//!
//! The legacy catalog tools live in the sibling `catalog` module (task 8b).
//!
//! `get_skill` returns a skill's `SKILL.md` as written. An unresolved name is rejected
//! without a payload (Requirement 6.3). The `tier` argument was removed in 3.0.0 (#743),
//! and a call that still passes it is rejected with a message that says so.
//!
//! Requirements: 6.1, 6.3. Design: Part II §2.
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::Deserialize;

use crate::engine::agnostic::ADAPTATION_NOTE;
use crate::engine::skill::{SkillError, read_skill_raw};
use crate::server::TrueNorthServer;
use crate::tools::result;

/// The `get_skill` input contract (design §2).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetSkillArgs {
    /// The skill directory name (verb-noun, kebab-case).
    pub name: String,
    /// The removed rendering tier. Hidden from the schema and accepted only so a caller
    /// that still sends it gets a clear error instead of a silent default.
    #[serde(default)]
    #[schemars(skip)]
    pub tier: Option<serde_json::Value>,
}

/// The error for a call that still passes the removed `tier` argument.
const TIER_REMOVED: &str = "the `tier` argument was removed in TrueNorth-MCP 3.0.0. \
Call get_skill with `name` only. It returns the skill as written.";

#[tool_router(router = skills_router, vis = "pub")]
impl TrueNorthServer {
    /// Read a skill's `SKILL.md` as written.
    #[tool(description = "Read a skill's SKILL.md as written.")]
    pub async fn get_skill(
        &self,
        params: Parameters<GetSkillArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let args = params.0;
        if args.tier.is_some() {
            return Err(ErrorData::invalid_params(TIER_REMOVED, None));
        }
        let raw = read_skill_raw(&self.ctx.repo_root, &args.name).map_err(skill_error)?;
        // The skill content is the first block, byte-identical to the file (Requirement
        // 6.6). A second block states that no model-specific or harness-specific
        // adaptation was applied, since the server never identifies the client
        // (Requirement 11.5). The content is identical for every client (Requirements
        // 11.2, 11.3).
        result::success(
            vec![
                ContentBlock::text(raw.markdown),
                ContentBlock::text(ADAPTATION_NOTE),
            ],
            self.ctx.token_caps,
        )
    }
}

/// Map a skill resolution error to an MCP error (Requirement 6.3).
fn skill_error(error: SkillError) -> ErrorData {
    match error {
        SkillError::InvalidName(_) | SkillError::PathEscape(_) | SkillError::NotFound(_) => {
            ErrorData::invalid_params(error.to_string(), None)
        }
        SkillError::Read { .. } => ErrorData::internal_error(error.to_string(), None),
    }
}

/// A test-only helper: the raw skill a `get_skill` call would render, for asserting the
/// resolution path without an rmcp round-trip.
#[cfg(test)]
fn resolve_for_test(
    repo_root: &std::path::Path,
    name: &str,
) -> Result<crate::engine::skill::RawSkill, SkillError> {
    read_skill_raw(repo_root, name)
}

// Tests live in a sibling file to hold this module under the size guidance. The
// `#[path]` include keeps them a child module of `skills`.
#[cfg(test)]
#[path = "skills_tests.rs"]
mod tests;
