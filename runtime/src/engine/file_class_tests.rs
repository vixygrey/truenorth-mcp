//! Unit tests for repository file classification (issue #695).
//!
//! Included from `file_class.rs` via `#[path]`, so `super` is the module.

use super::*;

fn class(path: &str) -> FileClass {
    Classifier::default().classify(path)
}

#[test]
fn default_test_patterns_cover_each_language() {
    for path in [
        "tests/api.rs",
        "crates/core/tests/api.rs",
        "benches/speed.rs",
        "src/foo/tests.rs",
        "pkg/store/store_test.go",
        "pkg/store/testdata/input.json",
        "web/src/button.test.tsx",
        "web/src/button.spec.ts",
        "lib/util.test.mjs",
        "web/src/__tests__/button.js",
        "web/src/__mocks__/api.js",
        "web/e2e/login.ts",
        "test_users.py",
        "app/users_test.py",
        "app/conftest.py",
        "app/tests.py",
        "src/test/java/AppTest.java",
        "app/src/androidTest/MainTest.kt",
        "UserTest.kt",
        "UserTests.kt",
        "spec/user_spec.rb",
        "lib/user_test.rb",
        "App.Tests/UserTests.cs",
        "UserTest.cs",
        "Tests/AppTests/LoginTests.swift",
        "Sources/LoginTests.swift",
        "src/UserTest.php",
        "src/UserSpec.scala",
        "src/UserTest.scala",
        "src/parser_test.cc",
        "src/parser_test.cpp",
        "src/parser_unittest.cc",
        "test/helpers.sh",
    ] {
        assert_eq!(class(path), FileClass::Test, "{path}");
    }
}

#[test]
fn narrow_patterns_do_not_catch_ordinary_names() {
    // `specs/` belongs to spec frameworks, and name fragments are not test markers.
    for (path, expected) in [
        ("specs/001-feature/plan.md", FileClass::Other),
        ("specs/001-feature/tasks.ts", FileClass::Implementation),
        ("src/contest.py", FileClass::Implementation),
        ("src/latest.rs", FileClass::Implementation),
        ("src/testing_utils.go", FileClass::Implementation),
        ("fixtures/seed.js", FileClass::Implementation),
        ("mocks/server.ts", FileClass::Implementation),
        ("src/tests_helper.rs", FileClass::Implementation),
    ] {
        assert_eq!(class(path), expected, "{path}");
    }
}

#[test]
fn matching_is_case_sensitive() {
    assert_eq!(class("Tests/App/LoginTests.swift"), FileClass::Test);
    assert_eq!(class("TESTS/login.rs"), FileClass::Implementation);
}

#[test]
fn build_files_are_recognized_at_any_depth() {
    for path in [
        "Cargo.toml",
        "crates/core/Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "rust-toolchain.toml",
        ".cargo/config.toml",
        "package.json",
        "web/package-lock.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "bun.lock",
        "bun.lockb",
        "deno.json",
        "tsconfig.json",
        "go.mod",
        "go.sum",
        "pyproject.toml",
        "requirements.txt",
        "requirements-dev.txt",
        "poetry.lock",
        "uv.lock",
        "Pipfile",
        "Pipfile.lock",
        "setup.py",
        "setup.cfg",
        "Gemfile",
        "Gemfile.lock",
        "pom.xml",
        "build.gradle",
        "settings.gradle.kts",
        "build.sbt",
        "composer.json",
        "composer.lock",
        "Package.swift",
        "App/App.csproj",
        "App.sln",
        "Directory.Build.props",
        "CMakeLists.txt",
        "cmake/deps.cmake",
        "meson.build",
        "Makefile",
    ] {
        assert_eq!(class(path), FileClass::Build, "{path}");
    }
}

#[test]
fn source_extensions_are_implementation_and_the_rest_is_other() {
    for path in [
        "src/lib.rs",
        "main.go",
        "src/app.tsx",
        "app/models.py",
        "src/Main.java",
        "lib/user.rb",
        "src/Program.cs",
        "Sources/App.swift",
        "src/index.php",
        "src/Main.scala",
        "src/parser.c",
        "include/parser.h",
        "src/parser.cpp",
        "scripts/release.sh",
    ] {
        assert_eq!(class(path), FileClass::Implementation, "{path}");
    }
    for path in [
        "README.md",
        "docs/guide.md",
        ".github/workflows/ci.yml",
        ".agent/tasks/state.json",
        ".agent/config/gates.yml",
        "LICENSE",
        "assets/logo.png",
    ] {
        assert_eq!(class(path), FileClass::Other, "{path}");
    }
}

#[test]
fn the_first_matching_class_wins() {
    // `setup.py` is a build file even though `.py` is a source extension, and a test
    // directory wins over everything.
    assert_eq!(class("setup.py"), FileClass::Build);
    assert_eq!(class("tests/fixtures/Cargo.toml"), FileClass::Test);
}

#[test]
fn test_paths_replace_the_defaults() {
    let custom = Classifier::with_test_paths(&[
        "src/**/*_tests.rs".to_string(),
        "integration/**".to_string(),
    ])
    .expect("valid globs");
    assert_eq!(
        custom.classify("src/engine/cockpit_tests.rs"),
        FileClass::Test
    );
    assert_eq!(custom.classify("integration/api.rs"), FileClass::Test);
    assert_eq!(
        custom.classify("tests/api.rs"),
        FileClass::Implementation,
        "the defaults no longer apply"
    );
    assert_eq!(
        custom.classify("Cargo.toml"),
        FileClass::Build,
        "build files stay"
    );
}

#[test]
fn glob_syntax_matches_segments_and_depth() {
    let cases = [
        ("*.rs", "lib.rs", true),
        ("*.rs", "src/lib.rs", false),
        ("**/*.rs", "lib.rs", true),
        ("**/*.rs", "src/a/lib.rs", true),
        ("src/**", "src/a/b.rs", true),
        ("src/**", "src", false),
        ("src/*/mod.rs", "src/a/mod.rs", true),
        ("src/*/mod.rs", "src/a/b/mod.rs", false),
        ("test_?.py", "test_a.py", true),
        ("test_?.py", "test_ab.py", false),
        ("a.b", "axb", false),
    ];
    for (glob, path, expected) in cases {
        let regex = glob_regex(glob).expect("valid glob");
        assert_eq!(regex.is_match(path), expected, "{glob} vs {path}");
    }
}

#[test]
fn invalid_test_paths_are_rejected() {
    for bad in ["", "/abs/**", "../outside/**", "a/../b", "  "] {
        assert!(
            Classifier::with_test_paths(&[bad.to_string()]).is_err(),
            "{bad:?} must be rejected"
        );
    }
    assert!(
        Classifier::with_test_paths(&[]).is_err(),
        "an empty list is rejected"
    );
}
