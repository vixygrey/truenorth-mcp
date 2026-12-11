//! The opt-in harness adapters for the edit check (issue #695).
//!
//! Each adapter runs `truenorth-mcp check-edit --payload <harness>` before the harness's
//! file edit tools. The files live in `runtime/adapters/` and are embedded here, so the
//! shipped binary and the tests use the same bytes.

use crate::engine::edit_payload::Harness;

/// One harness adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adapter {
    /// The harness the adapter is for.
    pub harness: Harness,
    /// Where the file goes, relative to the repository root.
    pub target: &'static str,
    /// The file contents.
    pub contents: &'static str,
}

/// The adapter for `harness`.
pub fn adapter(harness: Harness) -> Adapter {
    let (target, contents) = match harness {
        Harness::ClaudeCode => (
            ".claude/settings.json",
            include_str!("../../adapters/claude-code.settings.json"),
        ),
        Harness::Codex => (
            ".codex/hooks.json",
            include_str!("../../adapters/codex.hooks.json"),
        ),
        Harness::Copilot => (
            ".github/hooks/truenorth-check-edit.json",
            include_str!("../../adapters/copilot.hooks.json"),
        ),
        Harness::Pi => (
            ".pi/extensions/truenorth-check-edit.ts",
            include_str!("../../adapters/pi.ts"),
        ),
        Harness::OhMyPi => (
            ".omp/hooks/pre/truenorth-check-edit.ts",
            include_str!("../../adapters/oh-my-pi.ts"),
        ),
        Harness::OpenCode => (
            ".opencode/plugins/truenorth-check-edit.ts",
            include_str!("../../adapters/opencode.ts"),
        ),
    };
    Adapter {
        harness,
        target,
        contents,
    }
}
