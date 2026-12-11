//! Unit tests for skip-marker detection between TDD steps (issue #694).
//!
//! Included from `test_integrity.rs` via `#[path]`, so `super` is the module. The Git tests
//! use real `git` with global and system config disabled.

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use super::*;

fn hermetic_git() -> Command {
    let mut command = Command::new("git");
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    command
}

fn git(root: &Path, args: &[&str]) {
    let ok = hermetic_git()
        .args(["-c", "user.email=t@e.st", "-c", "user.name=T"])
        .args(args)
        .current_dir(root)
        .status()
        .expect("run git")
        .success();
    assert!(ok, "git {args:?}");
}

fn write(root: &Path, relative: &str, body: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
    fs::write(path, body).expect("write");
}

fn committed_repo(files: &[(&str, &str)]) -> TempDir {
    let repo = TempDir::new().expect("repo");
    for (path, body) in files {
        write(repo.path(), path, body);
    }
    git(repo.path(), &["init", "-q", "-b", "main"]);
    git(repo.path(), &["add", "-A"]);
    git(repo.path(), &["commit", "-q", "-m", "chore: fixture"]);
    repo
}

#[test]
fn each_language_table_counts_its_skip_markers() {
    let cases = [
        (
            "a.rs",
            "#[test]\n#[ignore]\nfn a() {}\n#[ignore = \"slow\"]\nfn b() {}\n",
            2,
        ),
        (
            "a.test.js",
            "it.skip('x', f);\nxit('y', f);\ndescribe.skip('z', f);\n",
            3,
        ),
        (
            "a.spec.ts",
            "test.only('x', f);\nxdescribe('y', f);\nxtest('z', f);\n",
            3,
        ),
        (
            "test_a.py",
            "@pytest.mark.skip\ndef a(): pass\n@pytest.mark.skipif(x)\n@unittest.skip('r')\nself.skipTest('r')\npytest.skip('r')\n",
            5,
        ),
        (
            "a_test.go",
            "t.Skip(\"r\")\nt.Skipf(\"%s\", r)\nb.SkipNow()\n",
            3,
        ),
        ("README.md", "it.skip('x')\n#[ignore]\n", 0),
    ];
    for (path, text, expected) in cases {
        assert_eq!(count_markers(path, text), expected, "{path}");
    }
}

#[test]
fn ordinary_test_code_is_not_a_skip_marker() {
    let cases = [
        (
            "a.rs",
            "#[test]\nfn skip_list_is_sorted() { ignore_case(); }\n",
        ),
        (
            "a.test.js",
            "it('skips nothing', () => skipWhitespace(text));\n",
        ),
        (
            "test_a.py",
            "def test_skip_header():\n    assert skip(rows) == []\n",
        ),
        (
            "a_test.go",
            "func TestSkipList(t *testing.T) { list.Skip(2) }\n",
        ),
    ];
    for (path, text) in cases {
        assert_eq!(count_markers(path, text), 0, "{path}");
    }
}

#[test]
fn a_marker_added_after_red_is_reported_and_existing_ones_are_not() {
    let repo = committed_repo(&[("tests/a.rs", "#[test]\n#[ignore]\nfn old() {}\n")]);
    let root = repo.path();
    write(
        root,
        "tests/a.rs",
        "#[test]\n#[ignore]\nfn old() {}\n#[test]\nfn new() {}\n",
    );
    let red = snapshot(root, &["tests/a.rs".to_string()], hermetic_git);
    assert_eq!(red.get("tests/a.rs"), Some(&1));

    assert!(added_markers(root, &red, &[], hermetic_git).is_empty());

    write(
        root,
        "tests/a.rs",
        "#[test]\n#[ignore]\nfn old() {}\n#[test]\n#[ignore]\nfn new() {}\n",
    );
    let added = added_markers(root, &red, &[], hermetic_git);
    assert_eq!(
        added,
        vec![AddedMarkers {
            path: "tests/a.rs".to_string(),
            before: 1,
            after: 2,
        }]
    );
}

#[test]
fn a_file_red_did_not_record_is_compared_with_head_or_zero() {
    let repo = committed_repo(&[("tests/b.test.js", "it.skip('old', f);\n")]);
    let root = repo.path();
    let red = snapshot(root, &[], hermetic_git);
    assert!(red.is_empty(), "nothing changed at red");

    write(
        root,
        "tests/b.test.js",
        "it.skip('old', f);\nit('new', f);\n",
    );
    assert!(
        added_markers(root, &red, &[], hermetic_git).is_empty(),
        "HEAD already had one marker"
    );

    write(root, "tests/c.test.js", "xit('new file', f);\n");
    let added = added_markers(root, &red, &[], hermetic_git);
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].path, "tests/c.test.js");
    assert_eq!((added[0].before, added[0].after), (0, 1));
}

#[test]
fn snapshots_cover_changed_files_and_the_extra_paths() {
    let repo = committed_repo(&[("tests/a.rs", "fn a() {}\n"), ("src/lib.rs", "fn b() {}\n")]);
    let root = repo.path();
    write(root, "tests/a.rs", "#[ignore]\nfn a() {}\n");
    let red = snapshot(root, &["src/lib.rs".to_string()], hermetic_git);
    assert_eq!(red.get("tests/a.rs"), Some(&1), "a changed file is counted");
    assert_eq!(red.get("src/lib.rs"), Some(&0), "an extra path is counted");
}

#[test]
fn outside_a_git_repository_only_the_extra_paths_are_checked() {
    let dir = TempDir::new().expect("dir");
    write(dir.path(), "tests/a.rs", "fn a() {}\n");
    let red = snapshot(dir.path(), &["tests/a.rs".to_string()], hermetic_git);
    write(dir.path(), "tests/a.rs", "#[ignore]\nfn a() {}\n");
    let added = added_markers(dir.path(), &red, &["tests/a.rs".to_string()], hermetic_git);
    assert_eq!(added.len(), 1);
}

#[test]
fn file_evidence_flags_a_changed_or_shrunk_test_file() {
    let unchanged = TestFileEvidence::compare("tests/a.rs", "abc", Some(120), Some(("abc", 120)));
    assert!(!unchanged.changed && !unchanged.shrank && unchanged.exists);
    let grown = TestFileEvidence::compare("tests/a.rs", "abc", Some(120), Some(("def", 140)));
    assert!(grown.changed && !grown.shrank);
    let shrunk = TestFileEvidence::compare("tests/a.rs", "abc", Some(120), Some(("def", 60)));
    assert!(shrunk.changed && shrunk.shrank);
    assert_eq!(
        (shrunk.red_bytes, shrunk.current_bytes),
        (Some(120), Some(60))
    );
    let deleted = TestFileEvidence::compare("tests/a.rs", "abc", Some(120), None);
    assert!(!deleted.exists && deleted.changed);
}
