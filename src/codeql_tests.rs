// Copyright (c) 2026 Code Infinity
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests for `tina4 codeql` (kept out of codeql.rs so the metrics gate measures production code only).

use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh temp tree with the given (relative path, content) files.
fn tree(files: &[(&str, &str)]) -> std::path::PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("tina4_codeql_{}_{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (rel, content) in files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    }
    dir
}

const NODE_BACKEND: &str = r#"{"dependencies":{"tina4-nodejs":"3.0.0"}}"#;
const JS_FRONTEND: &str = r#"{"dependencies":{"tina4js":"1.0.0"}}"#;

#[test]
fn detects_app_in_subfolders() {
    let root = tree(&[("backend/package.json", NODE_BACKEND), ("frontend/package.json", JS_FRONTEND)]);
    let d = detect_source_languages(&root);
    assert_eq!(d.languages, vec!["javascript-typescript".to_string()]);
    assert!(!d.php);
}

#[test]
fn detects_the_union_of_several_languages() {
    let root = tree(&[
        ("backend/package.json", NODE_BACKEND),
        ("api/pyproject.toml", "[project]\nname='x'\ndependencies=['tina4-python']\n"),
        ("worker/Gemfile", "gem 'tina4ruby'\n"),
    ]);
    let mut langs = detect_source_languages(&root).languages;
    langs.sort();
    assert_eq!(langs, vec!["javascript-typescript", "python", "ruby"]);
}

#[test]
fn detects_at_the_root_too() {
    let root = tree(&[("package.json", NODE_BACKEND)]);
    assert_eq!(detect_source_languages(&root).languages, vec!["javascript-typescript".to_string()]);
}

#[test]
fn does_not_look_inside_dependency_or_hidden_folders() {
    let root = tree(&[
        ("node_modules/pkg/package.json", NODE_BACKEND),
        ("vendor/x/composer.json", r#"{"name":"tina4/x"}"#),
        (".git/hooks/package.json", NODE_BACKEND),
        ("target/Gemfile", "gem 'tina4ruby'\n"),
    ]);
    assert_eq!(detect_source_languages(&root), Detected::default());
}

#[test]
fn does_not_descend_past_one_level() {
    let root = tree(&[("a/b/package.json", NODE_BACKEND)]);
    assert_eq!(detect_source_languages(&root), Detected::default());
}

#[test]
fn nothing_found_is_empty() {
    let root = tree(&[("README.md", "hi")]);
    assert_eq!(detect_source_languages(&root), Detected::default());
}

#[test]
fn php_is_flagged_not_scanned() {
    let root = tree(&[("site/composer.json", r#"{"require":{"tina4stack/tina4php":"*"}}"#)]);
    let d = detect_source_languages(&root);
    assert!(d.languages.is_empty());
    assert!(d.php);
}

#[test]
fn detection_uses_the_given_root_not_the_cwd() {
    // The cwd of the test process is the crate (a Rust project: nothing to
    // find), the root below holds a Node app.
    let root = tree(&[("package.json", NODE_BACKEND)]);
    assert_ne!(std::env::current_dir().unwrap(), root);
    assert_eq!(detect_source_languages(&root).languages, vec!["javascript-typescript".to_string()]);
}

#[test]
fn exit_code_is_zero_only_when_clean_and_nothing_failed() {
    assert_eq!(exit_code(0, 0), 0);
    assert_eq!(exit_code(8, 0), 8);
    assert_eq!(exit_code(0, 1), 2);
    assert_eq!(exit_code(0, 3), 2);
    assert_eq!(exit_code(5, 1), 5);
}

#[test]
fn a_language_whose_database_create_fails_is_reported_failed() {
    // A program that cannot be started is the real "could not scan" case
    // (no toolchain): the command fails for real, nothing is stubbed.
    let work = tree(&[]);
    let langs = vec!["python".to_string(), "ruby".to_string()];
    let (total, failed) = scan("tina4-no-such-codeql-binary", &work, &langs, &work);
    assert_eq!(total, 0);
    assert_eq!(failed, langs);
    assert_eq!(exit_code(total, failed.len()), 2);
}

#[test]
fn no_languages_means_nothing_failed() {
    let work = tree(&[]);
    let (total, failed) = scan("tina4-no-such-codeql-binary", &work, &[], &work);
    assert_eq!((total, failed.len()), (0, 0));
}
