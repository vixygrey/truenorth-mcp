//! Engine layer: YAML spec parsing and validation, gate execution, tier transforms,
//! the file watcher, git context, and ontology scanning.
//!
//! Each submodule is a skeleton stub for the crate scaffold (task 1). The real logic
//! lands in later tasks, so the module tree matches the design (§1) up front.

pub mod adapters;
pub mod agent_ws;
pub mod agnostic;
pub mod backlog;
pub mod cockpit;
pub mod cockpit_json;
pub mod cockpit_json_migration;
pub mod cockpit_json_transaction;
pub mod commit_check;
pub mod digest;
pub mod edit_check;
pub mod edit_payload;
pub mod evidence;
pub mod features;
pub mod file_class;
pub mod gate_diagnostics;
pub mod gate_runner;
pub mod gates_config;
pub mod git;
pub mod git_hooks;
pub mod graph;
pub mod mutation;
pub mod ontology_scan;
pub mod phase;
pub mod profile;
pub mod regex_util;
pub mod skill;
pub mod skill_contract;
pub mod skill_parser;
pub mod skill_validate;
pub mod spec;
pub mod tdd;
pub mod test_integrity;
pub mod test_selector;
pub mod tier;
pub mod validate;
pub mod watcher;
pub mod workspace_upgrade;
pub mod workspace_validation;
pub mod yaml;
