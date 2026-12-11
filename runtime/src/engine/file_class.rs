//! Classify repository files as test, build, implementation, or other (issue #695).
//!
//! The commit check and the edit check both decide by what a file is, not by what the
//! agent calls the change. The first matching class wins:
//!
//! 1. **Test**: a default test pattern, or a `test_paths` glob from the committed
//!    `.agent/config/gates.yml`, which replaces the defaults.
//! 2. **Build**: a manifest, lockfile, or build script.
//! 3. **Implementation**: a source-code extension.
//! 4. **Other**: everything else, such as docs, CI config, and `.agent/`.
//!
//! Test patterns are deliberately narrow and case-sensitive. A path classified as a test
//! is the easy route past both checks, so a default only covers a convention that a test
//! runner actually uses.

use std::sync::OnceLock;

use regex::Regex;

/// A file's class for the commit and edit checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileClass {
    Test,
    Build,
    Implementation,
    Other,
}

/// The maximum number of `test_paths` globs.
pub const MAX_TEST_PATHS: usize = 200;

/// The JavaScript and TypeScript extensions that test-file patterns cover.
const SCRIPT_EXTENSIONS: [&str; 8] = ["js", "jsx", "ts", "tsx", "mjs", "cjs", "mts", "cts"];

/// Default test directories and file names, as globs.
const TEST_GLOBS: [&str; 34] = [
    "**/test/**",
    "**/tests/**",
    "**/__tests__/**",
    "**/__mocks__/**",
    "**/e2e/**",
    "**/benches/**",
    "**/testdata/**",
    "**/spec/**",
    "**/src/test/**",
    "**/src/androidTest/**",
    "**/Tests/**",
    "**/*.Tests/**",
    "**/tests.rs",
    "**/*_test.go",
    "**/test_*.py",
    "**/*_test.py",
    "**/conftest.py",
    "**/tests.py",
    "**/*Test.java",
    "**/*Test.kt",
    "**/*Tests.kt",
    "**/*_spec.rb",
    "**/*_test.rb",
    "**/*Tests.cs",
    "**/*Test.cs",
    "**/*Tests.swift",
    "**/*Test.php",
    "**/*Spec.scala",
    "**/*Test.scala",
    "**/*_test.cc",
    "**/*_test.cpp",
    "**/*_unittest.cc",
    // JavaScript and TypeScript `*.test.*` and `*.spec.*` are added per extension.
    "**/*.test.__SCRIPT__",
    "**/*.spec.__SCRIPT__",
];

/// Build manifests, lockfiles, and build scripts, as globs.
const BUILD_GLOBS: [&str; 40] = [
    "**/Cargo.toml",
    "**/Cargo.lock",
    "**/build.rs",
    "**/rust-toolchain.toml",
    "**/.cargo/config.toml",
    "**/package.json",
    "**/package-lock.json",
    "**/npm-shrinkwrap.json",
    "**/pnpm-lock.yaml",
    "**/yarn.lock",
    "**/bun.lock",
    "**/bun.lockb",
    "**/deno.json",
    "**/tsconfig.json",
    "**/go.mod",
    "**/go.sum",
    "**/pyproject.toml",
    "**/requirements*.txt",
    "**/poetry.lock",
    "**/uv.lock",
    "**/Pipfile",
    "**/Pipfile.lock",
    "**/setup.py",
    "**/setup.cfg",
    "**/Gemfile",
    "**/Gemfile.lock",
    "**/pom.xml",
    "**/*.gradle",
    "**/*.gradle.kts",
    "**/build.sbt",
    "**/composer.json",
    "**/composer.lock",
    "**/Package.swift",
    "**/*.csproj",
    "**/*.sln",
    "**/Directory.Build.props",
    "**/CMakeLists.txt",
    "**/*.cmake",
    "**/meson.build",
    "**/Makefile",
];

/// Source-code extensions.
const IMPLEMENTATION_EXTENSIONS: [&str; 24] = [
    "rs", "go", "js", "jsx", "ts", "tsx", "mjs", "cjs", "mts", "cts", "py", "java", "kt", "rb",
    "cs", "swift", "php", "scala", "c", "h", "cc", "cpp", "hpp", "sh",
];

/// The test patterns a classifier uses.
#[derive(Debug, Clone)]
enum TestPatterns {
    Default,
    Custom(Vec<Regex>),
}

/// Classifies repository-relative paths.
#[derive(Debug, Clone)]
pub struct Classifier {
    tests: TestPatterns,
}

impl Default for Classifier {
    fn default() -> Self {
        Self {
            tests: TestPatterns::Default,
        }
    }
}

impl Classifier {
    /// A classifier whose test patterns are `globs`, replacing the defaults.
    ///
    /// # Errors
    ///
    /// Returns a message when the list is empty or too long, or a glob is blank,
    /// absolute, or contains a `..` segment.
    pub fn with_test_paths(globs: &[String]) -> Result<Self, String> {
        if globs.is_empty() || globs.len() > MAX_TEST_PATHS {
            return Err(format!(
                "`test_paths` must list 1 to {MAX_TEST_PATHS} globs"
            ));
        }
        let patterns = globs
            .iter()
            .map(|glob| {
                let glob = glob.trim();
                if glob.is_empty() || glob.starts_with('/') || glob.split('/').any(|part| part == "..")
                {
                    return Err(format!(
                        "`test_paths` entry `{glob}` must be a non-empty path relative to the repository root"
                    ));
                }
                glob_regex(glob)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            tests: TestPatterns::Custom(patterns),
        })
    }

    /// Classify a repository-relative path.
    pub fn classify(&self, path: &str) -> FileClass {
        let path = path.strip_prefix("./").unwrap_or(path);
        let tests = match &self.tests {
            TestPatterns::Default => default_test_patterns(),
            TestPatterns::Custom(patterns) => patterns.as_slice(),
        };
        if tests.iter().any(|pattern| pattern.is_match(path)) {
            return FileClass::Test;
        }
        if build_patterns()
            .iter()
            .any(|pattern| pattern.is_match(path))
        {
            return FileClass::Build;
        }
        let extension = std::path::Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str());
        if extension.is_some_and(|extension| IMPLEMENTATION_EXTENSIONS.contains(&extension)) {
            return FileClass::Implementation;
        }
        FileClass::Other
    }
}

fn default_test_patterns() -> &'static [Regex] {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        TEST_GLOBS
            .iter()
            .flat_map(|glob| {
                if glob.contains("__SCRIPT__") {
                    SCRIPT_EXTENSIONS
                        .iter()
                        .map(|extension| glob.replace("__SCRIPT__", extension))
                        .collect::<Vec<_>>()
                } else {
                    vec![(*glob).to_string()]
                }
            })
            .map(|glob| glob_regex(&glob).expect("default test globs are valid"))
            .collect()
    })
}

fn build_patterns() -> &'static [Regex] {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        BUILD_GLOBS
            .iter()
            .map(|glob| glob_regex(glob).expect("build globs are valid"))
            .collect()
    })
}

/// Compile a glob to an anchored regex.
///
/// `**/` matches zero or more directories, a trailing `/**` matches anything below a
/// directory, `*` matches within one path segment, and `?` matches one character other
/// than `/`. Everything else is literal.
///
/// # Errors
///
/// Returns a message when the resulting regex does not compile.
pub fn glob_regex(glob: &str) -> Result<Regex, String> {
    let mut pattern = String::from("^");
    let mut rest = glob;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("**/") {
            pattern.push_str("(?:[^/]*/)*");
            rest = after;
        } else if rest == "/**" {
            pattern.push_str("/.*");
            rest = "";
        } else if let Some(after) = rest.strip_prefix("**") {
            pattern.push_str(".*");
            rest = after;
        } else if let Some(after) = rest.strip_prefix('*') {
            pattern.push_str("[^/]*");
            rest = after;
        } else if let Some(after) = rest.strip_prefix('?') {
            pattern.push_str("[^/]");
            rest = after;
        } else {
            let next = rest.chars().next().expect("non-empty");
            pattern.push_str(&regex::escape(&next.to_string()));
            rest = &rest[next.len_utf8()..];
        }
    }
    pattern.push('$');
    Regex::new(&pattern).map_err(|error| format!("invalid glob `{glob}`: {error}"))
}

#[cfg(test)]
#[path = "file_class_tests.rs"]
mod tests;
