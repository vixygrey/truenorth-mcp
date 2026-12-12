//! Serde models for the cockpit JSON files (`state.json` and `release-plan.json`).
//!
//! The state and release-plan models preserve the document verbatim (Requirement 9.3).
//! Both hold the whole document in an ordered map, so a read then a write reproduces
//! every key and value, including `null`-valued fields and any unknown field a legacy
//! file carries (Requirement 9.4). A named-field model with `skip_serializing_if` would
//! drop a present `null` field, so the map-backed model is the design that meets Property 3.
//! Typed access to the observed fields (design §3.1) comes through accessor methods.
//!
//!
//! Requirements: 9.1, 9.3, 9.4. Design: Part II §3.1, §8.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A lifecycle phase in the six-phase model.
///
/// The phase names serialize in kebab-case (`discover`, `design`, ...), matching the
/// tool contract enum (design §2). Legacy bigpowers phase names map onto this enum in
/// [`crate::engine::validate`] (Requirement 9.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// Understand the problem and current state.
    Discover,
    /// Model the domain and design the solution.
    Design,
    /// Break the work into tasks with verify commands.
    Plan,
    /// Build the change under a Red-Green-Refactor loop.
    Execute,
    /// Review and harden the change against the quality bar.
    Review,
    /// Integrate the change and advance the release.
    Integrate,
}

impl Phase {
    /// Return the immediate successor in the recurring six-phase lifecycle.
    pub const fn successor(self) -> Self {
        match self {
            Self::Discover => Self::Design,
            Self::Design => Self::Plan,
            Self::Plan => Self::Execute,
            Self::Execute => Self::Review,
            Self::Review => Self::Integrate,
            Self::Integrate => Self::Discover,
        }
    }

    /// Return the canonical kebab-case phase name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Discover => "discover",
            Self::Design => "design",
            Self::Plan => "plan",
            Self::Execute => "execute",
            Self::Review => "review",
            Self::Integrate => "integrate",
        }
    }
}

/// The `state.json` cockpit file (Requirement 9.1).
///
/// The document is held verbatim in `root`, so a read then a write preserves every key
/// and value unchanged (Requirements 9.3, 9.4). Typed accessors expose the observed
/// fields (design §3.1) without dropping unmodeled or `null`-valued keys.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct StateFile {
    /// The whole document, preserved verbatim.
    pub root: crate::engine::cockpit_json::CockpitObject,
}

impl StateFile {
    /// The active branch from the `git.branch` field, when present.
    ///
    /// A typed accessor over the preserved document. Exercised by the spec tests that
    /// verify the map-backed model exposes the observed fields (design §3.1). No tool
    /// reads it today and is compiled for tests only.
    #[cfg(test)]
    pub fn git_branch(&self) -> Option<&str> {
        self.root.get("git")?.get("branch")?.as_str()
    }

    /// Set a top-level field, inserting or replacing it in place.
    ///
    /// The write preserves every other field, so a mutation never drops a human edit
    /// (Requirement 9.3).
    pub fn set(&mut self, key: &str, value: Value) {
        self.root.insert(key.to_string(), value);
    }

    /// Read a top-level field by key, when present.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.root.get(key)
    }
}

/// The `release-plan.json` cockpit file (Requirement 9.1).
///
/// The document is held verbatim in `root`, so a read then a write preserves every key
/// and value unchanged (Requirement 9.3). Typed accessors expose the observed fields
/// (design §3.1).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct ReleasePlanFile {
    /// The whole document, preserved verbatim.
    pub root: crate::engine::cockpit_json::CockpitObject,
}

impl ReleasePlanFile {
    /// The `build_order` sequence, when present.
    ///
    /// A typed accessor over the preserved document. Exercised by the spec tests; no tool
    /// reads it today (library code uses `root.get` directly), so it carries a non-test
    /// allow rather than being deleted.
    #[cfg(test)]
    pub fn build_order(&self) -> Option<&Vec<Value>> {
        self.root.get("build_order")?.as_array()
    }

    /// Append an entry to the `build_order` sequence, creating it when absent.
    ///
    /// Every other field is preserved (Requirement 9.3). Exercised by the spec tests; no
    /// tool calls it today and is compiled for tests only.
    #[cfg(test)]
    pub fn push_build_order(&mut self, entry: Value) {
        match self
            .root
            .get_mut("build_order")
            .and_then(Value::as_array_mut)
        {
            Some(sequence) => sequence.push(entry),
            None => {
                self.root
                    .insert("build_order".to_string(), Value::Array(vec![entry]));
            }
        }
    }

    /// Read a top-level field by key, when present.
    ///
    /// Exercised by the spec tests; library code reads `root.get` directly, so this
    /// carries a non-test allow rather than being deleted.
    #[cfg(test)]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.root.get(key)
    }
}

// Tests live in a sibling file to hold this module under the size guidance. The
// `#[path]` include keeps them a child module of `spec`.
#[cfg(test)]
#[path = "spec_tests.rs"]
mod tests;
