// Copyright (c) 2026 Code Infinity
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Integration tests for scaffolding delegation.
//!
//! Phase 2 of the self-describing-client epic removed the Rust `generate` stubs:
//! `generate` (and migrate/seed/test/routes/metrics/queue/console) are no longer
//! client-owned — they are forwarded verbatim to the detected framework CLI,
//! which owns arg parsing and the real generators. These tests prove the
//! delegation wiring end-to-end with the built binary (no mocks).
//!
//! The tests that need a real framework toolchain (`generate crud`,
//! `init python`) are `#[ignore]`d by default — run them with
//! `cargo test -- --ignored`. `init js` runs everywhere: TINA4_INIT_NO_INSTALL
//! skips `npm install`. The project-detection tests run everywhere.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

const BIN: &str = env!("CARGO_BIN_EXE_tina4");
static COUNTER: AtomicU32 = AtomicU32::new(0);

fn unique_dir(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("tina4-scaffold-{}-{}-{}", std::process::id(), tag, n));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run tina4")
}

/// Is a real `tina4python` on PATH? (Spawns it — no assumptions.)
fn tina4python_available() -> bool {
    Command::new("tina4python").arg("commands").output().is_ok()
}

// ── pass-through dispatch (no framework needed) ─────────────────────

#[test]
fn generate_outside_project_fails() {
    // `generate` now forwards to the framework CLI via the pass-through path.
    // With no project to detect, that path must error cleanly, not scaffold.
    let dir = unique_dir("no-project");
    let out = run(&dir, &["generate", "model", "Product"]);
    assert!(!out.status.success(), "generate outside a project must fail");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("No Tina4 project"),
        "expected a 'No Tina4 project' error, got: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unknown_command_is_forwarded_verbatim() {
    // A command the client doesn't own (with a --flag) must reach the
    // external-subcommand pass-through — not a clap "unexpected argument"
    // error. In a non-project dir the delegate then reports no project.
    let dir = unique_dir("frob");
    let out = run(&dir, &["frobnicate", "--wat", "42"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("No Tina4 project"),
        "unknown command should hit pass-through -> delegate (no project), got: {stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
}

// ── generate delegates to the framework (real generator output) ─────

#[test]
#[ignore = "needs a locally-installed tina4python; run with: cargo test -- --ignored"]
fn generate_crud_delegates_to_framework() {
    // `crud` was NEVER a Rust generator — the deleted stub only handled
    // model/route/migration/middleware and printed "Unknown generator: crud".
    // So a WORKING `generate crud` that emits framework-shaped files proves the
    // client now delegates to the framework CLI.
    if !tina4python_available() {
        eprintln!("SKIP generate_crud_delegates_to_framework: tina4python not on PATH");
        return;
    }
    let dir = unique_dir("crud");
    // app.py alone => detected as python; no pyproject/uv.lock => resolve_cli
    // uses the globally-installed tina4python (no venv, no network).
    fs::write(dir.join("app.py"), "from tina4_python import Tina4\n").unwrap();

    let out = run(&dir, &["generate", "crud", "Widget"]);
    assert!(
        out.status.success(),
        "generate crud failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let model = dir.join("src/orm/Widget.py");
    assert!(model.is_file(), "framework model src/orm/Widget.py not generated");
    let body = fs::read_to_string(&model).unwrap();
    // Framework-only markers, absent from the old Rust stub (which imported
    // `from tina4_python import ORM, ...` and had no table_name):
    assert!(body.contains("table_name = \"widget\""), "not framework output:\n{body}");
    assert!(body.contains("from tina4_python.orm import"), "not framework import:\n{body}");
    // The framework's crud also emits routes + a real test the stub never did.
    assert!(dir.join("src/routes/widgets.py").is_file(), "framework routes missing");
    assert!(dir.join("tests/test_widgets.py").is_file(), "framework test missing");

    let _ = fs::remove_dir_all(&dir);
}

// ── init (gated: needs the language toolchain + network) ────────────

#[test]
#[ignore = "needs uv + network; run with: cargo test -- --ignored"]
fn init_python_scaffolds_runnable_project() {
    let base = unique_dir("init");
    let out = Command::new(BIN)
        .args(["init", "python", "app"])
        .current_dir(&base)
        .env("TINA4_INIT_NO_SERVE", "1")
        .output()
        .expect("run tina4 init");
    assert!(out.status.success(), "init failed: {}", String::from_utf8_lossy(&out.stderr));
    let proj = base.join("app");
    assert!(proj.join("app.py").is_file());
    assert!(proj.join("pyproject.toml").is_file());
    assert!(proj.join(".env").is_file());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn init_js_scaffolds_a_project_with_a_working_test_setup() {
    // Regression gate for the tina4js scaffold. Its Vite-era test setup
    // (vitest + jsdom + tests/signals.test.ts) went away in the move to esbuild,
    // and this test - #[ignore]d because init runs `npm install` - kept
    // asserting the old layout without ever running, so nobody saw the scaffold
    // ship with no `npm test` at all. Projects then wrote their own DOM stubs,
    // and a stub that renders once makes a frozen binding look live.
    //
    // TINA4_INIT_NO_INSTALL skips `npm install`, so this runs offline on every
    // `cargo test`. That the generated tests PASS on this page and component,
    // and FAIL when a binding is frozen, is proven in tina4-js
    // (tests/cli-test-scaffold.test.ts), which writes the same files.
    let base = unique_dir("init-js");
    let proj = base.join("app");
    // An absolute path: a bare name lands in the user's projects folder, not here.
    let out = Command::new(BIN)
        .arg("init")
        .arg("js")
        .arg(&proj)
        .current_dir(&base)
        .env("TINA4_INIT_NO_SERVE", "1")
        .env("TINA4_INIT_NO_INSTALL", "1")
        .output()
        .expect("run tina4 init js");
    assert!(out.status.success(), "init js failed: {}", String::from_utf8_lossy(&out.stderr));
    assert!(
        !proj.join("node_modules").exists(),
        "TINA4_INIT_NO_INSTALL must skip npm install"
    );

    // esbuild has no import.meta.glob, so folders wire through a barrel and the
    // catch-all is registered in main.ts after it.
    let main_ts = fs::read_to_string(proj.join("src/main.ts")).expect("src/main.ts");
    assert!(!main_ts.contains("import.meta.glob("), "esbuild has no import.meta.glob:\n{main_ts}");
    let barrel = main_ts.find("import './routes/index'").expect("main.ts imports the routes barrel");
    let catch_all = main_ts.find("route('*'").expect("main.ts registers the catch-all");
    assert!(catch_all > barrel, "the catch-all must come after the routes, or it shadows them");
    assert!(proj.join("src/routes/index.ts").is_file(), "the routes barrel is missing");
    let home = fs::read_to_string(proj.join("src/pages/home.ts")).expect("src/pages/home.ts");
    assert!(home.contains("<app-header"), "the scaffolded page must USE the scaffolded component");

    // `npm test` is wired to a real DOM and the real renderer.
    let package_json = fs::read_to_string(proj.join("package.json")).expect("package.json");
    let pkg: serde_json::Value = serde_json::from_str(&package_json).expect("package.json parses");
    assert_eq!(
        pkg["scripts"]["test"],
        "node --import ./tests/support/setup.mjs --test \"tests/**/*.test.ts\"",
        "npm test must load the real-DOM setup:\n{package_json}"
    );
    assert!(pkg["devDependencies"]["happy-dom"].is_string(), "tests need happy-dom:\n{package_json}");
    for gone in ["vite", "vitest", "jsdom"] {
        assert!(pkg["devDependencies"][gone].is_null(), "{gone} is from the Vite era:\n{package_json}");
    }
    for f in ["tests/support/setup.mjs", "tests/support/ts-loader.mjs", "tests/home.test.ts", "tests/app-header.test.ts"] {
        assert!(proj.join(f).is_file(), "{f} is missing, so `npm test` has nothing to run");
    }
    let setup = fs::read_to_string(proj.join("tests/support/setup.mjs")).unwrap();
    assert!(setup.contains("'console'"), "Node must keep its console, or console.log goes silent");
    let loader = fs::read_to_string(proj.join("tests/support/ts-loader.mjs")).unwrap();
    assert!(loader.contains(r"/\.(ts|tsx|mts)$/"), "the loader's .ts regex lost its backslash:\n{loader}");
    let home_test = fs::read_to_string(proj.join("tests/home.test.ts")).unwrap();
    // The page starts an endless star-wiggle timer; without fake timers the run never ends.
    assert!(home_test.contains("t.mock.timers.enable"), "the home test must fake the page's timers");
    assert!(home_test.contains("plus.click()"), "the home test must change something, not just mount");

    let _ = fs::remove_dir_all(&base);
}

// ── bug 3: tina4js generate must delegate to `tina4js`, never `vite` ──

#[test]
fn generate_in_a_tina4js_project_targets_tina4js_not_vite() {
    // A `tina4 init js` project is detected as language "tina4js", whose
    // `cli_name()` is "vite" — the SERVE tool. `generate page|component` was
    // routed through the delegate catch-all, which used that name, so the CLI
    // ran `vite generate page Home` and died with:
    //   "Failed to run vite generate page Home: No such file or directory".
    // `npx tina4js generate page Home` is the tool that actually generates.
    // This test needs no node toolchain: with no node_modules the delegate
    // resolves to the bare `tina4js` bin, which is simply not found — but the
    // TARGET is what matters. The regression is proven by the dispatch target
    // switching from "vite" to "tina4js"; vite must never appear again.
    let dir = unique_dir("tina4js-generate");
    fs::write(
        dir.join("package.json"),
        r#"{"name":"app","dependencies":{"tina4js":"^1.5.2"}}"#,
    )
    .unwrap();

    let out = run(&dir, &["generate", "page", "Home"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !stderr.contains("vite"),
        "generate in a tina4js project must not delegate to vite, got: {stderr}"
    );
    assert!(
        stderr.contains("tina4js"),
        "generate in a tina4js project must delegate to tina4js, got: {stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
}

// ── bug 2: `routes` must load project route files (PYTHONPATH) ───────

#[test]
#[ignore = "needs a locally-installed tina4python + uv; run with: cargo test -- --ignored"]
fn routes_lists_generated_routes_without_import_error() {
    // In a python project, `tina4 routes` loads every file in src/routes/. The
    // generated route files do `from src.orm.Foo import Foo`. Python only puts
    // the script directory on sys.path, so under the delegate the project root
    // was invisible and every route file failed to load:
    //   ERROR Failed to load .../src/routes/products.py: No module named 'src'
    // leaving only the framework's built-in routes listed. The CLI now exports
    // the project root on PYTHONPATH so `src` imports resolve.
    if !tina4python_available() {
        eprintln!("SKIP routes_lists_generated_routes_without_import_error: tina4python not on PATH");
        return;
    }
    let dir = unique_dir("routes");
    fs::write(dir.join("app.py"), "from tina4_python import Tina4\n").unwrap();
    fs::create_dir_all(dir.join("src/orm")).unwrap();
    fs::create_dir_all(dir.join("src/routes")).unwrap();
    // A route file that imports from the project's own `src` package — the
    // exact shape the crud generator emits.
    fs::write(
        dir.join("src/orm/Product.py"),
        "from tina4_python.orm import ORM, IntegerField, StringField\n\nclass Product(ORM):\n    id = IntegerField(primary_key=True, auto_increment=True)\n    name = StringField()\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/routes/products.py"),
        "from tina4_python.core.router import get\nfrom src.orm.Product import Product\n\n@get(\"/api/products\")\nasync def list_products(request, response):\n    return response(Product.all())\n",
    )
    .unwrap();

    let out = run(&dir, &["routes"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !stderr.contains("No module named 'src'") && !stdout.contains("No module named 'src'"),
        "route files must import the project's src package:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("/api/products"),
        "the generated route must be listed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
}
