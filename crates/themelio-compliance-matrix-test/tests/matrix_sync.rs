//! The matrix sync gate. Two directions must agree:
//!
//!  1. every **live** (non-`PLANNED`) test reference in `docs/compliance.md`
//!     points at a test file that exists on disk; and
//!  2. every on-disk `compliance_*.rs` / `proptest_*.rs` test file is
//!     referenced by a **live** matrix row (no orphan tests).
//!
//! A row whose test does not exist yet must be marked `PLANNED — …`; the marker
//! drops when the test lands. This is what keeps the matrix an honest evidence
//! index rather than an aspirational wishlist.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    // CARGO_MANIFEST_DIR = <root>/crates/themelio-compliance-matrix-test
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("canonicalize workspace root")
}

fn matrix(root: &Path) -> String {
    std::fs::read_to_string(root.join("docs/compliance.md")).expect("read docs/compliance.md")
}

fn is_test_path(token: &str) -> bool {
    token.starts_with("crates/")
        && token.contains("/tests/")
        && Path::new(token).extension().is_some_and(|ext| ext == "rs")
        && (token.contains("compliance_") || token.contains("proptest_"))
        // Exclude prose path-*patterns* (wildcards / `<placeholders>`) from the
        // "Adding a new compliance test" section — they are not references.
        && !token.contains(['*', '<', '>'])
}

/// Every `(relative_path, planned)` test reference in the matrix. A reference
/// is `planned` when its line carries the `PLANNED` marker.
fn references(text: &str) -> Vec<(String, bool)> {
    let mut refs = Vec::new();
    for line in text.lines() {
        let planned = line.contains("PLANNED");
        for token in line.split(|c: char| c.is_whitespace() || c == '`' || c == '|') {
            let token = token.trim();
            if is_test_path(token) {
                refs.push((token.to_string(), planned));
            }
        }
    }
    refs
}

/// Relative paths of every on-disk `compliance_*.rs` / `proptest_*.rs` under
/// `crates/*/tests/`.
fn on_disk_tests(root: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let crates_dir = root.join("crates");
    for crate_entry in std::fs::read_dir(&crates_dir).expect("read crates/") {
        let crate_entry = crate_entry.expect("crate dir entry");
        let tests_dir = crate_entry.path().join("tests");
        if !tests_dir.is_dir() {
            continue;
        }
        let crate_name = crate_entry.file_name();
        let crate_name = crate_name.to_str().expect("utf8 crate name");
        for test_entry in std::fs::read_dir(&tests_dir).expect("read tests/") {
            let path = test_entry.expect("test entry").path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with("compliance_") || name.starts_with("proptest_") {
                found.insert(format!("crates/{crate_name}/tests/{name}"));
            }
        }
    }
    found
}

#[test]
fn every_live_reference_has_a_test_file() {
    let root = workspace_root();
    let mut missing: Vec<String> = references(&matrix(&root))
        .into_iter()
        .filter(|(_, planned)| !planned)
        .map(|(path, _)| path)
        .filter(|path| !root.join(path).is_file())
        .collect();
    missing.sort();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "matrix rows reference test files that do not exist — add the test or mark the row `PLANNED — …`:\n{}",
        missing.join("\n")
    );
}

#[test]
fn every_test_file_is_referenced_live() {
    let root = workspace_root();
    let live: BTreeSet<String> = references(&matrix(&root))
        .into_iter()
        .filter(|(_, planned)| !planned)
        .map(|(path, _)| path)
        .collect();
    let orphans: Vec<String> = on_disk_tests(&root)
        .into_iter()
        .filter(|path| !live.contains(path))
        .collect();
    assert!(
        orphans.is_empty(),
        "compliance test files exist but no live matrix row references them:\n{}",
        orphans.join("\n")
    );
}
