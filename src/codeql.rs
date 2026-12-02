// Copyright (c) 2026 Code Infinity
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `tina4 codeql` -- run CodeQL locally as a pre-check, matching the repos'
//! GitHub "default setup (extended)" scan (the per-language `security-extended`
//! suite) so you see findings BEFORE CI does. Needs the codeql CLI on PATH.
//!
//! It creates a throwaway database per language, analyses it with the exact
//! suite GitHub runs, and prints findings grouped by rule. The process exit
//! code is the total finding count (a fixed 2 when a language could not be
//! scanned at all and there are no findings), so it drops into a pre-push hook:
//!   tina4 codeql || { echo "CodeQL findings -- fix before push"; exit 1; }

use colored::*;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

const PACKS: &str =
    "codeql/javascript-queries codeql/ruby-queries codeql/python-queries codeql/actions-queries";

pub fn run(path: Option<String>, mut languages: Vec<String>, no_actions: bool) -> ! {
    if !codeql_present() {
        eprintln!("{} codeql not found on PATH.", "✗".red());
        eprintln!("  Install it once:  {}", "brew install codeql".cyan());
        eprintln!("  then the packs:   codeql pack download {PACKS}");
        std::process::exit(2);
    }

    let root = match std::fs::canonicalize(path.as_deref().unwrap_or(".")) {
        Ok(p) => p,
        Err(_) => {
            eprintln!("{} no such directory", "✗".red());
            std::process::exit(2);
        }
    };

    // Auto-detect languages when none are given: the project's own language(s)
    // plus the GitHub Actions workflow scan (which flags missing-permissions /
    // unpinned-tag). PHP is deliberately skipped -- CodeQL has no PHP support, so
    // CI uses Semgrep there.
    let mut source_known = !languages.is_empty();
    if languages.is_empty() {
        let found = detect_source_languages(&root);
        if found.php {
            eprintln!(
                "{} PHP has no CodeQL support (CI uses Semgrep); skipping the source scan.",
                "note:".yellow()
            );
        }
        source_known = !found.languages.is_empty() || found.php;
        languages = found.languages;
    }
    if !source_known {
        eprintln!(
            "{} no source language detected under {} -- only the GitHub Actions workflows will be scanned. \
             Pass --language (javascript-typescript, python, ruby) to scan source.",
            "warning:".yellow(),
            root.display()
        );
    }
    if !no_actions && root.join(".github/workflows").is_dir() && !languages.iter().any(|l| l == "actions") {
        languages.push("actions".into());
    }
    if languages.is_empty() {
        eprintln!("{} no CodeQL language detected here -- pass --language", "✗".red());
        std::process::exit(2);
    }

    let work = std::env::temp_dir().join(format!("tina4-codeql-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&work);

    println!(
        "CodeQL pre-check: {}  [{}]  (suite: security-extended)",
        root.display().to_string().cyan(),
        languages.join(", ")
    );

    let (total, failed) = scan("codeql", &root, &languages, &work);

    let _ = std::fs::remove_dir_all(&work);
    println!("{}", "═".repeat(40).dimmed());
    let summary = format!("CodeQL pre-check total findings: {total}");
    println!("{}", if total == 0 { summary.green() } else { summary.red() });
    if !failed.is_empty() {
        eprintln!(
            "{} {} language(s) not scanned: {}",
            "✗".red(),
            failed.len(),
            failed.join(",")
        );
    }
    std::process::exit(exit_code(total, failed.len()));
}

/// Exit code of a run: the finding count, but a language whose scan could not
/// run must never read as clean -- a pre-push gate (`tina4 codeql || exit 1`)
/// would pass it. Findings keep their count (already non-zero); no findings but
/// a failed language gives the same fixed `2` every other error path here uses.
fn exit_code(total: usize, failed: usize) -> i32 {
    if total > 0 {
        total.min(i32::MAX as usize) as i32
    } else if failed > 0 {
        2
    } else {
        0
    }
}

/// Create + analyse a database per language with `program` (the codeql CLI).
/// Returns (total findings, languages whose database create or analyze failed).
fn scan(program: &str, root: &Path, languages: &[String], work: &Path) -> (usize, Vec<String>) {
    let mut total = 0usize;
    let mut failed: Vec<String> = Vec::new();
    for lang in languages {
        println!("{}", format!("── {lang} ──────────────────────────────").dimmed());
        let db = work.join(format!("db-{lang}"));

        let created = Command::new(program)
            .args(["database", "create"])
            .arg(&db)
            .arg(format!("--language={lang}"))
            .arg(format!("--source-root={}", root.display()))
            .args(["--overwrite", "--quiet"])
            .output();
        if !ok(&created) {
            eprintln!("  {} database create failed", "✗".red());
            print_tail(&created);
            failed.push(lang.clone());
            continue;
        }

        let pack = match lang.as_str() {
            "javascript-typescript" | "javascript" | "typescript" => "javascript",
            other => other,
        };
        let suite = format!("codeql/{pack}-queries:codeql-suites/{pack}-security-extended.qls");
        let sarif = work.join(format!("{lang}.sarif"));

        let analysed = Command::new(program)
            .args(["database", "analyze"])
            .arg(&db)
            .arg(&suite)
            .arg("--format=sarif-latest")
            .arg(format!("--output={}", sarif.display()))
            .arg("--quiet")
            .output();
        if !ok(&analysed) {
            eprintln!("  {} analyze failed", "✗".red());
            print_tail(&analysed);
            failed.push(lang.clone());
            continue;
        }

        let found = report(&sarif);
        if found == 0 {
            println!("  {}", "clean".green());
        }
        total += found;
    }
    (total, failed)
}

/// Source languages found under a scan root.
#[derive(Debug, Default, PartialEq)]
pub struct Detected {
    /// CodeQL language names, in discovery order, no duplicates.
    pub languages: Vec<String>,
    /// A PHP project was seen (CodeQL cannot scan it).
    pub php: bool,
}

/// Directories never worth descending into when looking for an app.
const SKIP_DIRS: &[&str] = &[
    "node_modules", "vendor", "target", "dist", "build", "out", "venv", "__pycache__", "site-packages", "coverage",
];

/// Detect source languages at `root` and one level below it (so a
/// `backend/` + `frontend/` layout is found), skipping hidden and dependency
/// folders. The union is returned: one repo can hold several languages.
pub fn detect_source_languages(root: &Path) -> Detected {
    let mut dirs: Vec<std::path::PathBuf> = vec![root.to_path_buf()];
    if let Ok(entries) = std::fs::read_dir(root) {
        let mut subs: Vec<std::path::PathBuf> = entries
            .flatten()
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                !name.starts_with('.') && !SKIP_DIRS.contains(&name.as_str())
            })
            .map(|e| e.path())
            .collect();
        subs.sort();
        dirs.extend(subs);
    }
    let mut out = Detected::default();
    for dir in dirs {
        let Some(info) = crate::detect::detect_language_in(&dir) else { continue };
        let lang = match info.language.as_str() {
            "nodejs" | "tina4js" => "javascript-typescript",
            "python" => "python",
            "ruby" => "ruby",
            "php" => {
                out.php = true;
                continue;
            }
            _ => continue,
        };
        if !out.languages.iter().any(|l| l == lang) {
            out.languages.push(lang.to_string());
        }
    }
    out
}

fn codeql_present() -> bool {
    Command::new("codeql")
        .arg("version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn ok(out: &std::io::Result<std::process::Output>) -> bool {
    out.as_ref().map(|o| o.status.success()).unwrap_or(false)
}

fn print_tail(out: &std::io::Result<std::process::Output>) {
    if let Ok(o) = out {
        for line in String::from_utf8_lossy(&o.stderr).lines().rev().take(6).collect::<Vec<_>>().into_iter().rev() {
            eprintln!("    {line}");
        }
    }
}

/// Parse the SARIF, print findings grouped by rule, return the count.
fn report(sarif: &Path) -> usize {
    let data = match std::fs::read_to_string(sarif) {
        Ok(d) => d,
        Err(_) => return 0,
    };
    let v: serde_json::Value = match serde_json::from_str(&data) {
        Ok(v) => v,
        Err(_) => return 0,
    };
    let results = v["runs"][0]["results"].as_array().cloned().unwrap_or_default();

    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in &results {
        let rid = r["ruleId"].as_str().unwrap_or("?").to_string();
        let loc = &r["locations"][0]["physicalLocation"];
        let file = loc["artifactLocation"]["uri"].as_str().unwrap_or("?");
        let line = loc["region"]["startLine"]
            .as_i64()
            .map(|n| n.to_string())
            .unwrap_or_else(|| "?".into());
        by.entry(rid).or_default().push(format!("{file}:{line}"));
    }
    for (rid, sites) in &by {
        println!("  {} {}", format!("[{}]", sites.len()).yellow(), rid);
        for s in sites.iter().take(6) {
            println!("        {}", s.dimmed());
        }
        if sites.len() > 6 {
            println!("        ... +{} more", sites.len() - 6);
        }
    }
    results.len()
}

#[cfg(test)]
mod tests {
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
}
