// Copyright (c) 2026 Code Infinity
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use colored::Colorize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::console::{self, icon_fail, icon_info, icon_ok, icon_play, icon_warn};

/// A random 64-hex-character (256-bit) secret for a freshly scaffolded project,
/// so no two scaffolds share a JWT signing key and `tina4 env --migrate` can
/// never promote a publicly known placeholder into a live secret.
///
/// Zero crypto dependency: entropy comes from the OS RNG via `RandomState`,
/// whose SipHash keys are seeded from the operating system's randomness source
/// (getrandom / BCryptGenRandom) — each `RandomState::new()` is a fresh OS draw.
/// Mixed with time and pid so repeated calls in one process still differ.
fn generate_secret() -> String {
    use std::hash::{BuildHasher, Hasher, RandomState};
    let mut secret = String::with_capacity(64);
    for round in 0..4u64 {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(round);
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        hasher.write_u32(std::process::id());
        secret.push_str(&format!("{:016x}", hasher.finish()));
    }
    secret
}

/// Run the full init flow: check runtime, check package manager, scaffold, install deps.
pub fn run(lang: Option<&str>, path: Option<&str>) {
    let lang_str: String;

    let lang = match lang {
        Some(l) => {
            // Validate it's actually a language, not a path passed as first arg
            let norm = l.to_lowercase();
            if matches!(norm.as_str(), "python" | "py" | "php" | "ruby" | "rb" | "nodejs" | "node" | "typescript" | "ts" | "js" | "tina4js" | "tina4-js" | "frontend") {
                l
            } else {
                // The first arg is a project name, not a language: pick the
                // language ourselves (first installed runtime, else prompt) and
                // re-run with the original arg as the path. chosen_language()
                // prints what it picked.
                lang_str = chosen_language();
                return run(Some(&lang_str), Some(l));
            }
        }
        None => {
            lang_str = chosen_language();
            &lang_str
        }
    };

    let path = match path {
        Some(p) => p,
        None => {
            println!();
            eprintln!(
                "{} Missing project path.\n\nUsage: tina4 init <language> <path>\nExample: tina4 init {} ./my-app",
                icon_fail().red(),
                lang
            );
            std::process::exit(1);
        }
    };

    let lang_norm = lang.to_lowercase();

    // A BARE project name is scaffolded inside the configured projects folder,
    // the same place `tina4 serve <name>` and `tina4 setup` resolve it — so
    // `tina4 init php my-app` lands in ~/<projects>/my-app, not the current
    // directory. An explicit path (contains a separator, is absolute, or
    // starts with `.`) is honoured verbatim, so `tina4 init php ./app` and
    // absolute paths behave exactly as before.
    let resolved_str = resolve_init_target_announced(path);
    let path: &str = &resolved_str;

    match lang_norm.as_str() {
        "python" | "py" => init_project("python", path),
        "php" => init_project("php", path),
        "ruby" | "rb" => init_project("ruby", path),
        // NB: `js` now routes to the browser-side tina4-js SPA (not nodejs).
        //     Backend Node.js lives under `nodejs`, `node`, `typescript`, `ts`.
        //     This matches developer intuition: `js` = frontend JavaScript.
        "nodejs" | "node" | "typescript" | "ts" => init_project("nodejs", path),
        "js" | "tina4js" | "tina4-js" | "frontend" => init_project("tina4js", path),
        _ => {
            eprintln!(
                "{} Unknown language: {}. Use: python, php, ruby, nodejs, js (tina4-js frontend)",
                icon_fail().red(),
                lang
            );
            println!();
            print_usage();
            std::process::exit(1);
        }
    }
}

/// Detect installed runtimes and prompt the user to pick one.
/// The language to scaffold when the user named none. Prefer the first runtime
/// already installed, in Tina4's order (Python → PHP → Node.js → Ruby), so
/// `tina4 init zoo` makes a project without a prompt — and on a box with only
/// Ruby, a Ruby project. Only when NONE of the four is on PATH do we fall back
/// to the interactive picker. Kept out of `run` so its branching does not add to
/// that function's complexity.
fn chosen_language() -> String {
    match first_installed_language() {
        Some(l) => {
            println!(
                "{} No language given — using {} (first installed runtime).",
                icon_info().cyan(),
                l.cyan()
            );
            l.to_string()
        }
        None => {
            eprintln!(
                "{} No language given and no runtime found on PATH. Please choose one:\n",
                icon_warn().yellow()
            );
            prompt_language()
        }
    }
}

/// First installed runtime in Tina4's preference order, or None when none is on
/// PATH. The order is fixed policy: Python → PHP → Node.js → Ruby.
fn first_installed_language() -> Option<&'static str> {
    pick_first_installed(crate::setup::runtime_present)
}

/// Pure core of [`first_installed_language`]: the first language in the fixed
/// preference order for which `present` is true. Injecting `present` keeps the
/// order policy unit-tested without touching the real PATH.
fn pick_first_installed<F: Fn(&str) -> bool>(present: F) -> Option<&'static str> {
    ["python", "php", "nodejs", "ruby"]
        .into_iter()
        .find(|l| present(l))
}

fn prompt_language() -> String {
    use std::io::Write;

    let runtimes = [
        ("python", console::python_cmd()),
        ("php", "php"),
        ("ruby", "ruby"),
        ("nodejs", "node"),
        ("tina4js", "npm"),
    ];

    let available: Vec<(&str, &str)> = runtimes
        .iter()
        .filter(|(_, cmd)| which::which(cmd).is_ok())
        .copied()
        .collect();

    if available.is_empty() {
        eprintln!(
            "{} No supported language runtimes found. Install one of: Python, PHP, Ruby, Node.js",
            icon_fail().red()
        );
        std::process::exit(1);
    }

    if available.len() == 1 {
        let lang = available[0].0;
        println!(
            "{} Only {} detected — using it",
            icon_ok().green(),
            lang.cyan()
        );
        return lang.to_string();
    }

    println!("  Available languages:\n");
    for (i, (lang, _)) in available.iter().enumerate() {
        println!("    {}. {}", i + 1, lang.cyan());
    }
    println!();

    loop {
        print!("  Select language [1-{}]: ", available.len());
        std::io::stdout().flush().ok();

        let mut input = String::new();
        match std::io::stdin().read_line(&mut input) {
            Ok(0) | Err(_) => {
                // EOF or error — non-interactive, exit
                eprintln!("\n{} No language selected (non-interactive mode). Use: tina4 init <language> <path>", icon_fail().red());
                std::process::exit(1);
            }
            _ => {}
        }

        let trimmed = input.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Ok(num) = trimmed.parse::<usize>() {
            if num >= 1 && num <= available.len() {
                return available[num - 1].0.to_string();
            }
        }

        // Also accept language name directly
        let lower = trimmed.to_lowercase();
        if let Some((lang, _)) = available.iter().find(|(l, _)| *l == lower) {
            return lang.to_string();
        }

        println!("  Invalid choice. Try again.");
    }
}

fn print_usage() {
    println!("Usage: tina4 init <language> <path>");
    println!();
    println!("Languages: python, php, ruby, nodejs, js (tina4-js frontend)");
    println!("Example:   tina4 init python ./my-app");
    println!("           tina4 init js ./my-frontend   (tina4-js SPA)");
}

/// Decide where `tina4 init <lang> <name>` scaffolds. A BARE name (no `/` or
/// `\`, not absolute, not starting with `.`) is joined onto the configured
/// projects folder when one is set, matching `tina4 serve <name>` and
/// `tina4 setup`. Anything that looks like a path — a separator, an absolute
/// path, or a leading `.`/`..`/`./` — is returned unchanged, as is a bare name
/// when no projects folder is configured. Pure (projects dir is injected) so the
/// branch table is unit-tested without touching config or the filesystem.
/// Resolve the init target and, when a bare name was redirected into the
/// projects folder, tell the user where it landed. Kept out of `run` so the
/// announce branch does not add to that function's complexity; the pure
/// [`resolve_init_target`] stays side-effect-free for the unit tests.
fn resolve_init_target_announced(name: &str) -> String {
    let resolved = resolve_init_target(name, crate::setup::configured_projects_dir());
    if resolved.as_os_str() != Path::new(name).as_os_str() {
        println!(
            "{} Creating in your projects folder: {}",
            icon_info().cyan(),
            resolved.display()
        );
    }
    resolved.to_string_lossy().into_owned()
}

fn resolve_init_target(name: &str, projects_dir: Option<PathBuf>) -> PathBuf {
    let looks_like_path = name.contains('/')
        || name.contains('\\')
        || name.starts_with('.')
        || Path::new(name).is_absolute();
    match projects_dir {
        Some(dir) if !looks_like_path => dir.join(name),
        _ => PathBuf::from(name),
    }
}

fn init_project(language: &str, path: &str) {
    let abs_path = to_absolute(path);
    let abs = abs_path.as_str();

    println!(
        "\n{} Initialising {} project at {}",
        icon_play().green(),
        language.cyan(),
        abs.cyan()
    );

    // Step 1 -- Check / install language runtime
    check_runtime(language);

    // Step 2 -- Check / install package manager
    check_package_manager(language);

    // Step 3 -- Create project directory
    create_project_dir(abs);

    // Step 4 -- Create the full scaffold directly (no delegation)
    scaffold_project(language, abs);

    // Step 5 -- Run package manager install (non-fatal)
    install_deps(language, abs);

    // Step 6 -- Offer to serve immediately
    println!();
    println!("{} Project created at {}", icon_ok().green(), abs);
    println!();

    // `tina4 setup` drives scaffolding itself and finishes with its own
    // CLAUDE.md / open-IDE / next-steps, so it suppresses this blocking serve
    // prompt — otherwise everything after init would wait for the server to stop.
    if std::env::var("TINA4_INIT_NO_SERVE").is_ok() {
        return;
    }

    // Ask user if they want to start serving
    use std::io::Write;
    print!("  Start the server now? [Y/n]: ");
    std::io::stdout().flush().ok();

    let mut input = String::new();
    let should_serve = match std::io::stdin().read_line(&mut input) {
        Ok(0) | Err(_) => false, // EOF / non-interactive
        _ => {
            let trimmed = input.trim().to_lowercase();
            trimmed.is_empty() || trimmed == "y" || trimmed == "yes"
        }
    };

    if should_serve {
        println!();
        // Change into project dir and run serve
        std::env::set_current_dir(abs).unwrap_or_else(|e| {
            eprintln!("{} Failed to cd into {}: {}", icon_fail().red(), abs, e);
        });
        crate::handle_serve(None, "0.0.0.0", false, false, false);
    } else {
        println!("  To start later:");
        println!("    cd {}", abs);
        println!("    tina4 serve");
        println!();
    }
}

// -- Helpers -----------------------------------------------------------------

fn to_absolute(path: &str) -> String {
    let p = Path::new(path);
    if p.is_absolute() {
        path.to_string()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(p).to_string_lossy().to_string())
            .unwrap_or_else(|_| path.to_string())
    }
}

fn cmd_exists(cmd: &str) -> bool {
    which::which(cmd).is_ok()
}

fn run_cmd(cmd: &str, args: &[&str]) -> bool {
    let resolved = console::resolve_cmd(cmd);
    println!(
        "  {} Running: {} {}",
        icon_play().green(),
        cmd,
        args.join(" ")
    );
    match Command::new(&resolved).args(args).status() {
        Ok(s) if s.success() => true,
        Ok(s) => {
            eprintln!(
                "  {} Command failed (exit {:?})",
                icon_fail().red(),
                s.code()
            );
            false
        }
        Err(e) => {
            eprintln!("  {} Failed to run {}: {}", icon_fail().red(), cmd, e);
            false
        }
    }
}

fn run_cmd_in(dir: &str, cmd: &str, args: &[&str]) -> bool {
    let resolved = console::resolve_cmd(cmd);
    println!(
        "  {} Running: {} {} (in {})",
        icon_play().green(),
        cmd,
        args.join(" "),
        dir
    );
    match Command::new(&resolved).args(args).current_dir(dir).status() {
        Ok(s) if s.success() => true,
        Ok(s) => {
            eprintln!(
                "  {} Command failed (exit {:?}). You can run it manually:\n      cd {} && {} {}",
                icon_fail().red(),
                s.code(),
                dir,
                cmd,
                args.join(" ")
            );
            false
        }
        Err(e) => {
            eprintln!(
                "  {} Failed to run {}: {}. You can run it manually:\n      cd {} && {} {}",
                icon_fail().red(),
                cmd,
                e,
                dir,
                cmd,
                args.join(" ")
            );
            false
        }
    }
}

// -- Step 1: Runtime ---------------------------------------------------------

fn check_runtime(language: &str) {
    println!("\n{} Checking {} runtime...", icon_play().green(), language.cyan());

    if console::is_ish() {
        ish_runtime(language);
        return;
    }

    match language {
        "python" => ensure_runtime(
            "python", console::python_cmd(), "python",
            "Please install Python 3: https://www.python.org/downloads/",
            "brew install failed. Please install Python 3 manually:\n      https://www.python.org/downloads/",
            "Please install Python 3: https://www.python.org/downloads/",
        ),
        "php" => ensure_runtime(
            "php", "php", "php",
            "Please install PHP: https://www.php.net/downloads",
            "brew install failed. Please install PHP manually:\n      https://www.php.net/downloads",
            "Please install PHP: https://www.php.net/downloads",
        ),
        "ruby" => ensure_runtime(
            "ruby", "ruby", "ruby",
            // Windows has its own installer; brew/manual paths use ruby-lang.org.
            "Please install Ruby: https://rubyinstaller.org/",
            "brew install failed. Please install Ruby manually:\n      https://www.ruby-lang.org/en/downloads/",
            "Please install Ruby: https://www.ruby-lang.org/en/downloads/",
        ),
        "nodejs" | "tina4js" => ensure_runtime(
            "node", "node", "node",
            "Please install Node.js: https://nodejs.org/",
            "brew install failed. Please install Node.js manually:\n      https://nodejs.org/",
            "Please install Node.js: https://nodejs.org/",
        ),
        _ => {}
    }
}

/// iSH (iOS): Alpine's runtime via apk, or exit saying why the language cannot
/// run in the emulator, or how to move apk to an Alpine new enough for it.
fn ish_runtime(language: &str) {
    if crate::install::refused_on_ish(language) || !crate::install::ish_install_runtime(language) {
        std::process::exit(1);
    }
}

/// Ensure a language runtime is on PATH, installing via Homebrew where possible
/// or printing the per-OS manual-install guidance and exiting. `cmd` is probed
/// and shown in the found message; `label` names the runtime in the not-found
/// line; `brew_pkg` is the formula. The three messages are kept separate because
/// a runtime's Windows installer URL can differ from its brew/manual URL (Ruby).
fn ensure_runtime(
    label: &str,
    cmd: &str,
    brew_pkg: &str,
    windows_msg: &str,
    brew_fail_msg: &str,
    else_msg: &str,
) {
    if cmd_exists(cmd) {
        println!("  {} {} found", icon_ok().green(), cmd);
        return;
    }
    println!("  {} {} not found — attempting install", icon_warn().yellow(), label);
    if console::is_windows() {
        eprintln!("  {} {}", icon_fail().red(), windows_msg);
        std::process::exit(1);
    }
    // Termux (Android): its own `pkg` is the package manager, the way Homebrew
    // is on macOS. The runtime's package manager comes in the same install.
    if console::is_android() {
        if !crate::install::termux_install(crate::install::termux_packages(label)) {
            std::process::exit(1);
        }
        return;
    }
    if cmd_exists("brew") {
        if !run_cmd("brew", &["install", brew_pkg]) {
            eprintln!("  {} {}", icon_fail().red(), brew_fail_msg);
            std::process::exit(1);
        }
        return;
    }
    eprintln!("  {} {}", icon_fail().red(), else_msg);
    std::process::exit(1);
}

// -- Step 2: Package manager -------------------------------------------------

/// Install uv: astral.sh's installer everywhere except Termux, which packages it.
fn install_uv() -> bool {
    if console::is_android() {
        crate::install::termux_install(&["uv"])
    } else if console::is_windows() {
        run_cmd(
            "powershell",
            &["-ExecutionPolicy", "ByPass", "-c", "irm https://astral.sh/uv/install.ps1 | iex"],
        )
    } else {
        run_cmd(
            "sh",
            &["-c", "curl -LsSf https://astral.sh/uv/install.sh | sh"],
        )
    }
}

/// Install Composer, or exit with where to get it when there is no installer to use.
fn install_composer() {
    if console::is_windows() {
        eprintln!(
            "  {} Please install Composer: https://getcomposer.org/Composer-Setup.exe",
            icon_fail().red()
        );
        std::process::exit(1);
    } else if console::is_android() {
        if !crate::install::termux_install(&["composer"]) {
            std::process::exit(1);
        }
    } else if cmd_exists("brew") {
        if !run_cmd("brew", &["install", "composer"]) {
            eprintln!(
                "  {} Failed to install composer. Install it manually:\n      https://getcomposer.org/download/",
                icon_fail().red()
            );
            std::process::exit(1);
        }
    } else {
        eprintln!(
            "  {} Please install Composer: https://getcomposer.org/download/",
            icon_fail().red()
        );
        std::process::exit(1);
    }
}

/// uv for Python projects, installed when missing. Not on iSH, where uv
/// crashes (SIGILL) resolving packages: install_deps uses venv + pip there.
fn ensure_uv() {
    if console::is_ish() {
        println!("  {} iSH: dependencies install with venv + pip (uv cannot run here)", icon_info().blue());
    } else if cmd_exists("uv") {
        println!("  {} uv found", icon_ok().green());
    } else {
        println!("  {} uv not found — installing", icon_warn().yellow());
        if !install_uv() {
            eprintln!(
                "  {} Failed to install uv. Install it manually:\n      curl -LsSf https://astral.sh/uv/install.sh | sh",
                icon_fail().red()
            );
            std::process::exit(1);
        }
    }
}

fn check_package_manager(language: &str) {
    println!("\n{} Checking package manager...", icon_play().green());

    match language {
        "python" => ensure_uv(),
        "php" => {
            if cmd_exists("composer") {
                println!("  {} composer found", icon_ok().green());
            } else {
                println!("  {} composer not found — attempting install", icon_warn().yellow());
                install_composer();
            }
        }
        "ruby" => {
            if cmd_exists("bundle") {
                println!("  {} bundler found", icon_ok().green());
            } else {
                println!("  {} bundler not found — installing via gem", icon_warn().yellow());
                if !run_cmd("gem", &["install", "bundler"]) {
                    eprintln!(
                        "  {} Failed to install bundler. Install it manually:\n      gem install bundler",
                        icon_fail().red()
                    );
                    std::process::exit(1);
                }
            }
            if console::is_android() {
                crate::install::termux_ruby_build_config();
            }
        }
        "nodejs" | "tina4js" => {
            if cmd_exists("npm") {
                println!("  {} npm found", icon_ok().green());
            } else {
                eprintln!(
                    "  {} npm not found — it should come with Node.js. Reinstall Node.",
                    icon_fail().red()
                );
                std::process::exit(1);
            }
        }
        _ => {}
    }
}

// -- Step 3: Create project directory ----------------------------------------

fn create_project_dir(path: &str) {
    let p = Path::new(path);
    if p.exists() {
        println!(
            "  {} Directory already exists: {} — using it",
            icon_warn().yellow(),
            path
        );
    } else {
        fs::create_dir_all(p).unwrap_or_else(|e| {
            eprintln!(
                "{} Failed to create directory {}: {}",
                icon_fail().red(),
                path,
                e
            );
            std::process::exit(1);
        });
        println!("  {} Created directory {}", icon_ok().green(), path);
    }
}

// -- Step 4: Scaffold project (direct file creation) -------------------------

fn scaffold_project(language: &str, path: &str) {
    println!(
        "\n{} Scaffolding {} project...",
        icon_play().green(),
        language.cyan()
    );

    // Directories to create
    let common_dirs: Vec<&str> = if language == "tina4js" {
        vec![
            "src/components",
            "src/routes",
            "src/pages",
            "src/public/css",
            "tests",
        ]
    } else {
        vec![
            "src/routes",
            "src/orm",
            "src/templates",
            "src/public/css",
            "src/public/js",
            "src/public/images",
            "src/scss",
            "migrations",
            "data",
            "logs",
        ]
    };

    for dir in &common_dirs {
        let full = Path::new(path).join(dir);
        fs::create_dir_all(&full).unwrap_or_else(|e| {
            eprintln!("  {} Failed to create {}: {}", icon_fail().red(), dir, e);
        });
    }
    println!("  {} Created directory structure", icon_ok().green());

    // .env (backend projects only)
    if language != "tina4js" {
        // Bind a zero-config SQLite database by default so a scaffolded resource
        // serves immediately — without it the ORM raises "No database bound" on
        // the first request. SQLite ships with the runtime (no driver install);
        // Postgres/MySQL/etc. stay opt-in (see pyproject/composer notes).
        //
        // TINA4_SECRET is a per-scaffold RANDOM value, never a fixed placeholder
        // (F8): it is the JWT signing key all four backends read, so a constant
        // would be a publicly known key, and `tina4 env --migrate` (which renames
        // a legacy SECRET -> TINA4_SECRET keeping the value) would promote it.
        // Writing the canonical TINA4_SECRET directly also means the app never
        // has to auto-generate one at first run.
        write_file(
            path,
            ".env",
            &format!(
                "TINA4_DEBUG=true\nTINA4_LOG_LEVEL=ALL\nTINA4_SECRET={}\nTINA4_DATABASE_URL=sqlite:///app.db\n",
                generate_secret()
            ),
        );
    }

    // Language-specific files
    match language {
        "python" => scaffold_python(path),
        "php" => scaffold_php(path),
        "ruby" => scaffold_ruby(path),
        "nodejs" => scaffold_nodejs(path),
        "tina4js" => scaffold_tina4js(path),
        _ => {}
    }
}

fn scaffold_python(path: &str) {
    let project_name = project_name_from_path(path);

    // app.py is BOTH the `tina4 serve` entry point and the ASGI target.
    //
    // It used to be `run()` at module level, which starts a server the moment
    // anything imports it - so there was nothing an ASGI server could point at,
    // and `uvicorn app:app` was impossible. That was a regression: tina4-python
    // v0.2.71 shipped "Support added to run as normal ASGI application Tested
    // on hypercorn, uvicorn, granian", and it worked precisely because the
    // entry module EXPOSED an app without starting one.
    //
    // `asgi()` discovers src/routes and returns the ASGI 3 callable. Guarding
    // run() behind __main__ keeps `tina4 serve` working, because it launches
    // `python app.py --managed` and that sets __name__ to "__main__".
    //
    // Discovering here and again inside run() is safe: route registration is
    // replace-in-place, so a second pass re-registers rather than duplicating
    // (measured - one route stays one route after two discovers).
    write_file(
        path,
        "app.py",
        "from tina4_python.core import run\nfrom tina4_python.core.server import asgi\n\n# The ASGI application. Point any ASGI server at it:\n#   uvicorn   app:app --workers 4\n#   hypercorn app:app --workers 4\n#   granian   --interface asgi app:app --workers 4\napp = asgi()\n\n# `tina4 serve` runs this file directly and takes this path.\nif __name__ == \"__main__\":\n    run()\n",
    );

    write_file(
        path,
        ".gitignore",
        ".venv/\n__pycache__/\n*.pyc\n*.pyo\ndata/\nlogs/\nsecrets/\n.env\n.env.local\n",
    );

    let pyproject = format!(
        r#"[project]
name = "{name}"
version = "0.1.0"
description = "A Tina4 Python project"
requires-python = ">=3.12"
dependencies = [
    "tina4-python>=3.1.0",
]

# pytest ships as a dev dependency so `tina4 test` runs out of the box — the
# generators (`tina4 generate route` etc.) write pytest tests under tests/, and
# `uv sync` installs this group by default (PEP 735), so a new app can run its
# own tests without a manual `uv add --dev pytest` (tina4#133).
[dependency-groups]
dev = [
    "pytest",
]

# Database drivers are optional — install only what you need:
#   uv add psycopg2-binary   # PostgreSQL
#   uv add mysql-connector-python  # MySQL
#   uv add pymssql            # MSSQL
#   uv add firebird-driver    # Firebird
#   uv add pymongo            # MongoDB

[tool.hatch.build.targets.wheel]
packages = ["src"]
"#,
        name = project_name
    );
    write_file(path, "pyproject.toml", &pyproject);

    // src/routes/ is created empty — users add routes via gallery or manually

    println!("  {} Created Python scaffold", icon_ok().green());
}

fn scaffold_php(path: &str) {
    let project_name = project_name_from_path(path);

    write_file(
        path,
        "index.php",
        r#"<?php
require_once __DIR__ . '/vendor/autoload.php';

$app = new \Tina4\App();

// Local development (fastest — built-in socket server with WebSocket support):
//   tina4 serve
//
// Production behind Apache/nginx (see .htaccess or nginx.conf.example):
//   Apache: mod_rewrite routes all requests through this file
//   nginx:  try_files $uri $uri/ /index.php?$query_string
//
// handle() detects the environment automatically:
//   - CLI (tina4 serve): bootstraps routes, server handles dispatch
//   - Apache/nginx/php-fpm: dispatches the current request and outputs response
$app->handle();
"#,
    );

    // NOTE: no PHP-specific .env is written here. scaffold_project() already
    // wrote the shared .env (SQLite binding + a random TINA4_SECRET) before this
    // runs, and write_file() skips a file that already exists — so an override
    // here would be dead code. It previously "set" SECRET=change-me-in-production
    // and never reached disk (F8); the real secret now lives in the shared .env.

    write_file(
        path,
        ".gitignore",
        "vendor/\ndata/\nlogs/\ncache/\nsecrets/\n.env\n.env.local\n",
    );

    let composer = format!(
        r#"{{
    "name": "tina4/{name}",
    "description": "A Tina4 PHP project",
    "type": "project",
    "require": {{
        "tina4stack/tina4php": "^3.0"
    }},
    "autoload": {{
        "psr-4": {{
            "App\\": "src/"
        }}
    }}
}}
"#,
        name = project_name
    );
    write_file(path, "composer.json", &composer);

    // Apache .htaccess — front controller rewrite
    write_file(
        path,
        ".htaccess",
        r#"DirectoryIndex index.php
RewriteEngine On

# Block sensitive files (.env, .htaccess, secrets/)
<FilesMatch "\.(env|htaccess|htpasswd)$">
    Require all denied
</FilesMatch>

# Uncomment below to force HTTPS (production only)
# RewriteCond %{HTTPS} !=on
# RewriteCond %{REQUEST_URI} !^/.well-known/ [NC]
# RewriteRule ^(.*)$ https://%{HTTP_HOST}%{REQUEST_URI} [L,R=301,NE]

# Serve existing files and directories directly
RewriteCond %{REQUEST_FILENAME} -f [OR]
RewriteCond %{REQUEST_FILENAME} -d
RewriteRule ^ - [L]

# Route everything else through Tina4
RewriteRule ^(.*)$ index.php [QSA,L]

# Pass Authorization header to PHP (required for Bearer tokens)
SetEnvIf Authorization .+ HTTP_AUTHORIZATION=$0
"#,
    );

    // nginx config example
    write_file(
        path,
        "nginx.conf.example",
        r#"# Tina4 PHP — nginx configuration
# Copy to /etc/nginx/sites-available/ and adjust server_name, root, fastcgi_pass.

server {
    listen 80;
    server_name example.com;
    root /var/www/tina4;
    index index.php;

    # Block sensitive files
    location ~ /\.(env|htaccess|htpasswd|git) {
        deny all;
        return 404;
    }
    location ~ ^/(secrets|cache)/ {
        deny all;
        return 404;
    }
    location ~ ^/src/(routes|orm|services|app|templates|scss)/ {
        deny all;
        return 404;
    }

    # Static files from src/public/
    location /src/public/ {
        try_files $uri =404;
    }

    # Front controller
    location / {
        try_files $uri $uri/ /index.php?$query_string;
    }

    # PHP-FPM
    location ~ \.php$ {
        fastcgi_pass unix:/run/php/php-fpm.sock;
        # TCP alternative: fastcgi_pass 127.0.0.1:9000;
        fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;
        include fastcgi_params;
        fastcgi_param HTTP_AUTHORIZATION $http_authorization;
        fastcgi_read_timeout 300;
    }

    gzip on;
    gzip_types text/plain text/css application/json application/javascript text/xml;
}
"#,
    );

    println!("  {} Created PHP scaffold", icon_ok().green());
}

/// The Gemfile lines that give a Ruby project its SQLite driver.
///
/// sqlite3 is an APPLICATION dependency (ADR-0067): tina4ruby requires it
/// lazily and never declares it, exactly like pg or mysql2. The scaffold binds a
/// SQLite database in .env, so the Gemfile carries the driver and
/// `tina4 init ruby && tina4 serve` works out of the box (tina4-book#100).
const RUBY_SQLITE3_GEMFILE_BLOCK: &str = "\n# SQLite driver for the default database (TINA4_DATABASE_URL=sqlite:...).\n# tina4ruby loads it lazily; it is an app dependency, like pg or mysql2.\ngem \"sqlite3\", \">= 2.10.2\"\n";

/// Does this Gemfile already declare the sqlite3 gem (either quote style, any
/// version constraint or options)? A commented-out line does not count.
pub fn gemfile_declares_sqlite3(content: &str) -> bool {
    content.lines().any(|line| {
        let Some(rest) = line.trim_start().strip_prefix("gem") else { return false };
        if !rest.starts_with(|c: char| c.is_whitespace() || c == '(') {
            return false;
        }
        let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '(');
        rest.starts_with("\"sqlite3\"") || rest.starts_with("'sqlite3'")
    })
}

/// The Gemfile with the sqlite3 block appended, or None when it already
/// declares the gem. Existing lines are kept byte for byte.
pub fn gemfile_with_sqlite3(content: &str) -> Option<String> {
    if gemfile_declares_sqlite3(content) {
        return None;
    }
    let mut updated = content.to_string();
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(RUBY_SQLITE3_GEMFILE_BLOCK);
    Some(updated)
}

/// Add gem "sqlite3" to an existing Gemfile when it is missing. A project
/// scaffolded while tina4ruby still declared sqlite3 itself would otherwise
/// lose its default database on the next `bundle update tina4ruby`. Returns
/// true when the file changed; a missing or unwritable Gemfile is left alone.
pub fn ensure_gemfile_sqlite3(path: &Path) -> bool {
    let Ok(content) = fs::read_to_string(path) else { return false };
    match gemfile_with_sqlite3(&content) {
        Some(updated) => fs::write(path, updated).is_ok(),
        None => false,
    }
}

fn scaffold_ruby(path: &str) {
    write_file(
        path,
        "app.rb",
        r#"require "tina4ruby"

Tina4.run!(__dir__)
"#,
    );

    write_file(
        path,
        ".gitignore",
        ".bundle/\nvendor/\ndata/\nlogs/\n.env\n.env.local\nGemfile.lock\n",
    );

    write_file(
        path,
        "Gemfile",
        &format!(
            r#"source "https://rubygems.org"

gem "tina4ruby", "~> 3.0"
{RUBY_SQLITE3_GEMFILE_BLOCK}"#
        ),
    );

    // src/routes/ is created empty — users add routes via gallery or manually

    println!("  {} Created Ruby scaffold", icon_ok().green());
}

fn scaffold_nodejs(path: &str) {
    let project_name = project_name_from_path(path);

    write_file(
        path,
        "app.ts",
        r#"import { startServer } from "tina4-nodejs";

startServer();
"#,
    );

    write_file(
        path,
        ".gitignore",
        "node_modules/\ndist/\ndata/\nlogs/\n.env\n.env.local\n",
    );

    let package_json = format!(
        r#"{{
  "name": "{name}",
  "version": "0.1.0",
  "type": "module",
  "description": "A Tina4 Node.js project",
  "main": "app.ts",
  "scripts": {{
    "start": "npx tsx app.ts",
    "build": "tsc"
  }},
  "dependencies": {{
    "tina4-nodejs": "^3.0.0"
  }},
  "devDependencies": {{
    "typescript": "^5.0.0",
    "tsx": "^4.19.0",
    "@types/node": "^20.0.0"
  }}
}}
"#,
        name = project_name
    );
    write_file(path, "package.json", &package_json);

    write_file(
        path,
        "tsconfig.json",
        r#"{
  "compilerOptions": {
    "target": "ES2022",
    "module": "Node16",
    "moduleResolution": "Node16",
    "lib": ["ES2022"],
    "outDir": "./dist",
    "rootDir": ".",
    "strict": true,
    "esModuleInterop": true,
    "skipLibCheck": true,
    "forceConsistentCasingInFileNames": true,
    "resolveJsonModule": true,
    "declaration": true
  },
  "include": ["**/*.ts"],
  "exclude": ["node_modules", "dist"]
}
"#,
    );

    // src/routes/ is created empty — users add routes via gallery or manually

    println!("  {} Created Node.js scaffold", icon_ok().green());
}

// The test scaffold for a tina4js project: happy-dom on the Node globals, an
// esbuild TypeScript loader, and two tests that CHANGE something and check the
// DOM followed. Without it, projects wrote their own DOM stubs, and a stub that
// renders once makes a frozen binding look live - the suite stays green while
// the page is broken. Kept byte-identical to what `tina4js create` writes
// (tina4-js bin/tina4.js, testScaffoldFiles()).
fn scaffold_tina4js_tests(path: &str) {
    write_file(
        path,
        "tests/support/setup.mjs",
        r##"// Test setup, generated by tina4js. 'npm test' loads it before every test file.
//
// It puts a real DOM (happy-dom) on the Node globals and registers a TypeScript
// loader, so each test runs the REAL tina4js renderer against the REAL app code.
// Don't swap it for a hand-written DOM stub: a stub that renders once can't tell
// a live binding from a frozen one, and the test stays green while the page is
// broken.
import { register } from 'node:module';
import { GlobalWindow } from 'happy-dom';

register('./ts-loader.mjs', import.meta.url);

const window = new GlobalWindow({ url: 'http://localhost/' });

// Node keeps its own console, timers and module plumbing; the DOM comes from
// the window. (Copy the window's console and every console.log goes silent.)
const KEEP_NODE = new Set([
  'global', 'globalThis', 'process', 'require', 'module', 'exports',
  '__dirname', '__filename', 'Buffer', 'console', 'queueMicrotask',
  'setTimeout', 'clearTimeout', 'setInterval', 'clearInterval',
  'setImmediate', 'clearImmediate',
]);

for (const key of Object.getOwnPropertyNames(window)) {
  if (KEEP_NODE.has(key)) continue;
  try {
    const desc = Object.getOwnPropertyDescriptor(window, key);
    if (desc && (desc.get || desc.set)) Object.defineProperty(globalThis, key, desc);
    else globalThis[key] = window[key];
  } catch { /* a few window properties are read-only */ }
}
globalThis.window = window;
globalThis.document = window.document;
"##,
    );
    write_file(
        path,
        "tests/support/ts-loader.mjs",
        r##"// TypeScript loader for 'node --test', generated by tina4js. It uses esbuild,
// which the project already has for 'tina4js build', so tests need nothing new
// to compile. It resolves the bundler-style imports the app uses
// ('../pages/home' -> home.ts, '@/components/x' -> src/components/x.ts) and
// transpiles .ts on load.
import { readFileSync, statSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { transformSync } from 'esbuild';

const EXTS = ['.ts', '.tsx', '.mts', '.js', '.mjs'];
const SRC = new URL('../../src/', import.meta.url);

function isFile(p) {
  try { return statSync(p).isFile(); } catch { return false; }
}

export async function resolve(specifier, context, next) {
  let target = null;
  if (specifier.startsWith('@/')) target = new URL(specifier.slice(2), SRC);
  else if (specifier.startsWith('.') || specifier.startsWith('/')) {
    target = new URL(specifier, context.parentURL ?? pathToFileURL(process.cwd() + '/'));
  }
  if (target) {
    const p = fileURLToPath(target);
    for (const c of [p, ...EXTS.map((e) => p + e), ...EXTS.map((e) => p + '/index' + e)]) {
      if (isFile(c)) return { url: pathToFileURL(c).href, shortCircuit: true };
    }
  }
  return next(specifier, context);
}

export async function load(url, context, next) {
  if (/\.(ts|tsx|mts)$/.test(url)) {
    const path = fileURLToPath(url);
    const { code } = transformSync(readFileSync(path, 'utf8'), {
      loader: url.endsWith('.tsx') ? 'tsx' : 'ts',
      format: 'esm',
      target: 'es2020',
      sourcefile: path,
    });
    return { format: 'module', source: code, shortCircuit: true };
  }
  return next(url, context);
}
"##,
    );
    write_file(
        path,
        "tests/home.test.ts",
        r##"// Generated by tina4js. Reactivity is the thing under test, so this clicks the
// real buttons and reads the real DOM. If the counter were bound as count.value
// instead of count, it would render once and freeze, and this test goes red.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { homePage } from '../src/pages/home';

test('the counter and its doubled value follow the clicks', (t) => {
  // The page may start timers (animations); fake them so the run can finish.
  t.mock.timers.enable({ apis: ['setTimeout', 'setInterval'] });
  document.body.replaceChildren(homePage());

  const [minus, plus] = document.querySelectorAll<HTMLButtonElement>('.counter button');
  const count = () => document.querySelector('.counter span')?.textContent;
  const doubled = () => document.querySelector('p.muted')?.textContent;

  assert.equal(count(), '0');
  plus.click();
  plus.click();
  assert.equal(count(), '2');
  assert.equal(doubled(), 'Doubled: 4');
  minus.click();
  assert.equal(count(), '1');
  assert.equal(doubled(), 'Doubled: 2');
});
"##,
    );
    write_file(
        path,
        "tests/app-header.test.ts",
        r##"// Generated by tina4js. A component test: mount the real element, change what
// it depends on, and check the DOM followed. A test that only checks the first
// render can't catch a binding that never updates.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import '../src/components/app-header';

test('the header title follows its title attribute', () => {
  const el = document.createElement('app-header');
  el.setAttribute('title', 'First');
  document.body.replaceChildren(el);

  const title = () => el.shadowRoot?.querySelector('h1')?.textContent;
  assert.equal(title(), 'First');
  el.setAttribute('title', 'Second');
  assert.equal(title(), 'Second');
});
"##,
    );
}

// A tina4-js app builds on esbuild (the same engine the framework and examples
// use), driven by the `tina4js` CLI - `tina4js dev` / `tina4js build`. The
// scaffold stays zero-config: no vite.config, no bundler config; the
// devDependencies are esbuild, typescript and happy-dom (for `npm test`).
fn scaffold_tina4js(path: &str) {
    let project_name = project_name_from_path(path);

    // package.json
    let package_json = format!(
        r#"{{
  "name": "{name}",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "scripts": {{
    "dev": "tina4js dev",
    "build": "tina4js build",
    "build:php": "tina4js build --target php",
    "build:python": "tina4js build --target python",
    "typecheck": "tsc --noEmit",
    "test": "node --import ./tests/support/setup.mjs --test \"tests/**/*.test.ts\""
  }},
  "dependencies": {{
    "tina4js": "^1.7.5"
  }},
  "devDependencies": {{
    "esbuild": "^0.28.2",
    "happy-dom": "^21.0.4",
    "typescript": "^5.4.0"
  }}
}}
"#,
        name = project_name
    );
    write_file(path, "package.json", &package_json);

    // tsconfig.json
    //
    // baseUrl + paths give you the `@/` alias for absolute imports —
    // `import { homePage } from '@/pages/home'` instead of brittle
    // `../../pages/home` relative chains. The matching esbuild alias is set by
    // `tina4js build`/`dev`; both must agree or the editor and the bundler
    // disagree about where `@/` points.
    write_file(
        path,
        "tsconfig.json",
        r#"{
  "compilerOptions": {
    "target": "ES2020",
    "module": "ESNext",
    "moduleResolution": "bundler",
    "strict": true,
    "esModuleInterop": true,
    "skipLibCheck": true,
    "forceConsistentCasingInFileNames": true,
    "lib": ["ES2020", "DOM", "DOM.Iterable"],
    "baseUrl": ".",
    "paths": {
      "@/*": ["src/*"]
    }
  },
  "include": ["src/**/*.ts"]
}

"#,
    );

    // index.html
    let index_html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>{name}</title>
  <link rel="stylesheet" href="/src/public/css/default.css">
</head>
<body>
  <div id="root"></div>
  <script type="module" src="/dist/main.js"></script>
  <script>new EventSource('/esbuild').addEventListener('change', () => location.reload())</script>
</body>
</html>
"#,
        name = project_name
    );
    write_file(path, "index.html", &index_html);

    // src/main.ts
    write_file(
        path,
        "src/main.ts",
        r#"// Debug overlay first - so it tracks every signal, including the module-level
// store signals created during the imports below (Ctrl+Shift+D to toggle).
import 'tina4js/debug';
import { html, route, router, api } from 'tina4js';

// FOLDERS WIRE THROUGH A BARREL. The build runs on esbuild (no Vite), which has
// no import.meta.glob, so wire each route/feature with one import. route()
// appends to the router table and customElements.define() runs at module scope,
// so importing a file IS registering what it declares - add a route or component
// by adding its import to the barrel (src/routes/index.ts) or here.
import './routes/index';
import '@/components/app-header';

// Configure API (uncomment to connect to tina4-php/python backend)
// api.configure({ baseUrl: '/api', auth: true });

// The catch-all belongs HERE, after the route barrel. The router takes the first
// matching pattern, so listing it last keeps a 404 from shadowing real routes.
route('*', () => html`
  <div class="page">
    <h1>404</h1>
    <p>Page not found.</p>
    <a href="/">Go home</a>
  </div>
`);

// Start router
router.start({ target: '#root', mode: 'hash' });
"#,
    );

    // src/routes/index.ts — the barrel: one import per route file. esbuild has no
    // import.meta.glob, so new routes are added here (importing a file runs its
    // route() call). Keep the catch-all in main.ts, after this barrel.
    write_file(
        path,
        "src/routes/index.ts",
        r#"// Add a route by adding its file and importing it here.
import './home';
import './about';
"#,
    );

    // src/routes/home.ts — one file per route; the barrel (routes/index.ts) imports it.
    write_file(
        path,
        "src/routes/home.ts",
        r#"import { route } from 'tina4js';
import { homePage } from '@/pages/home';

// Adding a route means adding a FILE here and one import in routes/index.ts.
// Importing a file runs its route() call.
route('/', homePage);
"#,
    );

    // src/routes/about.ts
    write_file(
        path,
        "src/routes/about.ts",
        r#"import { route, html } from 'tina4js';

route('/about', () => html`
  <div class="page">
    <h1>About</h1>
    <p>Built with <a href="https://github.com/tina4stack/tina4-js">tina4-js</a> — a reactive framework with an under-4KB core.</p>
    <a href="/">Back home</a>
  </div>
`);
"#,
    );

    // src/pages/home.ts
    write_file(
        path,
        "src/pages/home.ts",
        r#"import { signal, computed, html } from 'tina4js';

export function homePage() {
  const count = signal(0);
  const doubled = computed(() => count.value * 2);

  // Star wiggle animation (matches backend frameworks)
  setTimeout(() => {
    const star = document.querySelector('.star');
    if (star) {
      const wiggle = () => {
        star.classList.add('wiggle');
        setTimeout(() => star.classList.remove('wiggle'), 600);
        setTimeout(wiggle, 3000 + Math.random() * 15000);
      };
      wiggle();
    }
  }, 3000);

  return html`
    <!-- A COMPONENT IN USE. <app-header> is declared in
         src/components/app-header.ts and registers itself the moment main.ts
         globs that folder - there is no import to add here and no manifest to
         update. This tag is the worked example; the folder used to ship with
         nothing referencing it, so there was nothing to copy. -->
    <app-header title="Welcome"></app-header>

    <div class="welcome">
      <div class="star">&#9733;</div>
      <h1>Tina4<span class="js">js</span></h1>
      <p class="tagline">The Intelligent Native Application 4ramework</p>
      <p class="version">v${(window as any).TINA4JS_VERSION || '1.0'} &mdash; Reactive Frontend, Under-4KB Core</p>

      <div class="features">
        <div class="feature">
          <strong>Signals</strong>
          <span>Reactive state</span>
        </div>
        <div class="feature">
          <strong>Components</strong>
          <span>Web Components</span>
        </div>
        <div class="feature">
          <strong>Router</strong>
          <span>SPA navigation</span>
        </div>
        <div class="feature">
          <strong>API</strong>
          <span>HTTP client</span>
        </div>
      </div>

      <div class="counter">
        <button @click=${() => count.value--}>-</button>
        <span>${count}</span>
        <button @click=${() => count.value++}>+</button>
      </div>
      <p class="muted">Doubled: ${doubled}</p>

      <div class="links">
        <a href="https://tina4.com/js" target="_blank">Documentation</a>
        <a href="https://github.com/tina4stack/tina4-js" target="_blank">GitHub</a>
        <a href="/about">About</a>
      </div>

      <p class="hint">Edit <code>src/pages/home.ts</code> to get started. Press <kbd>Ctrl+Shift+D</kbd> for debug overlay.</p>
    </div>
  `;
}
"#,
    );

    // src/components/app-header.ts
    write_file(
        path,
        "src/components/app-header.ts",
        r#"import { Tina4Element, html } from 'tina4js';

class AppHeader extends Tina4Element {
  static props = { title: String };
  static styles = `
    :host { display: block; padding: 1rem 0; border-bottom: 1px solid #e5e7eb; margin-bottom: 2rem; }
    h1 { margin: 0; font-size: 1.5rem; }
    nav { display: flex; gap: 1rem; margin-top: 0.5rem; }
    a { color: #2563eb; text-decoration: none; }
    a:hover { text-decoration: underline; }
  `;

  render() {
    return html`
      <h1>${this.prop('title')}</h1>
      <nav>
        <a href="/">Home</a>
        <a href="/about">About</a>
      </nav>
    `;
  }
}

customElements.define('app-header', AppHeader);
"#,
    );

    // tests/ - a real DOM (happy-dom) and the real renderer, so `npm test`
    // works on a new project. The same files as `tina4js create` writes.
    scaffold_tina4js_tests(path);

    // src/public/css/default.css
    write_file(
        path,
        "src/public/css/default.css",
        r#"/* Tina4js — default dark theme (matches backend frameworks) */
*, *::before, *::after { box-sizing: border-box; margin: 0; padding: 0; }

body {
  font-family: system-ui, -apple-system, sans-serif;
  line-height: 1.6;
  color: #cdd6f4;
  background: #1e1e2e;
  min-height: 100vh;
  display: flex;
  justify-content: center;
  align-items: center;
}

a { color: #89b4fa; text-decoration: none; }
a:hover { text-decoration: underline; }
code { background: #313244; padding: 0.2em 0.5em; border-radius: 4px; font-size: 0.85em; color: #a6e3a1; }
kbd { background: #313244; padding: 0.15em 0.4em; border-radius: 3px; font-size: 0.8em; border: 1px solid #45475a; }

.welcome {
  text-align: center;
  padding: 3rem 2rem;
}

.welcome h1 {
  font-size: 3.5rem;
  font-weight: 800;
  color: #cdd6f4;
  margin-bottom: 0.25rem;
}

.welcome .js {
  color: #f9e2af;
  font-weight: 400;
  font-size: 2rem;
}

.welcome .tagline {
  color: #6c7086;
  font-style: italic;
  margin-bottom: 0.5rem;
}

.welcome .version {
  color: #a6adc8;
  font-size: 0.85rem;
  margin-bottom: 2rem;
}

.star {
  font-size: 4rem;
  color: #f9e2af;
  margin-bottom: 1rem;
  display: inline-block;
  transition: transform 0.3s;
}

.star.wiggle {
  animation: wiggle 0.6s ease-in-out;
}

@keyframes wiggle {
  0%, 100% { transform: rotate(0deg); }
  25% { transform: rotate(-15deg); }
  50% { transform: rotate(15deg); }
  75% { transform: rotate(-10deg); }
}

.features {
  display: flex;
  gap: 1.5rem;
  justify-content: center;
  flex-wrap: wrap;
  margin-bottom: 2rem;
}

.feature {
  background: #313244;
  border-radius: 8px;
  padding: 1rem 1.25rem;
  min-width: 120px;
}

.feature strong {
  display: block;
  color: #cba6f7;
  font-size: 0.9rem;
}

.feature span {
  color: #6c7086;
  font-size: 0.8rem;
}

.counter {
  display: flex;
  align-items: center;
  gap: 1rem;
  justify-content: center;
  margin: 1.5rem 0;
}

.counter button {
  width: 44px;
  height: 44px;
  border: 1px solid #45475a;
  border-radius: 8px;
  background: #313244;
  color: #cdd6f4;
  font-size: 1.25rem;
  cursor: pointer;
  transition: background 0.15s;
}

.counter button:hover { background: #45475a; }

.counter span {
  font-size: 2.5rem;
  font-weight: bold;
  min-width: 3rem;
  color: #a6e3a1;
}

.muted { color: #6c7086; font-size: 0.875rem; margin-bottom: 2rem; }

.links {
  display: flex;
  gap: 1.5rem;
  justify-content: center;
  margin-bottom: 2rem;
}

.links a {
  background: #313244;
  padding: 0.5rem 1rem;
  border-radius: 6px;
  color: #89b4fa;
  font-size: 0.9rem;
  transition: background 0.15s;
}

.links a:hover { background: #45475a; text-decoration: none; }

.hint {
  color: #585b70;
  font-size: 0.8rem;
}

.page { padding: 2rem; max-width: 800px; margin: 0 auto; }
nav { margin: 1.5rem 0; display: flex; gap: 1rem; justify-content: center; }
"#,
    );

    // .gitignore
    write_file(
        path,
        ".gitignore",
        "node_modules/\ndist/\n*.tsbuildinfo\n",
    );

    // .env (not needed for tina4js but keep consistent — skip the common one)

    println!("  {} Created tina4-js scaffold", icon_ok().green());
}

// -- Step 5: Install dependencies (non-fatal) --------------------------------

fn install_deps(language: &str, path: &str) {
    // Lets a test scaffold a project without touching the network.
    if std::env::var("TINA4_INIT_NO_INSTALL").is_ok() {
        println!("\n{} Skipping dependency install (TINA4_INIT_NO_INSTALL)", icon_play().green());
        return;
    }
    println!(
        "\n{} Installing dependencies...",
        icon_play().green()
    );

    let ok = match language {
        "python" if console::is_ish() => pip_install_deps(path),
        "python" => run_cmd_in(path, "uv", &["sync"]),
        "php" => run_cmd_in(path, "composer", &["install"]),
        "ruby" => run_cmd_in(path, "bundle", &["install"]),
        "nodejs" | "tina4js" => run_cmd_in(path, "npm", &["install"]),
        _ => true,
    };

    if ok {
        println!("  {} Dependencies installed", icon_ok().green());
    } else {
        println!(
            "  {} Dependency install failed — you can run it manually later",
            icon_warn().yellow()
        );
    }
}

/// iSH: Python's own venv, then pip installs the dependencies pyproject.toml
/// lists (read with tomllib, so edits to the list are honoured). `tina4 serve`
/// runs .venv/bin/python when it exists.
fn pip_install_deps(path: &str) -> bool {
    let venv_python = format!("{}/.venv/bin/python", path);
    run_cmd_in(path, "python3", &["-m", "venv", ".venv"])
        && run_cmd_in(path, &venv_python, &["-c", PIP_INSTALL_PYPROJECT_DEPS])
}

const PIP_INSTALL_PYPROJECT_DEPS: &str = "import subprocess, sys, tomllib\n\
deps = tomllib.load(open('pyproject.toml', 'rb'))['project'].get('dependencies', [])\n\
sys.exit(subprocess.call([sys.executable, '-m', 'pip', 'install', *deps]))\n";

/// iSH: `tina4 update`'s framework step without uv - upgrade the tina4-python
/// requirement pyproject.toml lists, with the project's own .venv pip.
pub fn pip_upgrade_framework(path: &str) -> bool {
    let venv_python = format!("{}/.venv/bin/python", path);
    run_cmd_in(path, &venv_python, &["-c", PIP_UPGRADE_TINA4_PYTHON])
}

const PIP_UPGRADE_TINA4_PYTHON: &str = "import re, subprocess, sys, tomllib\n\
deps = tomllib.load(open('pyproject.toml', 'rb'))['project'].get('dependencies', [])\n\
mine = [d for d in deps if re.split(r'[^A-Za-z0-9._-]', d, maxsplit=1)[0].lower().replace('_', '-') == 'tina4-python'] or ['tina4-python']\n\
sys.exit(subprocess.call([sys.executable, '-m', 'pip', 'install', '--upgrade', *mine]))\n";

// -- File helpers ------------------------------------------------------------

fn write_file(base: &str, rel_path: &str, contents: &str) {
    let full = Path::new(base).join(rel_path);
    if full.exists() {
        println!(
            "  {} {} already exists, skipping",
            icon_warn().yellow(),
            rel_path
        );
        return;
    }
    // Ensure parent directory exists
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| {
            eprintln!("  {} Failed to create directory for {}: {}", icon_fail().red(), rel_path, e);
        });
    }
    fs::write(&full, contents).unwrap_or_else(|e| {
        eprintln!("  {} Failed to write {}: {}", icon_fail().red(), rel_path, e);
    });
    println!("  {} Created {}", icon_ok().green(), rel_path);
}

fn project_name_from_path(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "tina4-project".to_string())
        .replace(' ', "-")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn first_installed_prefers_python_then_php_then_nodejs_then_ruby() {
        // Everything installed → Python wins (top of the order).
        assert_eq!(pick_first_installed(|_| true), Some("python"));
        // Python absent → PHP; then Node.js; then Ruby.
        assert_eq!(pick_first_installed(|l| l != "python"), Some("php"));
        assert_eq!(pick_first_installed(|l| l == "nodejs" || l == "ruby"), Some("nodejs"));
    }

    #[test]
    fn first_installed_picks_ruby_when_only_ruby_is_ready() {
        // The maintainer's example: a box with only Ruby makes a Ruby project.
        assert_eq!(pick_first_installed(|l| l == "ruby"), Some("ruby"));
    }

    #[test]
    fn first_installed_is_none_when_no_runtime_is_present() {
        assert_eq!(pick_first_installed(|_| false), None);
    }

    #[test]
    fn init_target_joins_a_bare_name_onto_the_projects_folder() {
        // The bug (#133): `tina4 init php my-app` created ./my-app instead of
        // landing in the configured projects folder.
        let dir = PathBuf::from("/home/u/projects");
        assert_eq!(
            resolve_init_target("my-app", Some(dir.clone())),
            dir.join("my-app")
        );
    }

    #[test]
    fn init_target_honours_an_explicit_path_verbatim() {
        let dir = Some(PathBuf::from("/home/u/projects"));
        // A leading ./, a separator, and an absolute path are all "explicit" and
        // must NOT be relocated into the projects folder.
        assert_eq!(resolve_init_target("./app", dir.clone()), PathBuf::from("./app"));
        assert_eq!(resolve_init_target("../app", dir.clone()), PathBuf::from("../app"));
        assert_eq!(resolve_init_target("sub/app", dir.clone()), PathBuf::from("sub/app"));
        assert_eq!(resolve_init_target("/tmp/app", dir), PathBuf::from("/tmp/app"));
    }

    #[test]
    fn init_target_is_verbatim_when_no_projects_folder_is_configured() {
        // No config → behave exactly as before (relative to the cwd).
        assert_eq!(resolve_init_target("my-app", None), PathBuf::from("my-app"));
    }

    #[test]
    fn scaffold_binds_a_default_sqlite_database() {
        // Every backend project must ship a bound database in its .env so a
        // scaffolded resource serves immediately instead of 500-ing with
        // "No database bound".
        for lang in ["python", "php", "ruby", "nodejs"] {
            let dir = std::env::temp_dir().join(format!("tina4_init_env_{lang}_{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            scaffold_project(lang, dir.to_str().unwrap());
            let env = fs::read_to_string(dir.join(".env")).expect("scaffold wrote a .env");
            assert!(
                env.contains("TINA4_DATABASE_URL=sqlite:"),
                "{lang} .env must bind a default SQLite database, got:\n{env}"
            );
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn scaffold_writes_a_random_canonical_secret_not_a_placeholder() {
        // F8: the scaffolded .env must carry a per-scaffold RANDOM TINA4_SECRET
        // (the key all four backends read), never the known placeholder that
        // `tina4 env --migrate` would otherwise promote into a live signing key.
        let read_secret = |lang: &str, suffix: &str| -> String {
            let dir = std::env::temp_dir()
                .join(format!("tina4_init_secret_{lang}_{suffix}_{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            scaffold_project(lang, dir.to_str().unwrap());
            let env = fs::read_to_string(dir.join(".env")).expect("scaffold wrote a .env");
            let _ = fs::remove_dir_all(&dir);
            assert!(!env.contains("change-me-in-production"), "shipped the placeholder secret:\n{env}");
            assert!(!env.contains("\nSECRET="), "shipped the legacy SECRET key, not TINA4_SECRET:\n{env}");
            env.lines()
                .find_map(|l| l.strip_prefix("TINA4_SECRET="))
                .expect("backend .env must set TINA4_SECRET")
                .to_string()
        };
        // Present, random and high-entropy for every backend language.
        for lang in ["python", "php", "ruby", "nodejs"] {
            let s = read_secret(lang, "a");
            // Never embed the secret value in a failure message (rust/cleartext-logging):
            // report its length instead, which is all the assertion is about.
            assert_eq!(s.len(), 64, "{lang}: expected a 256-bit hex secret, got {} chars", s.len());
            assert!(s.chars().all(|c| c.is_ascii_hexdigit()), "{lang}: secret must be hex, got {} chars", s.len());
        }
        // Two scaffolds must not share a secret.
        assert_ne!(read_secret("php", "x"), read_secret("php", "y"), "two scaffolds shared a secret");
    }

    #[test]
    fn ruby_scaffold_gemfile_bundles_tina4ruby_and_sqlite3() {
        // sqlite3 is an APP dependency (ADR-0067): tina4ruby requires it lazily
        // and does not declare it. The scaffold binds a SQLite database in .env,
        // so the Gemfile must carry the driver or that database cannot open.
        let dir = std::env::temp_dir().join(format!("tina4_init_gemfile_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        scaffold_project("ruby", dir.to_str().unwrap());
        let gemfile = fs::read_to_string(dir.join("Gemfile")).expect("scaffold wrote a Gemfile");
        assert!(gemfile.lines().any(|l| l.starts_with("gem \"tina4ruby\"")), "got:\n{gemfile}");
        assert!(gemfile_declares_sqlite3(&gemfile), "Gemfile must declare sqlite3, got:\n{gemfile}");
        // sqlite3-ruby <= 2.10.1 truncates a SQL string of 4 GiB or more
        // (CVE-2026-128084); a new project must never resolve one.
        assert!(
            gemfile.contains("gem \"sqlite3\", \">= 2.10.2\""),
            "Gemfile must pin sqlite3 at the patched floor, got:\n{gemfile}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn gemfile_sqlite3_detection_matches_a_real_declaration_only() {
        for declared in [
            "gem \"sqlite3\"",
            "gem 'sqlite3'",
            "gem \"sqlite3\", \"~> 2.0\"",
            "  gem 'sqlite3', '>= 1.4', require: false",
            "gem(\"sqlite3\")",
        ] {
            assert!(gemfile_declares_sqlite3(declared), "should match: {declared}");
        }
        for absent in [
            "gem \"tina4ruby\"",
            "# gem \"sqlite3\"",
            "gem \"sqlite3-ruby\"",
            "gems \"sqlite3\"",
            "",
        ] {
            assert!(!gemfile_declares_sqlite3(absent), "should not match: {absent}");
        }
    }

    #[test]
    fn gemfile_with_sqlite3_appends_once() {
        let before = "source \"https://rubygems.org\"\n\ngem \"tina4ruby\", \"~> 3.0\"";
        let after = gemfile_with_sqlite3(before).expect("missing sqlite3 must be added");
        assert!(after.starts_with(before), "existing lines must be kept verbatim");
        assert!(gemfile_declares_sqlite3(&after));
        assert!(gemfile_with_sqlite3(&after).is_none(), "second pass must change nothing");
        assert!(gemfile_with_sqlite3("gem 'sqlite3', '~> 1.7'\n").is_none());
    }

    #[test]
    fn ensure_gemfile_sqlite3_edits_a_real_file_idempotently() {
        let dir = std::env::temp_dir().join(format!("tina4_ensure_sqlite3_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Gemfile");
        fs::write(&path, "source \"https://rubygems.org\"\ngem \"tina4ruby\"\n").unwrap();
        assert!(ensure_gemfile_sqlite3(&path), "first call adds the gem");
        assert!(!ensure_gemfile_sqlite3(&path), "second call is a no-op");
        let content = fs::read_to_string(&path).unwrap();
        assert_eq!(content.matches("gem \"sqlite3\"").count(), 1, "got:\n{content}");
        assert!(!ensure_gemfile_sqlite3(&dir.join("missing-Gemfile")), "no Gemfile, no change");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scaffold_gitignores_the_dev_secret_file() {
        // On its first dev run the framework mints a JWT signing secret and
        // writes it to .env.local. Every backend scaffold must ignore that file
        // or the secret is committable — .env does not cover .env.local.
        // The sentinel is a line unique to that language's own template, so the
        // test also fails if the dispatcher routes a language to the wrong one.
        for (lang, sentinel) in [
            ("python", ".venv/"),
            ("php", "cache/"),
            ("ruby", "Gemfile.lock"),
            ("nodejs", "node_modules/"),
        ] {
            let dir = std::env::temp_dir()
                .join(format!("tina4_init_ignore_{lang}_{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            scaffold_project(lang, dir.to_str().unwrap());
            let ignored = fs::read_to_string(dir.join(".gitignore"))
                .expect("scaffold wrote a .gitignore");
            assert!(
                ignored.lines().any(|l| l.trim() == sentinel),
                "{lang} must get its own template (sentinel {sentinel}), got:\n{ignored}"
            );
            assert!(
                ignored.lines().any(|l| l.trim() == ".env.local"),
                "{lang} .gitignore must ignore .env.local, got:\n{ignored}"
            );
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn tina4js_scaffold_uses_the_current_framework_release() {
        let dir = std::env::temp_dir().join(format!("tina4_init_js_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        scaffold_project("tina4js", dir.to_str().unwrap());
        let package_json = fs::read_to_string(dir.join("package.json")).expect("package.json");

        assert!(
            package_json.contains("\"tina4js\": \"^1.7.5\""),
            "new projects must use the current tina4-js release:\n{package_json}"
        );
        // The app build is esbuild, not Vite: scripts drive the tina4js CLI,
        // esbuild is the only bundler devDep, and nothing Vite is scaffolded.
        assert!(package_json.contains("\"dev\": \"tina4js dev\""), "{package_json}");
        assert!(package_json.contains("\"esbuild\":"), "{package_json}");
        assert!(!package_json.contains("vite"), "no Vite in the scaffold:\n{package_json}");
        assert!(!dir.join("vite.config.ts").exists(), "no vite.config.ts");
        assert!(dir.join("src/routes/index.ts").exists(), "route barrel present");
        let _ = fs::remove_dir_all(&dir);
    }
}
