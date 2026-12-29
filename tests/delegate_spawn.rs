// Copyright (c) 2026 Code Infinity
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A delegated command must reach the framework's launcher on every OS.
//!
//! `tina4 routes` (and every other command handed to the framework CLI) spawns
//! the launcher `resolve_cli` picks: `npx tina4nodejs` for a Node project with
//! `node_modules/`, `bundle exec tina4ruby` for a Ruby project with a
//! `Gemfile.lock`. On Windows both launchers are shims (`npx.cmd`,
//! `bundle.bat`) and Rust's `Command` only appends `.exe` to a bare name, so
//! the spawn itself failed and the CLI printed
//! `Failed to run npx tina4nodejs routes: program not found` before any
//! framework code ran.
//!
//! These run the built binary against the REAL `npx` and `bundle` on PATH --
//! nothing stands in for them. The projects deliberately do not install the
//! framework, so the launcher starts and then reports the missing package;
//! npm runs offline against an empty cache so nothing is fetched. What is
//! asserted is the boundary the bug broke: the launcher ran (its own error
//! names the framework CLI) and the CLI did not fail to spawn it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_tina4");

fn lab(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tina4-delegate-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn require_on_path(tool: &str) {
    assert!(
        which::which(tool).is_ok(),
        "{tool} must be on PATH: this test drives the real {tool}, there is no stand-in"
    );
}

fn routes(dir: &Path, env: &[(&str, &Path)]) -> (Output, String) {
    let mut cmd = Command::new(BIN);
    cmd.arg("routes").current_dir(dir).env("TINA4_NO_BROWSER", "true");
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().expect("could not start the tina4 binary");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out, text)
}

fn assert_launched(text: &str, launcher: &str, framework_cli: &str) {
    assert!(
        !text.contains("Failed to run"),
        "tina4 could not spawn `{launcher}` (the Windows .cmd/.bat shim bug):\n{text}"
    );
    assert!(
        text.contains(framework_cli),
        "`{launcher}` should have run and named {framework_cli}:\n{text}"
    );
}

#[test]
fn routes_on_a_node_project_spawns_npx() {
    require_on_path("npx");
    let dir = lab("node");
    fs::write(dir.join("package.json"), r#"{"dependencies":{"tina4-nodejs":"*"}}"#).unwrap();
    fs::create_dir_all(dir.join("node_modules")).unwrap();
    let cache = dir.join("npm-cache");
    fs::create_dir_all(&cache).unwrap();

    let (out, text) = routes(
        &dir,
        &[("npm_config_offline", Path::new("true")), ("npm_config_cache", &cache)],
    );
    assert_launched(&text, "npx", "tina4nodejs");
    assert!(!out.status.success(), "tina4nodejs is not installed, so npx must fail:\n{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn routes_on_a_bundler_project_spawns_bundle() {
    require_on_path("bundle");
    let dir = lab("ruby");
    fs::write(dir.join("Gemfile"), "source \"https://rubygems.org\"\n").unwrap();
    fs::write(
        dir.join("Gemfile.lock"),
        "GEM\n  remote: https://rubygems.org/\n  specs:\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n",
    )
    .unwrap();
    fs::write(dir.join("app.rb"), "require \"tina4ruby\"\n").unwrap();

    let (out, text) = routes(&dir, &[]);
    assert_launched(&text, "bundle", "tina4ruby");
    assert!(!out.status.success(), "tina4ruby is not in the bundle, so bundle exec must fail:\n{text}");
    let _ = fs::remove_dir_all(&dir);
}
