//! The TDD test selector and test-template rendering (issue #693).
//!
//! The project commits a test template such as `cargo test --locked {name}` in
//! `.agent/config/gates.yml`. The agent supplies only a selector: a repository test file and
//! an optional test name. The selector is validated against the repository, and each value
//! is single-quoted before substitution, so the agent cannot inject shell syntax into the
//! command the server runs.

use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

/// The maximum length of a test file path.
pub const MAX_TEST_FILE: usize = 1000;

/// The maximum length of a test name.
pub const MAX_TEST_NAME: usize = 500;

/// A validated test selector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestSelector {
    /// The repository-relative test file.
    pub file: String,
    /// The optional test name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl TestSelector {
    /// Validate a selector against the repository at `repo_root`.
    ///
    /// The file must be a repository-relative path to an existing regular file inside the
    /// root, after symlinks resolve, and must not be a secret path. The name, when present,
    /// must be 1 to [`MAX_TEST_NAME`] characters. Neither value may hold control
    /// characters.
    ///
    /// # Errors
    ///
    /// Returns a message that names the rejected field.
    pub fn validate(repo_root: &Path, file: &str, name: Option<&str>) -> Result<Self, String> {
        let length = file.chars().count();
        if !(1..=MAX_TEST_FILE).contains(&length) {
            return Err(format!(
                "`test_file` must be 1 to {MAX_TEST_FILE} characters"
            ));
        }
        if file.chars().any(char::is_control) {
            return Err("`test_file` must not contain control characters".to_string());
        }
        let relative = Path::new(file);
        if relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
        {
            return Err(format!(
                "`test_file` must be a path inside the repository, but it was `{file}`"
            ));
        }
        if crate::config::is_secret_path(relative) {
            return Err(format!("`test_file` names a secret path: `{file}`"));
        }
        let root = std::fs::canonicalize(repo_root)
            .map_err(|error| format!("could not resolve the repository root: {error}"))?;
        let resolved = std::fs::canonicalize(repo_root.join(relative))
            .map_err(|_| format!("`test_file` does not exist: `{file}`"))?;
        if !resolved.starts_with(&root) {
            return Err(format!(
                "`test_file` resolves outside the repository: `{file}`"
            ));
        }
        if !resolved.is_file() {
            return Err(format!("`test_file` is not a file: `{file}`"));
        }
        if let Some(name) = name {
            let length = name.chars().count();
            if !(1..=MAX_TEST_NAME).contains(&length) {
                return Err(format!(
                    "`test_name` must be 1 to {MAX_TEST_NAME} characters"
                ));
            }
            if name.chars().any(char::is_control) {
                return Err("`test_name` must not contain control characters".to_string());
            }
        }
        Ok(Self {
            file: file.to_string(),
            name: name.map(str::to_string),
        })
    }

    /// Render `template`, replacing `{file}` and `{name}` with shell-quoted values.
    ///
    /// # Errors
    ///
    /// Returns a message when the template has neither placeholder, or uses `{name}` when
    /// the selector has no test name.
    pub fn render(&self, template: &str) -> Result<String, String> {
        let uses_file = template.contains("{file}");
        let uses_name = template.contains("{name}");
        if !uses_file && !uses_name {
            return Err(
                "the `test` template in .agent/config/gates.yml must contain `{file}` or `{name}`, so it runs only the selected test"
                    .to_string(),
            );
        }
        let mut rendered = template.replace("{file}", &shell_quote(&self.file));
        if uses_name {
            let Some(name) = &self.name else {
                return Err(
                    "the `test` template uses `{name}`, so the call must supply `test_name`"
                        .to_string(),
                );
            };
            rendered = rendered.replace("{name}", &shell_quote(name));
        }
        Ok(rendered)
    }

    /// The SHA-256 of the test file's current bytes.
    ///
    /// # Errors
    ///
    /// Returns a message when the file cannot be read.
    pub fn file_sha256(&self, repo_root: &Path) -> Result<String, String> {
        std::fs::read(repo_root.join(&self.file))
            .map(|bytes| crate::engine::digest::sha256(&bytes))
            .map_err(|error| format!("could not read `{}`: {error}", self.file))
    }
}

/// Quote `value` for `/bin/sh` so it is one literal word.
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
#[path = "test_selector_tests.rs"]
mod tests;
