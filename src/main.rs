// Copyright (c) 2026 Code Infinity
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pub mod console;
mod ai_gateway;
mod auth;
mod codeql;
mod deploy;
mod env_config;
mod env_migrate;
mod detect;
mod doctor;
mod init;
mod install;
mod manifest;
mod metrics;
mod rag;
mod scss;
mod session;
mod setup;
mod skills;
mod uninstall;
mod upgrade;
mod watcher;

use clap::{Parser, Subcommand};
use colored::Colorize;

use crate::console::{icon_eye, icon_fail, icon_info, icon_ok, icon_play, icon_warn};

#[derive(Parser)]
#[command(
    name = "tina4",
    version = env!("CARGO_PKG_VERSION"),
    about = "Tina4 — Unified CLI for Python, PHP, Ruby, and Node.js",
    long_about = "The Tina4 CLI detects your project language, manages runtimes,\ncompiles SCSS, watches files for dev-reload, and delegates\nto the language-specific CLI (tina4python, tina4php, tina4ruby, tina4nodejs)."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Check installed languages and tools
    Doctor,

    /// Guided, menu-driven setup: install everything + scaffold a ready-to-run project
    Setup {
        /// Show the menu and plan without installing or scaffolding anything (for testing)
        #[arg(long)]
        dry_run: bool,
        /// Run the real menu + scaffold + CLAUDE.md, but skip all system installs (safe local test)
        #[arg(long)]
        skip_install: bool,
        /// Internal: this is the elevated (Administrator) re-run. Skips the menu
        /// and takes answers from the flags below. Set by the UAC relaunch —
        /// env vars do NOT survive Start-Process -Verb RunAs, so answers ride
        /// on argv instead. (hidden from --help)
        #[arg(long, hide = true)]
        elevated: bool,
        /// Internal: pre-selected language for the elevated re-run.
        #[arg(long, hide = true)]
        lang: Option<String>,
        /// Internal: pre-selected AI tool (desktop|code|none) for the elevated re-run.
        #[arg(long = "ai", hide = true)]
        ai: Option<String>,
        /// Internal: projects folder for the elevated re-run.
        #[arg(long = "projects-dir", hide = true)]
        projects_dir: Option<String>,
        /// Internal: project name for the elevated re-run.
        #[arg(long = "name", hide = true)]
        name: Option<String>,
    },

    /// Install a language runtime or tool (python, php, ruby, nodejs, tina4-js, codeql)
    Install {
        /// Target to install: python, php, ruby, nodejs, tina4-js, codeql
        lang: String,
    },

    /// Scaffold a new Tina4 project: tina4 init <language> <path>
    Init {
        /// Language: python, php, ruby, nodejs, js (tina4-js frontend SPA).
        /// Optional — if omitted, the first installed runtime is used
        /// (Python → PHP → Node.js → Ruby) and announced.
        lang: Option<String>,
        /// Project name (created in your configured projects folder) OR an explicit
        /// path (absolute, or starting with `.`/a separator), used verbatim
        path: Option<String>,
    },

    /// Start the server with file watcher and SCSS compilation.
    /// Production servers are auto-detected; use --dev to force the dev server.
    Serve {
        /// Optional project name — resolved against the current folder, then
        /// your configured projects folder, and cd'd into before serving.
        #[arg(value_name = "PROJECT")]
        project: Option<String>,

        /// Port number (default: auto per framework — php:7145, python:7146, ruby:7147, nodejs:7148)
        #[arg(short, long)]
        port: Option<u16>,

        /// Host address (default: 0.0.0.0)
        #[arg(long, default_value = "0.0.0.0")]
        host: String,

        /// Force dev server even if a production server is available
        #[arg(long)]
        dev: bool,

        /// Install and use the best production server for the detected framework
        #[arg(long)]
        production: bool,

        /// Do not open the browser on startup
        #[arg(long)]
        no_browser: bool,

        /// Disable hot-reload signal from the file watcher (sets
        /// TINA4_NO_RELOAD=true). Useful in stable demos and CI.
        #[arg(long)]
        no_reload: bool,

        /// Opt out of port takeover (sets TINA4_NO_TAKEOVER): a busy port is
        /// never reclaimed, even from this project's own dev server. The holder
        /// is left running and serve stops. Pick another port with --port.
        #[arg(long)]
        no_kill: bool,
    },

    /// Compile SCSS files from src/scss/ to src/public/css/
    Scss {
        /// Input directory (default: src/scss)
        #[arg(short, long, default_value = "src/scss")]
        input: String,
        /// Output directory (default: src/public/css)
        #[arg(short, long, default_value = "src/public/css")]
        output: String,
        /// Minify output
        #[arg(short, long)]
        minify: bool,
        /// Watch for changes
        #[arg(short, long)]
        watch: bool,
    },

    /// Detect AI coding tools and install framework context/skills
    Ai {
        /// Subcommand (e.g. `serve`). Omit to install AI-tool context as before.
        #[command(subcommand)]
        command: Option<AiSubcommand>,
        /// Install context for ALL known AI tools (not just detected ones)
        #[arg(long)]
        all: bool,
        /// Overwrite existing context files
        #[arg(long)]
        force: bool,
    },

    /// Sign in to your Tina4 profile with GitHub (first login creates it) at profile.tina4.com
    Login,

    /// Create a Tina4 profile (opens sign-up), then sign in with GitHub
    Register,

    /// Show the signed-in Tina4 profile
    Whoami {
        /// Print as JSON (for tooling / dev-admin)
        #[arg(long)]
        json: bool,
    },

    /// Sign out and remove the stored credentials
    Logout,

    /// Install the latest Tina4 AI skills for Claude, Codex, Cursor, Hermes, DeepSeek, or all
    Skills {
        /// Target coding tool: claude, codex, cursor, hermes, deepseek, or all. Omit for a menu.
        target: Option<String>,
    },

    /// Stop using v2 and switch your Tina4 project to v3 structure
    #[command(name = "i-want-to-stop-using-v2-and-switch-to-v3")]
    IWantToStopUsingV2AndSwitchToV3,

    /// Self-update the tina4 binary and refresh installed Tina4 AI skills
    #[command(alias = "upgrade")]
    Update,

    /// Remove everything the client put on this machine: config + credentials,
    /// the installed Tina4 AI skills, and the binary itself. Lists exactly what
    /// it will touch and asks before removing anything (unless --yes); --dry-run
    /// only reports. Offers to clean this project's .tina4/ too.
    Uninstall {
        /// Show what would be removed without removing anything
        #[arg(long)]
        dry_run: bool,
        /// Do not prompt for confirmation (for scripts)
        #[arg(long)]
        yes: bool,
    },

    /// Download the Tina4 book into the current directory
    Books,

    /// Download framework-specific documentation into .tina4-docs/
    Docs,

    /// Build production assets (SCSS minify + bundle for the front-end)
    Build {
        /// Disable minification (default: minify in production builds)
        #[arg(long)]
        no_minify: bool,
    },

    /// Generate deployment scaffolding (Dockerfile, systemd unit,
    /// nginx server block, or cPanel .htaccess + README)
    Deploy {
        /// Target environment: docker, systemd, nginx, cpanel
        #[arg()]
        target: String,
        /// PHP runtime for `deploy docker`: cli (default), fpm, or swoole.
        /// Ignored for the other languages and targets.
        #[arg(long)]
        runtime: Option<String>,
        /// Overwrite existing files instead of skipping them
        #[arg(long)]
        force: bool,
    },

    /// Configure environment variables interactively
    Env {
        /// Just scan and sync — don't prompt interactively
        #[arg(long)]
        sync: bool,
        /// Only generate .env.example
        #[arg(long)]
        example: bool,
        /// List all env vars the project uses
        #[arg(long)]
        list: bool,
        /// Migrate legacy un-prefixed env vars (DATABASE_URL, SECRET,
        /// SMTP_*, IMAP_*, HOST_NAME, SWAGGER_*, ORM_*) to their
        /// TINA4_* canonical names. Writes a .env.bak backup first.
        #[arg(long)]
        migrate: bool,
        /// Skip confirmation prompts (use with --migrate in CI scripts).
        #[arg(long)]
        yes: bool,
    },

    /// Report code-health top offenders — NATIVE, language-agnostic (ADR-0002).
    /// Scans SOURCE directly (Python/PHP/Ruby/TypeScript+JS/Rust/C/C++/Go) with NO Tina4 project
    /// and NO running framework required: per-file LOC, cyclomatic complexity,
    /// maintainability index, coupling, function count, offenders + `--fail-on`.
    Metrics {
        /// Any supported source directory OR file to scan (default: cwd, auto-detecting src/ or packages/*/src)
        #[arg(long)]
        path: Option<String>,
        /// Exit 1 when any offender is at/above this severity (CI gate)
        #[arg(long = "fail-on", value_name = "warn|error")]
        fail_on: Option<String>,
        /// Machine-readable JSON (matches the dev-admin dashboard shape)
        #[arg(long)]
        json: bool,
        /// Show only the worst N offenders (default: 20)
        #[arg(long)]
        top: Option<usize>,
        /// Exclude a path glob from the scan (repeatable; supports *, **, and ?)
        #[arg(long, value_name = "GLOB")]
        exclude: Vec<String>,
        /// Include tests, specs, and declaration files in the measured source
        #[arg(long)]
        include_non_production: bool,
        /// Do not read or write the .tina4-metrics.json run-history baseline
        /// (by default each scan records a snapshot so the next run reports
        /// what improved or regressed)
        #[arg(long = "no-history")]
        no_history: bool,
        /// Exit 1 if this scan REGRESSED against the committed .tina4-metrics.json
        /// baseline (a new offender file, more offenders, a worse worst-case
        /// complexity on a file that still offends, or more duplicated lines).
        /// The ratchet CI gate: commit a clean baseline, and this fails only when
        /// the code gets measurably worse than it. No baseline = nothing to gate
        /// (warns and passes). Independent of --fail-on; either may trip the exit.
        #[arg(long = "fail-on-regression")]
        fail_on_regression: bool,
        /// Print each offender's stable rule id and a suggested refactoring
        /// move under its row. Opt-in and additive: the default table is
        /// unchanged, and `--json` always carries `rule_id` and `remedy`.
        #[arg(long)]
        suggest: bool,
    },

    /// Run CodeQL locally as a pre-check before pushing, matching CI's GitHub
    /// "default setup (extended)" scan (the per-language security-extended suite)
    /// over JS/TS, Ruby, Python and GitHub Actions. Needs the codeql CLI
    /// (`brew install codeql`, then `codeql pack download codeql/*-queries`).
    /// Exit code is the finding count, so it gates a pre-push hook.
    Codeql {
        /// Source directory to scan (default: current directory)
        #[arg(long)]
        path: Option<String>,
        /// Language to scan, repeatable (default: auto-detected + actions)
        #[arg(long = "language", value_name = "javascript-typescript|python|ruby|actions")]
        languages: Vec<String>,
        /// Skip the GitHub Actions workflow scan
        #[arg(long = "no-actions")]
        no_actions: bool,
    },

    /// Any command the client doesn't own is forwarded verbatim to the detected
    /// framework CLI: `tina4 <cmd> <args...>` -> `<framework-cli> <cmd> <args...>`.
    /// This covers migrate/migrate:create/seed/test/lint/routes/queue/
    /// generate/console and anything a framework adds later. The framework owns
    /// arg parsing and rejects unknowns; dispatch pays zero manifest cost.
    /// `tina4 lint` runs the project's own linter if it has one (ruff/rubocop/
    /// eslint/phpcs), else the runtime's zero-dep syntax check — it installs
    /// nothing (`--fix` applies safe autofixes when the detected tool supports them).
    #[command(external_subcommand)]
    External(Vec<String>),
}

#[derive(Subcommand)]
enum AiSubcommand {
    /// Run the local AI gateway: registration-gated, streams, falls back to Ollama.
    /// Fails fast unless you are signed in AND a model backend is answering.
    Serve {
        /// Port to listen on (default 11435)
        #[arg(long)]
        port: Option<u16>,
        /// Backend URL override (default: auto-detect ai-server :11437 then Ollama :11434)
        #[arg(long)]
        backend: Option<String>,
    },
}

/// Android denies apps hard links, so every uv that tina4 starts (uv sync,
/// uv run, uv tool install) would warn "Failed to hardlink files" and then
/// copy anyway. Ask for the copy up front; a user's own setting wins.
fn prefer_uv_copy_on_android() {
    if console::is_android() && std::env::var_os("UV_LINK_MODE").is_none() {
        std::env::set_var("UV_LINK_MODE", "copy");
    }
}

/// The App Store build of iSH raises SIGSYS on any system call it does not
/// implement, where Linux returns ENOSYS, and leaves the call's result register
/// holding the syscall number. Left at its default the signal kills the process
/// (Python 3.12+ probes pidfd_open on its first request, so every Python dev
/// server died there). Ignoring it is worse: the call then "succeeds" with its
/// own number, so musl's pwrite, which tries pwritev2 first, reports 379 bytes
/// written and writes none, and SQLite silently loses every write.
///
/// The fix is to answer the signal the way Linux answers the call: a handler
/// that puts -ENOSYS in eax, so libc and the runtimes take their own fallbacks.
/// One goes in for tina4 itself; a handler does not survive exec, so the
/// programs tina4 starts get the same handler from a small preloaded library
/// (src/ish_sigsys.c, built by build.rs), written under ~/.tina4/ish/.
#[cfg(all(target_os = "linux", target_arch = "x86", target_env = "musl"))]
mod ish_sigsys {
    use std::path::PathBuf;

    const SHIM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ish_sigsys.so"));
    /// eax in musl's i386 mcontext_t, whose gregs the libc crate keeps opaque.
    const REG_EAX: usize = 11;

    extern "C" fn on_sigsys(_: libc::c_int, _: *mut libc::siginfo_t, context: *mut libc::c_void) {
        unsafe {
            let context = context as *mut libc::ucontext_t;
            let gregs = std::ptr::addr_of_mut!((*context).uc_mcontext) as *mut u32;
            *gregs.add(REG_EAX) = (-libc::ENOSYS) as u32;
        }
    }

    pub fn install() {
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            let handler: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) = on_sigsys;
            action.sa_sigaction = handler as libc::sighandler_t;
            action.sa_flags = libc::SA_SIGINFO | libc::SA_RESTART;
            libc::sigaction(libc::SIGSYS, &action, std::ptr::null_mut());
        }
        if let Some(shim) = write_shim() {
            let preload = match std::env::var("LD_PRELOAD") {
                Ok(existing) if !existing.is_empty() => format!("{}:{}", shim.display(), existing),
                _ => shim.display().to_string(),
            };
            std::env::set_var("LD_PRELOAD", preload);
        }
    }

    /// The shim's path, written first if it is missing or out of date. None
    /// when it cannot be written; the programs tina4 starts then go without.
    fn write_shim() -> Option<PathBuf> {
        if SHIM.is_empty() {
            return None;
        }
        let dir = PathBuf::from(std::env::var_os("HOME")?).join(".tina4").join("ish");
        let path = dir.join("sigsys-enosys.so");
        if std::fs::read(&path).ok().as_deref() != Some(SHIM) {
            std::fs::create_dir_all(&dir).ok()?;
            let partial = dir.join(format!(".sigsys-enosys.so.{}", std::process::id()));
            std::fs::write(&partial, SHIM).ok()?;
            std::fs::rename(&partial, &path).ok()?;
        }
        Some(path)
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn embedded_shim_is_an_i386_shared_object() {
            let elf = super::SHIM;
            assert_eq!(&elf[..4], b"\x7fELF");
            assert_eq!(elf[4], 1, "ELFCLASS32");
            assert_eq!(u16::from_le_bytes([elf[16], elf[17]]), 3, "ET_DYN");
            assert_eq!(u16::from_le_bytes([elf[18], elf[19]]), 3, "EM_386");
        }
    }
}

fn answer_sigsys_with_enosys_on_ish() {
    #[cfg(all(target_os = "linux", target_arch = "x86", target_env = "musl"))]
    if console::is_ish() {
        ish_sigsys::install();
    }
}

fn main() {
    #[cfg(unix)]
    // Rust ignores SIGPIPE, which turns a normal early-closing pipeline
    // (`tina4 metrics --json | head`) into a noisy Broken-pipe panic. Restore
    // the Unix CLI convention before any output is written.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    console::enable_ansi();

    prefer_uv_copy_on_android();
    answer_sigsys_with_enosys_on_ish();

    // Top-level help is the ONLY place the manifest is consumed: render clap's
    // help for the native conductor commands, then append the framework's
    // DISCOVERED commands. `--refresh` re-queries past the fingerprint cache.
    // Everything else goes straight to clap + dispatch (zero manifest cost).
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let first = raw_args.first().map(String::as_str);
    let wants_help = raw_args.is_empty()
        || matches!(first, Some("-h" | "--help" | "help"))
        || raw_args.iter().all(|a| a == "--refresh");
    if wants_help {
        let refresh = raw_args.iter().any(|a| a == "--refresh");
        print_help(refresh);
        return;
    }

    let cli = Cli::parse();

    match cli.command {
        Commands::Doctor => doctor::run(),

        Commands::Codeql { path, languages, no_actions } => codeql::run(path, languages, no_actions),

        Commands::Setup { dry_run, skip_install, elevated, lang, ai, projects_dir, name } => {
            setup::run(setup::SetupArgs {
                dry_run,
                skip_install,
                elevated,
                lang,
                ai,
                projects_dir,
                name,
            })
        }

        Commands::Install { lang } => install::run(&lang),

        Commands::Init { lang, path } => init::run(lang.as_deref(), path.as_deref()),

        Commands::Serve { project, port, host, dev, production, no_browser, no_reload, no_kill } =>
            run_serve(ServeArgs { project, port, host, dev, production, no_browser, no_reload, no_kill }),

        Commands::Scss {
            input,
            output,
            minify,
            watch,
        } => {
            scss::compile_dir(&input, &output, minify);
            if watch {
                println!(
                    "{} Watching {} for SCSS changes...",
                    icon_play().green(),
                    input.cyan()
                );
                watcher::watch_scss(&input, &output, minify);
            }
        }

        // Native, language-agnostic metrics engine (ADR-0002). No longer
        // forwarded to the framework CLI — scans SOURCE directly, no project
        // or running framework required.
        Commands::Metrics { path, fail_on, json, top, exclude, include_non_production, no_history, fail_on_regression, suggest } => {
            std::process::exit(metrics::run(metrics::RunOptions {
                path,
                top,
                json,
                fail_on,
                exclusions: exclude,
                include_non_production,
                no_history,
                fail_on_regression,
                suggest,
            }));
        }

        // Any non-native command (migrate, migrate:create, seed, test, routes,
        // queue, generate, console, ...) is forwarded verbatim to the
        // framework CLI. The framework owns arg parsing and rejects unknowns, so
        // the client carries no per-command flag knowledge and can never drift
        // out of parity with the framework's command surface.
        Commands::External(args) => delegate_command(args),

        Commands::Ai { command, all, force } => match command {
            Some(AiSubcommand::Serve { port, backend }) => ai_gateway::serve(port, backend),
            None => {
                // Check if this is a tina4-js (frontend) project — handle directly
                if is_tina4js_project() {
                    handle_tina4js_ai(all, force);
                } else {
                    let mut args = vec!["ai".to_string()];
                    if all { args.push("--all".into()); }
                    if force { args.push("--force".into()); }
                    delegate_command(args);
                }
            }
        },

        Commands::Login => auth::login(),
        Commands::Register => auth::register(),
        Commands::Whoami { json } => auth::whoami(json),
        Commands::Logout => auth::logout(),

        Commands::Skills { target } => {
            let ok = match target {
                Some(target) => setup::install_skills(&target),
                None => setup::install_skills_interactive(),
            };
            if !ok {
                std::process::exit(2);
            }
        }

        Commands::IWantToStopUsingV2AndSwitchToV3 => upgrade::run(),

        Commands::Update => handle_update(),

        Commands::Uninstall { dry_run, yes } => uninstall::run(dry_run, yes),

        Commands::Books => handle_books(),
        Commands::Docs => handle_docs(),
        Commands::Build { no_minify } => {
            // For now `build` runs the SCSS compiler in minify-by-default
            // mode and delegates to the language CLI for any
            // language-specific bundling step (Node bundles via
            // `tina4nodejs build`, etc.). This stays small intentionally —
            // the alternative is dragging a full asset pipeline in.
            scss::compile_dir("src/scss", "src/public/css", !no_minify);
            // Try the language CLI's build subcommand; if the language
            // doesn't have one, the delegate exits non-zero and we
            // surface that to the user — they get to decide whether
            // to wire one up.
            delegate_command(vec!["build".into()]);
        }

        Commands::Deploy { target, runtime, force } => deploy::run(&target, runtime.as_deref(), force),

        Commands::Env { sync, example, list, migrate, yes } => {
            if migrate {
                env_migrate::run(yes);
            } else {
                env_config::run(sync, example, list);
            }
        }
    }
}

// ── Help (native + discovered) ───────────────────────────────────

/// Render `tina4 --help`: clap's help for the native conductor commands, then
/// the commands DISCOVERED from the detected framework's `commands --json`
/// manifest. The manifest is consumed HERE ONLY — dispatch never touches it, so
/// a discovery miss just yields a shorter listing, never a broken command.
/// `refresh` re-queries past the fingerprint cache.
fn print_help(refresh: bool) {
    use clap::CommandFactory;
    let mut command = Cli::command();
    print!("{}", command.render_long_help());

    let info = match detect::detect_language() {
        Some(info) => info,
        None => return,
    };
    let discovered = match manifest::load(&info, refresh) {
        Some(manifest) => manifest,
        None => return,
    };

    // Skip commands clap already prints (the native conductor set) plus the
    // framework's own `help` — list only what's genuinely extra.
    let native: std::collections::HashSet<String> = command
        .get_subcommands()
        .map(|s| s.get_name().to_string())
        .collect();
    let extra: Vec<&manifest::Command> = discovered
        .commands
        .iter()
        .filter(|c| c.name != "help" && !native.contains(&c.name))
        .collect();
    if extra.is_empty() {
        return;
    }

    println!(
        "\nDiscovered from {} {} (via {}):",
        discovered.framework.cyan(),
        discovered.version.dimmed(),
        info.cli_name()
    );
    let width = extra.iter().map(|c| c.name.len()).max().unwrap_or(0);
    for command in extra {
        println!("  {:<width$}  {}", command.name, command.summary);
        if !command.subcommands.is_empty() {
            println!("  {:<width$}    {}", "", command.subcommands.join(", ").dimmed());
        }
    }
}

// ── Serve ────────────────────────────────────────────────────────

/// The environment `--production` puts in front of the framework.
///
/// Returned rather than set, so it can be asserted without mutating the
/// process: `handle_serve` takes over the process once it spawns the server,
/// which leaves no seam to test through otherwise.
fn production_env() -> [(&'static str, &'static str); 2] {
    [
        // No dev toolbar, no error overlay, no template recompilation.
        ("TINA4_DEBUG", "false"),
        // The framework's signal that the CLI meant production, as opposed to
        // inferring it from TINA4_DEBUG being false (which a plain
        // `tina4 serve` also produces on a project that sets it). Node forks a
        // worker per CPU core on this.
        ("TINA4_PRODUCTION", "true"),
    ]
}


/// Resolve the project to serve (a named project, or the current folder, or
/// the configured projects folder) and hand off to [`handle_serve`]. Extracted
/// from `main`'s Serve arm so the dispatch stays a thin match.
/// Arguments for run_serve, grouped like setup's SetupArgs so the single
/// dispatch call stays within clippy's argument-count limit.
struct ServeArgs {
    project: Option<String>,
    port: Option<u16>,
    host: String,
    dev: bool,
    production: bool,
    no_browser: bool,
    no_reload: bool,
    no_kill: bool,
}

fn run_serve(args: ServeArgs) {
    let ServeArgs { project, port, host, dev, production, no_browser, no_reload, no_kill } = args;
    // `tina4 serve <projectname>` — resolve the named project and
    // change into it before serving. Look in the current folder
    // first (./<name>), then the configured projects folder.
    if let Some(name) = project {
        let cwd_candidate = std::env::current_dir()
            .map(|d| d.join(&name))
            .ok()
            .filter(|p| p.is_dir());
        let resolved = cwd_candidate.or_else(|| {
            crate::setup::configured_projects_dir()
                .map(|d| d.join(&name))
                .filter(|p| p.is_dir())
        });
        match resolved {
            Some(path) => {
                if let Err(e) = std::env::set_current_dir(&path) {
                    eprintln!(
                        "{} Could not enter {}: {}",
                        icon_fail().red(),
                        path.display(),
                        e
                    );
                    std::process::exit(1);
                }
                println!("{} Serving {}", icon_play().green(), path.display().to_string().cyan());
            }
            None => {
                let dir = crate::setup::configured_projects_dir()
                    .map(|d| d.display().to_string())
                    .unwrap_or_else(|| "(none configured)".to_string());
                eprintln!(
                    "{} Project '{}' not found in the current folder or your projects folder ({})",
                    icon_fail().red(),
                    name,
                    dir
                );
                std::process::exit(1);
            }
        }
    } else if detect::detect_language().is_none() {
        // Bare `tina4 serve` and the current folder is NOT a Tina4
        // project. Fall back to the configured projects folder: if it
        // holds exactly one project, cd into it and serve; if several,
        // list them and ask the user to name one; if none, guide them.
        if let Some(projects_dir) = crate::setup::configured_projects_dir() {
            let mut found: Vec<std::path::PathBuf> = std::fs::read_dir(&projects_dir)
                .map(|rd| {
                    rd.filter_map(|e| e.ok().map(|e| e.path()))
                        .filter(|p| p.is_dir() && detect::dir_is_tina4_project(p))
                        .collect()
                })
                .unwrap_or_default();
            found.sort();
            match found.len() {
                1 => {
                    let path = &found[0];
                    if let Err(e) = std::env::set_current_dir(path) {
                        eprintln!("{} Could not enter {}: {}", icon_fail().red(), path.display(), e);
                        std::process::exit(1);
                    }
                    println!("{} Serving {}", icon_play().green(), path.display().to_string().cyan());
                }
                0 => {
                    eprintln!(
                        "{} Not in a Tina4 project, and no projects found in {}.",
                        icon_fail().red(),
                        projects_dir.display()
                    );
                    eprintln!("  Run {} to scaffold one, or cd into a project first.", "tina4 setup".cyan());
                    std::process::exit(1);
                }
                _ => {
                    eprintln!(
                        "{} Not in a Tina4 project. Projects in {}:",
                        icon_info().blue(),
                        projects_dir.display()
                    );
                    for p in &found {
                        if let Some(n) = p.file_name().and_then(|s| s.to_str()) {
                            eprintln!("    {}", n.cyan());
                        }
                    }
                    eprintln!("  Run {} to serve one.", "tina4 serve <name>".cyan());
                    std::process::exit(1);
                }
            }
        } else {
            eprintln!(
                "{} Not in a Tina4 project (no app.py / index.php / app.rb / app.ts here).",
                icon_fail().red()
            );
            eprintln!("  cd into a project, or run {} first.", "tina4 setup".cyan());
            std::process::exit(1);
        }
    }
    // --no-reload is the flag form of TINA4_NO_RELOAD=true.
    // Set it in the environment before handing off to the
    // server bootstrap so the watcher and language CLI both
    // see it.
    if no_reload {
        std::env::set_var("TINA4_NO_RELOAD", "true");
    }
    // --no-kill is the flag form of TINA4_NO_TAKEOVER=true. Set it in
    // the environment so the CLI's own takeover gate and the framework's
    // runtime bind-failure path both read the same opt-out.
    if no_kill {
        std::env::set_var("TINA4_NO_TAKEOVER", "true");
    }
    // TINA4_NO_BROWSER is now set for the child unconditionally inside
    // handle_serve — the CLI opens the browser, the framework must not.
    // The conditional set that used to live here only covered the
    // --no-browser case, which left a plain `serve` opening a duplicate
    // tab from the framework side.
    handle_serve(port, &host, dev, production, no_browser);
}
/// Resolve the port to serve on: an explicit `--port` wins; otherwise load `.env`
/// (without overriding existing env vars) and take `TINA4_PORT`, then `PORT`, then
/// the framework default. Split out of handle_serve to keep that function readable.
fn resolve_requested_port(explicit: Option<u16>, default_port: u16) -> u16 {
    if let Some(p) = explicit {
        return p;
    }
    // Read .env file if it exists (don't override existing env vars)
    if let Ok(contents) = std::fs::read_to_string(".env") {
        for line in env_config::strip_utf8_bom(&contents).lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                let key = key.trim();
                let value = env_config::unquote_env_value(value);
                if std::env::var(key).is_err() {
                    std::env::set_var(key, value);
                }
            }
        }
    }
    // Check TINA4_PORT first, then PORT, then framework default
    std::env::var("TINA4_PORT")
        .or_else(|_| std::env::var("PORT"))
        .ok()
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(default_port)
}


/// Apply the --dev / --production flags before the server starts: force
/// TINA4_DEBUG on for --dev, or set the production env and install the best
/// production server for --production. Extracted from handle_serve.
fn apply_serve_mode_flags(force_dev: bool, force_production: bool, info: &detect::ProjectInfo) {
    // Set TINA4_DEBUG=true when --dev flag is used, so the framework
    // CLI forces the dev server even if a production server is installed
    if force_dev {
        std::env::set_var("TINA4_DEBUG", "true");
        println!(
            "{} Dev mode forced — production server detection disabled",
            icon_info().blue()
        );
    }

    // --production: install best production server if not available, force debug off
    if force_production {
        for (key, value) in production_env() {
            std::env::set_var(key, value);
        }
        // TINA4_PRODUCTION is how a framework knows the CLI meant production,
        // as opposed to merely inferring it from TINA4_DEBUG being false (which
        // is also true for a plain `tina4 serve` on a project that sets it).
        //
        // Node reads it to decide whether to fork a worker per CPU core. Nothing
        // set it, so `tina4 serve --production` ran ONE process on ONE core, and
        // the cluster path was unreachable from the CLI - which is also why its
        // never-worked bug went unnoticed for so long. Measured before this
        // line existed: `--production` printed a plain banner; only
        // `TINA4_PRODUCTION=true tina4 serve --production` printed
        // "(cluster, 8 workers)".
        //
        // Python, PHP and Ruby do not read it, so this is a no-op for them
        // today. It is set unconditionally rather than per-language so the
        // meaning stays "the operator asked for production", not "Node needs a
        // flag" - the next framework to want the distinction gets it free.
        println!(
            "{} Production mode — installing best server if needed",
            icon_play().green()
        );
        install_production_server(info);
    }
}
pub fn handle_serve(port: Option<u16>, host: &str, force_dev: bool, force_production: bool, no_browser: bool) {
    // The CLI owns browser-opening (tina4: ADR-0070). Decide OUR answer here,
    // before any child is spawned, then suppress the child's unconditionally.
    //
    // Every framework also opens a browser on listen unless TINA4_NO_BROWSER is
    // set, so without the set_var below a plain `tina4 serve` would open the
    // framework's tab on top of ours.
    //
    // The read must happen BEFORE the set_var below, or we would suppress
    // ourselves along with the child. It also runs before --dev/--production
    // rewrite TINA4_DEBUG, so the mode comes from the flags and the project.
    let frontend_only = matches!(
        detect::detect_language(),
        Some(ref i) if i.language == "tina4js"
    );
    let mode = resolve_serve_mode(serve_env_lookup, force_dev, force_production, frontend_only);
    let cli_opens_browser = should_open_browser(serve_env_lookup, no_browser, mode);
    // Inherited by every spawn site in start_language_server, so a new runtime
    // cannot forget it the way a per-Command .env() call could.
    std::env::set_var("TINA4_NO_BROWSER", "true");

    // Background version check — warns if CLI is outdated
    std::thread::spawn(|| {
        if let Some(latest_tag) = get_latest_version() {
            let latest = latest_tag.trim_start_matches('v');
            if latest != CURRENT_VERSION {
                eprintln!(
                    "\n{} Tina4 CLI {} available (you have {}). Run: tina4 update\n",
                    icon_warn().yellow(),
                    latest.cyan(),
                    CURRENT_VERSION.dimmed()
                );
            }
        }
    });

    let lang = detect::detect_language();

    let info = match lang {
        Some(i) => i,
        None => {
            eprintln!(
                "{} No Tina4 project detected. Run: tina4 init <language> <path>",
                icon_fail().red()
            );
            std::process::exit(1);
        }
    };

    // Port priority: CLI flag > TINA4_PORT env/dotenv > PORT env/dotenv > framework default
    let requested_port = resolve_requested_port(port, info.default_port());

    // A busy port, whether from --port or the default, is taken over only from
    // this project's own Tina4 dev server. Anything else holding it is left
    // running and serve stops, rather than killing it. TAKEOVER-DEC-03: serve is
    // a dev run unless --production (or an explicit TINA4_DEBUG=false), and
    // --no-kill / TINA4_NO_TAKEOVER opts out of takeover entirely.
    if std::net::TcpListener::bind(("127.0.0.1", requested_port)).is_err() {
        let dev = !force_production && console::serve_is_dev();
        let no_takeover = console::takeover_opted_out();
        take_over_port_or_exit(requested_port, dev, no_takeover);
    }
    let port = requested_port;

    // A manifest that declares a version (pyproject/composer/package.json) shows
    // it after the language; projects without one read exactly as before.
    let version_suffix = info
        .version
        .as_deref()
        .map(|v| format!(" (v{})", v))
        .unwrap_or_default();
    println!(
        "{} Detected {} project{}",
        icon_ok().green(),
        info.language.cyan(),
        version_suffix.dimmed()
    );

    apply_serve_mode_flags(force_dev, force_production, &info);

    // Compile SCSS
    let scss_dir = "src/scss";
    let css_dir = "src/public/css";
    if std::path::Path::new(scss_dir).exists() {
        scss::compile_dir(scss_dir, css_dir, false);
    }

    // Start language server (auto-detects production server internally)
    let cli = info.cli_name();
    println!(
        "{} Starting {} on {}:{}",
        icon_play().green(),
        cli.cyan(),
        host.yellow(),
        port.to_string().yellow()
    );

    // Spawn the first language server.
    let initial_child = match start_language_server(&info, port, host) {
        Some(c) => c,
        None => {
            // The spawn error itself is printed by start_language_server. This
            // message alone used to be the ENTIRE output on failure, which is
            // how a missing `uv` in a container looked identical to a missing
            // interpreter, a bad entry point, or a permissions problem. Never
            // report a failure without the reason.
            eprintln!(
                "{} Failed to start the {} server. See the error above.",
                icon_fail().red(),
                info.language.cyan()
            );
            std::process::exit(1);
        }
    };

    // ── Child supervision ──────────────────────────────────────────
    // The CLI owns the language dev server as a child process. File
    // changes do NOT respawn it: the watcher POSTs /__dev/api/reload and
    // the framework re-imports changed modules in-process (see
    // watcher.rs), so the server stays up and dashboard/WebSocket
    // connections survive. The CLI's only job here is supervision --
    // block until the child exits on its own and surface the status --
    // plus clean shutdown of the whole child tree on a signal (below).
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    let mut current_child = initial_child;

    // Track the current child's pid (== its process-group id, set via setpgid)
    // so the shutdown handler can tear down the WHOLE dev-server tree (npx -> tsx
    // -> node, uv -> python, bundle -> ruby). The child sits in its own process
    // group, so a signal sent to this CLI never propagates to it — without an
    // explicit group kill the tree is orphaned every time `serve` is stopped.
    // The ctrlc "termination" feature makes this fire for SIGINT (Ctrl-C),
    // SIGTERM (`kill`, supervisor stop) and SIGHUP (terminal closed) — the three
    // ways a dev server actually dies. SIGKILL stays uncatchable; nothing can
    // reap on -9, so the OS reparents the group to init in that one case.
    let current_pid = Arc::new(std::sync::atomic::AtomicI32::new(current_child.id() as i32));
    {
        let cp = Arc::clone(&current_pid);
        let _ = ctrlc::set_handler(move || {
            let pid = cp.load(Ordering::SeqCst);
            if pid > 0 {
                terminate_group(pid as u32);
            }
            std::process::exit(130);
        });
    }

    // Give the server a moment to bind, then open AT MOST ONE tab.
    //
    // `cli_opens_browser` was decided at the top of this function by
    // should_open_browser (ADR-0070): development only, and vetoed by
    // --no-browser, a truthy TINA4_NO_BROWSER (process env or .env), or CI.
    //
    // This used to open two tabs every time: the app, then /__dev 400ms later.
    // The dashboard URL is printed instead, one click away in the terminal.
    std::thread::sleep(std::time::Duration::from_secs(2));
    let url = format!("http://localhost:{}", port);
    if cli_opens_browser {
        console::open_browser(&url);
        println!("{} Browser opened: {}", icon_ok().green(), url.cyan());
    } else {
        println!("{} Server ready: {}", icon_ok().green(), url.cyan());
    }
    if mode == ServeMode::Development && !frontend_only {
        println!(
            "{} Dashboard:      {}",
            icon_ok().green(),
            format!("{}/__dev", url).cyan()
        );
    }

    // File watcher — the Rust CLI owns all file watching. On change it:
    //   1. Compiles SCSS (if src/scss/ exists)
    //   2. POSTs /__dev/api/reload so the framework hot-reloads in-process
    //      (code re-imports, assets refresh) -- the server is NOT restarted
    //   3. The framework then pushes a reload to the browser via its
    //      WebSocket / mtime endpoint
    // Production runs NO watchers. File/SCSS watching burns CPU, contends with
    // the single server process (measurably throttling throughput), and there is
    // nothing to hot-reload in production. SCSS was already compiled once above.
    // The CLI stays only to supervise the child server + clean-shutdown its tree.
    if force_production {
        println!(
            "{} Production mode — file watching + hot-reload disabled; press Ctrl+C to stop",
            icon_play().green()
        );
    } else {
        match info.language.as_str() {
            "tina4js" => println!(
                "{} esbuild dev server (live-reload) active — press Ctrl+C to stop",
                icon_eye().green()
            ),
            _ => println!(
                "{} File watcher active (changes hot-reload in-process) — press Ctrl+C to stop",
                icon_eye().green()
            ),
        }

        // SCSS compile-on-save in a background thread (dev only)
        if std::path::Path::new(scss_dir).exists() {
            let scss_in = scss_dir.to_string();
            let css_out = css_dir.to_string();
            std::thread::spawn(move || {
                watcher::watch_scss(&scss_in, &css_out, false);
            });
        }

        // File change watcher — gets a shared atomic flag it can set on
        // code-file changes. Main polls the flag below. (dev only)
        if info.language != "tina4js" {
            let reload_port = port;
            std::thread::spawn(move || {
                watcher::watch_and_reload(reload_port);
            });
        }
    }

    // ── Respawn loop ───────────────────────────────────────────────
    // Supervision: the CLI owns the child dev server and blocks here until it
    // exits. File changes hot-reload in-process (the watcher POSTs
    // /__dev/api/reload — see watcher.rs), so there is nothing to respawn; this
    // loop only detects the child exiting on its own and surfaces the status.
    // Clean shutdown on Ctrl-C / SIGTERM / SIGHUP is the ctrlc handler above,
    // which group-kills the whole child tree via current_pid.
    loop {
        match current_child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(status)) => {
                let code = status.code().unwrap_or(-1);
                eprintln!(
                    "\n{} Server process exited with code {}. Check logs/error.log or your PHP/Python error log for details.",
                    icon_fail().red(),
                    code
                );
                std::process::exit(code);
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(250)),
            Err(e) => {
                eprintln!("\n{} Server process error: {}", icon_fail().red(), e);
                std::process::exit(1);
            }
        }
    }
}


/// Free a busy port for `tina4 serve`, or say why not and exit. `dev` and
/// `no_takeover` carry the TAKEOVER-DEC-03 gate resolved by the caller.
fn take_over_port_or_exit(port: u16, dev: bool, no_takeover: bool) {
    println!(
        "{} Port {} in use — checking whether it is this project's dev server...",
        icon_warn().yellow(),
        port.to_string().cyan()
    );
    match console::take_over_port(port, std::path::Path::new("."), dev, no_takeover) {
        console::Takeover::Reclaimed(pids) => println!(
            "{} Port {} freed (stopped Tina4 dev server, PID {})",
            icon_ok().green(),
            port.to_string().cyan(),
            join_pids(&pids)
        ),
        console::Takeover::Foreign(pids) => {
            eprintln!(
                "{} Port {} is held by PID {}, which is not this project's Tina4 dev server — it was left running.\n  Stop it yourself, or pick another port: tina4 serve --port <port>",
                icon_fail().red(),
                port,
                join_pids(&pids)
            );
            std::process::exit(1);
        }
        console::Takeover::RefusedOptout => {
            eprintln!(
                "{} Port {} is in use and takeover is opted out (--no-kill / TINA4_NO_TAKEOVER) — the holder was left running.\n  Stop it yourself, or pick another port: tina4 serve --port <port>",
                icon_fail().red(),
                port
            );
            std::process::exit(1);
        }
        console::Takeover::RefusedProduction => {
            eprintln!(
                "{} Port {} is in use; takeover is disabled outside dev mode (a production bind never reclaims a port) — the holder was left running.\n  Stop it yourself, or pick another port: tina4 serve --port <port>",
                icon_fail().red(),
                port
            );
            std::process::exit(1);
        }
        console::Takeover::Failed => {
            eprintln!(
                "{} Could not free port {} — process may require manual termination",
                icon_fail().red(),
                port
            );
            std::process::exit(1);
        }
    }
}

fn join_pids(pids: &[u32]) -> String {
    pids.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ")
}

/// Read a variable's raw value from the given `.env` file, surrounding quotes
/// removed. `None` when the file or the key is missing.
fn read_dotenv_value_from<P: AsRef<std::path::Path>>(path: P, key: &str) -> Option<String> {
    let contents = std::fs::read_to_string(path).ok()?;
    for line in env_config::strip_utf8_bom(&contents).lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                // Left on the old expression deliberately. Switching it to
                // env_config::unquote_env_value would change what a MALFORMED
                // value means (`true'` would stop counting as true), and no
                // report covers that.
                return Some(v.trim().trim_matches('"').trim_matches('\'').to_string());
            }
        }
    }
    None
}

/// Read a boolean-valued variable from the given `.env` file, with the
/// ADR-0070 truthy set. False when the file or the key is missing.
fn read_dotenv_bool_from<P: AsRef<std::path::Path>>(path: P, key: &str) -> bool {
    read_dotenv_value_from(path, key).is_some_and(|v| env_truthy(&v))
}

// ── Browser-open gate (tina4: ADR-0070) ──────────────────────────

/// The one truthy set for a boolean switch: `true`, `1`, `yes`, `on`, any
/// case, surrounding whitespace ignored. Everything else, including an empty
/// value, is false.
fn env_truthy(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "true" | "1" | "yes" | "on"
    )
}

/// The variables that mark a CI run, in the order ADR-0070 lists them. The
/// union of what already shipped: tina4-php `App::CI_ENVIRONMENT_VARIABLES`
/// and tina4-ruby `Tina4::CI_ENV_VARS`. Pinned against the
/// `ci_env_vars` array in tina4-documentation
/// `plan/v3/fixtures/browser_open_contract.json` by a unit test.
const CI_ENV_VARS: [&str; 8] = [
    "CI",
    "CONTINUOUS_INTEGRATION",
    "GITHUB_ACTIONS",
    "GITLAB_CI",
    "BUILDKITE",
    "JENKINS_URL",
    "TF_BUILD",
    "TEAMCITY_VERSION",
];

/// The values that mean "not CI" (ADR-0070 `ci_not_set_values`), compared
/// trimmed and lower-cased. An empty value is not CI either.
const CI_NOT_SET_VALUES: [&str; 4] = ["false", "0", "no", "off"];

/// One CI variable's verdict: set to a value that, trimmed and lower-cased,
/// is non-empty and not in `CI_NOT_SET_VALUES`.
fn ci_marker_set(value: &str) -> bool {
    let v = value.trim().to_ascii_lowercase();
    !v.is_empty() && !CI_NOT_SET_VALUES.contains(&v.as_str())
}

/// What `tina4 serve` is running: the development server or a production one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ServeMode {
    Development,
    Production,
}

/// Decide the serve mode. `--production` wins over everything, then `--dev`.
/// A tina4-js project has no `TINA4_DEBUG` switch: without `--production` it
/// runs the esbuild dev server (tina4js dev), which is development. A backend project is in
/// development only when `TINA4_DEBUG` is truthy, the same switch the
/// framework reads to turn on the dev toolbar and `/__dev`.
fn resolve_serve_mode(
    lookup: impl Fn(&str) -> Option<String>,
    force_dev: bool,
    force_production: bool,
    frontend_only: bool,
) -> ServeMode {
    if force_production {
        return ServeMode::Production;
    }
    if force_dev || frontend_only {
        return ServeMode::Development;
    }
    if lookup("TINA4_DEBUG").is_some_and(|v| env_truthy(&v)) {
        ServeMode::Development
    } else {
        ServeMode::Production
    }
}

/// True when the process runs under CI: any variable in `CI_ENV_VARS` passes
/// `ci_marker_set`. `CI=true`, `CI=woodpecker`, `JENKINS_URL=http://...` and
/// `TF_BUILD=True` all count; `CI=`, `CI=false` and `CI=0` do not.
fn under_ci(lookup: &impl Fn(&str) -> Option<String>) -> bool {
    CI_ENV_VARS
        .iter()
        .any(|name| lookup(name).is_some_and(|v| ci_marker_set(&v)))
}

/// ADR-0070: open a browser only in development, never when
/// `TINA4_NO_BROWSER` is truthy, never with `--no-browser`, never under CI.
/// Every rule is a veto, so the order only matters for readability.
///
/// `lookup` resolves a variable the way `serve` does: the process
/// environment first, then the project's `.env`.
fn should_open_browser(
    lookup: impl Fn(&str) -> Option<String>,
    no_browser_flag: bool,
    mode: ServeMode,
) -> bool {
    if mode != ServeMode::Development || no_browser_flag {
        return false;
    }
    if lookup("TINA4_NO_BROWSER").is_some_and(|v| env_truthy(&v)) {
        return false;
    }
    !under_ci(&lookup)
}

/// The lookup `serve` uses: process environment first, then `./.env`, the
/// same precedence every framework's dotenv loader applies.
fn serve_env_lookup(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .or_else(|| read_dotenv_value_from(".env", key))
}

/// What `tina4 serve --production` installs for a language: `(name, command)`.
/// An empty command means the framework's own server already is the production
/// server and nothing is installed. `None` means the language has no production
/// step at all.
///
/// Ruby installs NOTHING (ADR-0067). tina4ruby serves HTTP itself and no longer
/// depends on Puma; Puma is used only when the APP lists it in its Gemfile, and
/// under `bundle exec` a gem installed with `gem install` but absent from the
/// lockfile cannot be loaded anyway - so `gem install puma` bought nothing but
/// a network fetch on every production start.
fn production_server_install(language: &str) -> Option<(&'static str, &'static str)> {
    match language {
        "python" => Some(("uvicorn", "uv add uvicorn")),
        "php" => Some(("opcache", "")),        // built-in
        "ruby" => Some(("tina4-server", "")), // built-in; Puma is opt-in via the Gemfile
        "nodejs" => Some(("cluster", "")),    // built-in
        "tina4js" => Some(("tina4js", "")), // tina4js build; no separate server to install
        _ => None,
    }
}

fn install_production_server(info: &detect::ProjectInfo) {
    let Some((name, install_cmd)) = production_server_install(info.language.as_str()) else {
        return;
    };
    let installed = install_cmd.is_empty() || (name == "uvicorn" && which::which("uvicorn").is_ok());

    if installed {
        println!("  {} {} already installed", icon_ok().green(), name.cyan());
        return;
    }

    println!(
        "  {} Installing {}...",
        icon_play().green(),
        name.cyan()
    );
    match console::shell_exec(install_cmd) {
        Ok(s) if s.success() => println!("  {} {} installed", icon_ok().green(), name.cyan()),
        _ => println!("  {} Failed to install {} — using dev server", icon_warn().yellow(), name),
    }
}

/// Put the child in its own process group on Unix,
/// so we can kill the entire group on restart (prevents EADDRINUSE).
#[cfg(unix)]
fn set_process_group(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::unix::process::CommandExt;
    // process_group, not a pre_exec setpgid: any pre_exec closure forces std's
    // fork path, which opens an AF_UNIX SOCK_SEQPACKET socketpair. iSH (iOS)
    // only emulates stream and datagram sockets, so every server spawn failed
    // there with EINVAL. process_group(0) does the same setpgid(0, 0) through
    // posix_spawn.
    cmd.process_group(0)
}

#[cfg(not(unix))]
fn set_process_group(cmd: &mut std::process::Command) -> &mut std::process::Command {
    cmd
}

/// Build the command that runs a tina4js project's dev server: `tina4js dev`,
/// which bundles and serves on esbuild (no Vite).
///
/// Drive the project's OWN tina4js CLI through `node` directly when present:
///   node node_modules/tina4js/bin/tina4.js dev
/// `node` is a real executable on every OS, so this launches on Windows too,
/// where `npx` is `npx.cmd` and Rust's `Command` cannot spawn a bare `.cmd`
/// shim -- the "program not found" that stopped `tina4 serve` on a tina4js
/// project. `tina4js dev` reads the port and host from the PORT / HOST env vars
/// the caller sets. Fall back to `npx tina4js dev` only when the local CLI is
/// absent (an un-installed project).
fn tina4js_serve_command(cli_entry: Option<&str>) -> (String, Vec<String>) {
    match cli_entry {
        Some(entry) => (
            console::resolve_cmd("node"),
            vec![entry.to_string(), "dev".into()],
        ),
        None => (
            console::resolve_cmd("npx"),
            vec!["tina4js".into(), "dev".into()],
        ),
    }
}

/// Terminate the dev server's entire process GROUP, not just the direct child.
///
/// The child is spawned as its own group leader (`set_process_group` →
/// `setpgid(0,0)`), so its process-group id equals its pid. `Child::kill()`
/// signals only that one pid — which for Node is the `npx` wrapper, leaving the
/// `tsx` and `node app.ts` grandchildren orphaned (reparented to init). That is
/// the leak that accumulated ~one dead `node app.ts` per serve shutdown
/// (Ctrl-C, `kill`, or a closed terminal). `killpg` reaps the whole
/// `npx -> tsx -> node` tree: SIGTERM for a graceful stop, then SIGKILL for
/// anything still alive after a short grace period.
#[cfg(unix)]
fn terminate_group(pid: u32) {
    let pgid = pid as i32;
    unsafe {
        libc::killpg(pgid, libc::SIGTERM);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    unsafe {
        libc::killpg(pgid, libc::SIGKILL);
    }
}

/// Windows has no process groups in the POSIX sense — kill the tree via taskkill.
#[cfg(not(unix))]
fn terminate_group(pid: u32) {
    let _ = std::process::Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .status();
}

fn start_language_server(
    info: &detect::ProjectInfo,
    port: u16,
    host: &str,
) -> Option<std::process::Child> {
    // TINA4_PORT / TINA4_HOST are what current frameworks read; bare PORT is
    // deprecated and warns when it is the only one set. PORT and HOST are still
    // passed for framework versions that predate the TINA4_ names.
    let port_s = port.to_string();

    let result = match info.language.as_str() {
        "python" => {
            // A .venv means "use THAT interpreter" -- it does NOT mean uv is
            // installed. The old code jumped straight to `uv run` whenever
            // .venv existed, so any environment holding a venv but no uv could
            // not start at all: spawn failed, this returned None, and the
            // caller printed a bare "Failed to start server" with no cause.
            // A production container is exactly that shape -- uv builds the
            // venv in the builder stage and is deliberately left out of the
            // slim runtime -- so `tina4 serve` could never boot a Python image.
            //
            // Run the venv's own interpreter directly. It needs no uv, and it
            // is the same interpreter `uv run` would have selected anyway.
            let venv_python = if cfg!(windows) {
                std::path::PathBuf::from(".venv").join("Scripts").join("python.exe")
            } else {
                std::path::PathBuf::from(".venv").join("bin").join("python")
            };
            if venv_python.exists() {
                let mut cmd = std::process::Command::new(&venv_python);
                cmd.args(["app.py", "--managed"])
                    .env("TINA4_PORT", &port_s).env("PORT", &port_s)
                    .env("TINA4_HOST", host).env("HOST", host)
                    .stdout(std::process::Stdio::inherit())
                    .stderr(std::process::Stdio::inherit());
                set_process_group(&mut cmd).spawn()
            } else if std::path::Path::new(".venv").exists() && which::which("uv").is_ok() {
                // A .venv with no interpreter inside it (a partial or foreign
                // layout). uv can still resolve it -- but only if uv is here.
                let mut cmd = std::process::Command::new("uv");
                cmd.args(["run", "python", "app.py", "--managed"])
                    .env("TINA4_PORT", &port_s).env("PORT", &port_s)
                    .env("TINA4_HOST", host).env("HOST", host)
                    .stdout(std::process::Stdio::inherit())
                    .stderr(std::process::Stdio::inherit());
                set_process_group(&mut cmd).spawn()
            } else {
                let mut cmd = std::process::Command::new(console::python_cmd());
                cmd.args(["app.py", "--managed"])
                    .env("TINA4_PORT", &port_s).env("PORT", &port_s)
                    .env("TINA4_HOST", host).env("HOST", host)
                    .stdout(std::process::Stdio::inherit())
                    .stderr(std::process::Stdio::inherit());
                set_process_group(&mut cmd).spawn()
            }
        }
        "php" => {
            // Check vendor/ exists before trying to serve
            if !std::path::Path::new("vendor").exists() {
                eprintln!(
                    "{} Dependencies not installed. Run: {}",
                    icon_fail().red(),
                    "composer install".cyan()
                );
                return None;
            }
            if php_launcher_missing() {
                report_php_launcher_missing();
                return None;
            }
            let (cmd_name, mut cmd_args) = resolve_cli(info);
            cmd_args.extend([
                "serve".into(),
                "--managed".into(),
                "--host".into(), host.into(),
                "--port".into(), port.to_string(),
            ]);
            let mut cmd = std::process::Command::new(&cmd_name);
            cmd.args(&cmd_args)
                .stdout(std::process::Stdio::inherit())
                .stderr(std::process::Stdio::inherit());
            set_process_group(&mut cmd).spawn()
        }
        "ruby" => {
            // Use bundle exec if Gemfile exists
            if std::path::Path::new("Gemfile").exists() {
                // Check that bundle has been installed
                if !std::path::Path::new("Gemfile.lock").exists() {
                    eprintln!(
                        "{} Dependencies not installed. Run: {}",
                        icon_fail().red(),
                        "bundle install".cyan()
                    );
                    return None;
                }
                // HELD BACK, deliberately. `ruby app.rb` brings Puma up
                // WITHOUT the framework's built-in routes, so a container
                // launched this way answers 404 on /health while the same image
                // serves 200 under `tina4ruby serve` -- PHP already goes through
                // its framework CLI for exactly that reason. Switching Ruby over
                // is the right shape AND the gem now accepts --managed, but the
                // supervised child still exits shortly after Puma binds, and
                // this code path is what every Ruby dev hits on `tina4 serve`,
                // not just containers. Shipping it would trade a container-only
                // fault for a broken local dev loop. Restore the tina4ruby form
                // once the parent/child lifecycle is understood.
                let mut cmd = std::process::Command::new(console::resolve_cmd("bundle"));
                cmd.args(["exec", "ruby", "app.rb", "--managed"])
                    .env("TINA4_PORT", &port_s).env("PORT", &port_s)
                    .env("TINA4_HOST", host).env("HOST", host)
                    .stdout(std::process::Stdio::inherit())
                    .stderr(std::process::Stdio::inherit());
                set_process_group(&mut cmd).spawn()
            } else {
                let mut cmd = std::process::Command::new(console::resolve_cmd("ruby"));
                cmd.args(["app.rb", "--managed"])
                    .env("TINA4_PORT", &port_s).env("PORT", &port_s)
                    .env("TINA4_HOST", host).env("HOST", host)
                    .stdout(std::process::Stdio::inherit())
                    .stderr(std::process::Stdio::inherit());
                set_process_group(&mut cmd).spawn()
            }
        }
        "nodejs" => {
            // Check node_modules/ exists before trying to serve
            if !std::path::Path::new("node_modules").exists() {
                eprintln!(
                    "{} Dependencies not installed. Run: {}",
                    icon_fail().red(),
                    "npm install".cyan()
                );
                return None;
            }
            // COMPILED OUTPUT FIRST. `npx tsx` is a development convenience: it
            // transpiles TypeScript at run time and costs a whole process tree
            // to do it. Measured in a production container it was five
            // processes (npm exec -> tsx -> node -> esbuild service) at ~455 MB
            // RSS, a 256m memory floor where the other three frameworks live on
            // 64m, and the slowest throughput of the four. And because
            // `npm ci --omit=dev` strips tsx, npx FETCHED it over the network at
            // container start -- a boot that fails outright when air-gapped.
            //
            // So: run dist/app.js when it exists, which is what a built image
            // ships. tsx stays as the DEV path, where transpile-on-save is the
            // point and the dev dependency is installed.
            let built = std::path::Path::new("dist/app.js");
            if built.exists() {
                let mut cmd = std::process::Command::new(console::resolve_cmd("node"));
                cmd.args(["dist/app.js", "--managed"])
                    .env("TINA4_PORT", &port_s).env("PORT", &port_s)
                    .env("TINA4_HOST", host).env("HOST", host)
                    .stdout(std::process::Stdio::inherit())
                    .stderr(std::process::Stdio::inherit());
                return set_process_group(&mut cmd).spawn().map_err(|e| {
                    eprintln!("  {} Could not spawn node on dist/app.js: {}", icon_fail().red(), e);
                    e
                }).ok();
            }
            let entry = if std::path::Path::new("app.ts").exists() { "app.ts" } else { "app.js" };
            let mut cmd = std::process::Command::new(console::resolve_cmd("npx"));
            cmd.args(["tsx", entry, "--managed"])
                .env("TINA4_PORT", &port_s).env("PORT", &port_s)
                .env("TINA4_HOST", host).env("HOST", host)
                .stdout(std::process::Stdio::inherit())
                .stderr(std::process::Stdio::inherit());
            set_process_group(&mut cmd).spawn()
        }
        "tina4js" => {
            // tina4js runs on the esbuild dev server (`tina4js dev`); no Vite.
            if !std::path::Path::new("node_modules").exists() {
                eprintln!(
                    "{} Dependencies not installed. Run: {}",
                    icon_fail().red(),
                    "npm install".cyan()
                );
                return None;
            }
            // Drive the project's OWN tina4js CLI through `node` (see
            // tina4js_serve_command): `node` spawns on Windows, where a bare
            // `npx.cmd`/shim does not. `tina4js dev` reads PORT / HOST from env.
            let cli_js = "node_modules/tina4js/bin/tina4.js";
            let entry = if std::path::Path::new(cli_js).exists() {
                Some(cli_js)
            } else {
                None
            };
            let (program, args) = tina4js_serve_command(entry);
            let mut cmd = std::process::Command::new(program);
            cmd.args(&args)
                .env("TINA4_PORT", &port_s)
                .env("PORT", &port_s)
                .env("TINA4_HOST", host)
                .env("HOST", host)
                .stdout(std::process::Stdio::inherit())
                .stderr(std::process::Stdio::inherit());
            set_process_group(&mut cmd).spawn()
        }
        _ => return None,
    };

    // Print WHY the spawn failed instead of throwing the error away. `.ok()`
    // discarded it, so a missing interpreter, a missing `uv`, a bad path and a
    // permissions error all surfaced as the same blank "Failed to start
    // server" -- unactionable, and it hid a real container bug.
    match result {
        Ok(child) => Some(child),
        Err(e) => {
            eprintln!(
                "  {} Could not spawn the {} server: {}",
                icon_fail().red(),
                info.language.cyan(),
                e
            );
            // A NotFound here means the interpreter did not resolve. On Windows
            // that is the #120/#127 shape: `which` missed it and the PATH walk
            // found nothing. Point at PATH rather than leaving a bare
            // "program not found" that reads like a code fault.
            if e.kind() == std::io::ErrorKind::NotFound {
                let interp = match info.language.as_str() {
                    "php" => "php",
                    "ruby" => "ruby",
                    "python" => "python",
                    "nodejs" | "tina4js" => "node",
                    _ => "the interpreter",
                };
                eprintln!(
                    "     {} is not on PATH for this process. Confirm `{}` resolves it from THIS directory, then retry.",
                    interp.cyan(),
                    if console::is_windows() { format!("where {interp}") } else { format!("command -v {interp}") }.cyan()
                );
            }
            None
        }
    }
}

// ── Delegate ─────────────────────────────────────────────────────

/// True when a php project has no launcher anywhere: no `vendor/bin/tina4php`,
/// no `bin/tina4php`, and no global `tina4php` on PATH. `resolve_cli` would
/// fall back to a bare `tina4php` there, and the spawn fails with
/// "program not found" (Windows) or "No such file or directory", which names
/// neither the missing file nor the fix. The `vendor/` check before this one
/// does not catch it: `vendor/` can exist without the bin proxy.
fn php_launcher_missing() -> bool {
    !std::path::Path::new(&console::php_vendor_bin("tina4php")).exists()
        && !std::path::Path::new("bin/tina4php").exists()
        && which::which("tina4php").is_err()
}

fn report_php_launcher_missing() {
    eprintln!(
        "{} {} is missing. Run: {}",
        icon_fail().red(),
        console::php_vendor_bin("tina4php").cyan(),
        "composer install".cyan()
    );
}

/// Resolve the language CLI command and arguments for the detected project,
/// with the program already resolved to a spawnable path.
///
/// Every launcher this picks is a `.cmd` / `.bat` shim on Windows: `npx.cmd`,
/// `bundle.bat`, the global `tina4ruby.bat` and `tina4nodejs.cmd`. Rust's
/// `Command` resolves a bare name by appending `.exe` only, so handing it
/// `"npx"` failed every delegated command on a Node project with "program not
/// found" (`tina4 routes`, `tina4 test`, `tina4 --help`'s manifest query, the
/// PHP serve path). `console::resolve_cmd` finds the shim through PATHEXT and
/// returns its full path, which `Command` does spawn. On POSIX it changes
/// nothing a shell would not also have found.
pub(crate) fn resolve_cli(info: &detect::ProjectInfo) -> (String, Vec<String>) {
    let (program, args) = framework_cli(info);
    (console::resolve_cmd(&program), args)
}

/// The launcher [`resolve_cli`] resolves: program name (possibly bare) and its
/// leading arguments. PHP needs special handling: `php vendor/bin/tina4php`
/// instead of bare `tina4php`.
fn framework_cli(info: &detect::ProjectInfo) -> (String, Vec<String>) {
    match info.language.as_str() {
        "php" => {
            let vendor_path = console::php_vendor_bin("tina4php");
            let cli_path = if std::path::Path::new(&vendor_path).exists() {
                vendor_path
            } else if std::path::Path::new("bin/tina4php").exists() {
                "bin/tina4php".to_string()
            } else {
                // Fallback: try global tina4php
                return ("tina4php".into(), vec![]);
            };
            // Resolve `php` to its full path (which::which) like node does, so
            // `tina4 serve` finds it on Windows and inside a git worktree where a
            // bare `Command::new("php")` does not (#120). Falls back to bare
            // "php" when it is not on PATH, so POSIX behaviour is unchanged.
            (console::resolve_cmd("php"), vec![cli_path])
        }
        "python" => {
            // uv projects: run via 'uv run tina4python' so the venv CLI is found
            if (std::path::Path::new("uv.lock").exists() || std::path::Path::new("pyproject.toml").exists())
                && which::which("uv").is_ok() {
                    return ("uv".into(), vec!["run".into(), "tina4python".into()]);
                }
            // Fallback: try global tina4python or .venv/Scripts
            let venv_cli = if cfg!(windows) { ".venv/Scripts/tina4python.exe" } else { ".venv/bin/tina4python" };
            if std::path::Path::new(venv_cli).exists() {
                (venv_cli.into(), vec![])
            } else {
                ("tina4python".into(), vec![])
            }
        }
        "ruby" => {
            // bundler projects: run via 'bundle exec tina4ruby'
            if std::path::Path::new("Gemfile.lock").exists()
                && which::which("bundle").is_ok() {
                    return ("bundle".into(), vec!["exec".into(), "tina4ruby".into()]);
                }
            ("tina4ruby".into(), vec![])
        }
        "nodejs" => {
            // npm projects: run via 'npx tina4nodejs'
            if std::path::Path::new("node_modules").exists()
                && which::which("npx").is_ok() {
                    return ("npx".into(), vec!["tina4nodejs".into()]);
                }
            ("tina4nodejs".into(), vec![])
        }
        "tina4js" => {
            // A tina4js (frontend) project owns its generators through the
            // `tina4js` bin, run via `npx tina4js generate page|component`.
            // `cli_name()` returns "esbuild" — that is the BUILD tool, which has no
            // `generate` subcommand and is not spawnable as a bare program on
            // Windows. Delegating `generate`/`lint`/etc. must
            // target `tina4js`, or `tina4 generate page X` tries to run
            // `esbuild generate page X` and dies with "No such file or directory".
            if std::path::Path::new("node_modules").exists()
                && which::which("npx").is_ok() {
                    return ("npx".into(), vec!["tina4js".into()]);
                }
            ("tina4js".into(), vec![])
        }
        _ => (info.cli_name().into(), vec![]),
    }
}

/// Environment a delegated framework command needs to run project code.
///
/// The project root must be importable so a command that LOADS the app's own
/// files works. `tina4 routes` (and `test`, and anything that discovers
/// `src/routes/`) imports the generated route files, and those do
/// `from src.orm.Foo import Foo`. Python only puts the SCRIPT's directory on
/// `sys.path`, not the working directory, so under `uv run tina4python routes`
/// the interpreter cannot see `src` and every route file fails to load with
/// "No module named 'src'" — the router then lists only the framework's
/// built-in routes. Putting the project root on `PYTHONPATH` makes `src` a
/// top-level package again, exactly as the server does when it boots the app.
///
/// Scoped to Python: the "No module named 'src'" failure is Python's import
/// model. PHP autoloads through composer, Ruby/Node resolve project modules
/// through their own loaders, so they need no equivalent here.
fn apply_delegate_env(command: &mut std::process::Command, info: &detect::ProjectInfo) {
    if info.language != "python" {
        return;
    }
    let root = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(_) => return,
    };
    let root = root.as_os_str();
    let combined = match std::env::var_os("PYTHONPATH") {
        Some(existing) if !existing.is_empty() => {
            let mut merged = std::ffi::OsString::from(root);
            // The project root FIRST so its `src` wins over any collision.
            merged.push(if console::is_windows() { ";" } else { ":" });
            merged.push(existing);
            merged
        }
        _ => std::ffi::OsString::from(root),
    };
    command.env("PYTHONPATH", combined);
}

fn delegate_command(args: Vec<String>) {
    match detect::detect_language() {
        Some(info) => {
            // For PHP, check vendor/ exists
            if info.language == "php" && !std::path::Path::new("vendor").exists() {
                eprintln!(
                    "{} Dependencies not installed. Run: {}",
                    icon_fail().red(),
                    "composer install".cyan()
                );
                std::process::exit(1);
            }
            if info.language == "php" && php_launcher_missing() {
                report_php_launcher_missing();
                std::process::exit(1);
            }

            let (cmd, mut cmd_args) = resolve_cli(&info);
            cmd_args.extend(args);

            let mut command = std::process::Command::new(&cmd);
            command.args(&cmd_args);
            apply_delegate_env(&mut command, &info);

            match command.status() {
                Ok(s) if !s.success() => std::process::exit(s.code().unwrap_or(1)),
                Err(e) => {
                    eprintln!("{} Failed to run {} {}: {}", icon_fail().red(), cmd, cmd_args.join(" "), e);
                    std::process::exit(1);
                }
                _ => {}
            }
        }
        None => {
            eprintln!(
                "{} No Tina4 project detected in current directory",
                icon_fail().red()
            );
            std::process::exit(1);
        }
    }
}

// ── Update ───────────────────────────────────────────────────────

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "tina4stack/tina4";
const BOOK_REPO: &str = "tina4stack/tina4-book";

fn handle_docs() {
    let info = match detect::detect_language() {
        Some(i) => i,
        None => {
            eprintln!(
                "{} No Tina4 project detected. Run {} in a Tina4 project directory.",
                icon_fail().red(),
                "tina4 docs".cyan()
            );
            std::process::exit(1);
        }
    };

    let book_dir = match info.language.as_str() {
        "python" => "book-1-python",
        "php" => "book-2-php",
        "ruby" => "book-3-ruby",
        "nodejs" => "book-4-nodejs",
        "tina4js" => "book-5-javascript",
        _ => {
            eprintln!("{} Unsupported language: {}", icon_fail().red(), info.language);
            return;
        }
    };

    let dest = std::path::Path::new(".tina4-docs");
    if dest.exists() {
        // Remove old docs and re-download
        std::fs::remove_dir_all(dest).ok();
    }

    let zip_url = format!(
        "https://github.com/{}/archive/refs/heads/main.zip",
        BOOK_REPO
    );
    let zip_path = std::path::PathBuf::from(".tina4-docs.zip");

    println!(
        "{} Downloading {} documentation...",
        icon_play().green(),
        info.language.cyan()
    );

    if let Some(failure) = download_file_classified(&zip_url, &zip_path).into_failure() {
        eprintln!(
            "{} {}",
            icon_fail().red(),
            report_single_download_failure(
                &zip_path,
                &failure,
                &zip_url,
                &format!("the {} documentation", info.language),
            )
        );
        std::process::exit(1);
    }

    // Extract to temp dir
    let tmp_dir = std::path::Path::new(".tina4-docs-tmp");
    if tmp_dir.exists() {
        std::fs::remove_dir_all(tmp_dir).ok();
    }

    let extracted = if console::is_windows() {
        std::process::Command::new("powershell")
            .args([
                "-NoProfile", "-Command",
                &format!("Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
                    zip_path.display(), tmp_dir.display()),
            ])
            .status()
    } else {
        std::process::Command::new("unzip")
            .args(["-qo", &zip_path.to_string_lossy(), "-d", &tmp_dir.to_string_lossy()])
            .status()
    };

    if !matches!(extracted, Ok(s) if s.success()) {
        eprintln!("{} Failed to extract archive", icon_fail().red());
        std::fs::remove_file(&zip_path).ok();
        std::fs::remove_dir_all(tmp_dir).ok();
        return;
    }

    // Copy just the relevant book's chapters to .tina4-docs/
    let chapters_src = tmp_dir.join("tina4-book-main").join(book_dir).join("chapters");
    if chapters_src.exists() {
        std::fs::create_dir_all(dest).ok();
        if let Ok(entries) = std::fs::read_dir(&chapters_src) {
            for entry in entries.flatten() {
                let src_path = entry.path();
                let dest_path = dest.join(entry.file_name());
                std::fs::copy(&src_path, &dest_path).ok();
            }
        }
    } else {
        eprintln!("{} Book chapters not found for {}", icon_warn().yellow(), info.language);
    }

    // Clean up
    std::fs::remove_file(&zip_path).ok();
    std::fs::remove_dir_all(tmp_dir).ok();

    // Count files
    let count = std::fs::read_dir(dest)
        .map(|entries| entries.count())
        .unwrap_or(0);

    println!(
        "{} {} docs downloaded to {} ({} chapters)",
        icon_ok().green(),
        info.language.cyan(),
        ".tina4-docs/".cyan(),
        count.to_string().cyan()
    );
    println!(
        "  {} Available in dev overlay at {}",
        icon_info().blue(),
        "/__dev → Docs".cyan()
    );
}

fn handle_books() {
    let dest = std::path::Path::new("tina4-book");

    if dest.exists() {
        eprintln!(
            "{} A {} directory already exists. Remove it first if you want a fresh copy.",
            icon_warn().yellow(),
            "tina4-book/".cyan()
        );
        return;
    }

    let zip_url = format!(
        "https://github.com/{}/archive/refs/heads/main.zip",
        BOOK_REPO
    );
    let zip_path = std::path::PathBuf::from("tina4-book.zip");

    println!(
        "{} Downloading Tina4 book...",
        icon_play().green()
    );

    if let Some(failure) = download_file_classified(&zip_url, &zip_path).into_failure() {
        eprintln!(
            "{} {}",
            icon_fail().red(),
            report_single_download_failure(&zip_path, &failure, &zip_url, "the Tina4 book")
        );
        std::process::exit(1);
    }

    // Extract the zip
    println!("{} Extracting...", icon_play().green());

    let extracted = if console::is_windows() {
        std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Expand-Archive -Path '{}' -DestinationPath '.' -Force",
                    zip_path.display()
                ),
            ])
            .status()
    } else {
        std::process::Command::new("unzip")
            .args(["-qo", &zip_path.to_string_lossy(), "-d", "."])
            .status()
    };

    if !matches!(extracted, Ok(s) if s.success()) {
        eprintln!("{} Failed to extract archive", icon_fail().red());
        std::fs::remove_file(&zip_path).ok();
        return;
    }

    // Rename extracted folder to tina4-book/
    let extracted_dir = std::path::Path::new("tina4-book-main");
    if extracted_dir.exists() && std::fs::rename(extracted_dir, dest).is_err() {
        eprintln!(
            "{} Could not rename {} to {}",
            icon_fail().red(),
            "tina4-book-main".dimmed(),
            "tina4-book/".cyan()
        );
    }

    // Clean up zip
    std::fs::remove_file(&zip_path).ok();

    println!(
        "{} Tina4 book downloaded to {}",
        icon_ok().green(),
        "tina4-book/".cyan()
    );
}

fn handle_update() {
    println!("{} Checking for updates...", icon_play().green());

    // Step 1: Check for and clean up old v2 CLI binaries
    clean_v2_binaries();

    // Step 2: Get latest version from GitHub API
    let latest_tag = match get_latest_version() {
        Some(tag) => tag,
        None => {
            eprintln!(
                "{} Could not check latest version. Download manually from:\n  https://github.com/{}/releases",
                icon_warn().yellow(), REPO
            );
            return;
        }
    };

    let latest_ver = latest_tag.trim_start_matches('v');
    println!(
        "  {} Current: {}  Latest: {}",
        icon_info().blue(),
        CURRENT_VERSION.cyan(),
        latest_ver.cyan()
    );

    if latest_ver == CURRENT_VERSION {
        println!("{} CLI already up to date", icon_ok().green());
        refresh_installed_skills();
        // Still check for framework package updates even if CLI is current
        update_framework_package();
        return;
    }

    // Refuse a downgrade. `get_latest_version` trusts GitHub's "latest" release,
    // but a tampered API response (or a yanked latest) must never be able to roll
    // a user BACK to an older, potentially vulnerable build. Self-update only ever
    // moves forward; equality is handled above.
    if version_is_older(latest_ver, CURRENT_VERSION) {
        println!(
            "{} Installed {} is newer than the latest published {} — not downgrading the CLI.",
            icon_ok().green(),
            CURRENT_VERSION.cyan(),
            latest_ver.cyan()
        );
        refresh_installed_skills();
        update_framework_package();
        return;
    }

    // Step 3: Download and replace binary — try multiple name variants
    let candidates = get_binary_name_candidates();

    let current_exe = match console::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{} Cannot determine current executable path: {}", icon_fail().red(), e);
            return;
        }
    };

    let tmp_path = current_exe.with_extension("tmp");

    // Everything below writes into the directory holding the binary: the
    // download lands beside it and the replace renames over it. Find that out
    // now rather than after a 9MB transfer. install.sh already makes exactly
    // this decision before it installs -- `[ -w "$INSTALL_DIR" ]`, then say so
    // and elevate -- and the default install directory is /usr/local/bin, which
    // is root-owned, so `tina4 update` as a normal user could never finish.
    let install_dir = current_exe
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .to_path_buf();
    if !can_create_file_in(&install_dir) {
        eprintln!(
            "{} {}",
            icon_fail().red(),
            unwritable_install_dir_message(&install_dir)
        );
        std::process::exit(1);
    }

    let downloaded = download_first_candidate(&candidates, |name| {
        let url = format!(
            "https://github.com/{}/releases/download/{}/{}",
            REPO, latest_tag, name
        );
        println!("{} Trying {} ...", icon_play().green(), name.cyan());
        download_file_classified(&url, &tmp_path)
    });

    let asset_name = match downloaded {
        Ok(name) => name,
        Err(failure) => {
            eprintln!(
                "{} {}",
                icon_fail().red(),
                report_failed_download(&tmp_path, &failure, &candidates, &latest_tag)
            );
            // A failed update must be visible to whatever ran it.
            std::process::exit(1);
        }
    };

    // Verify the downloaded binary against the release's SHA256SUMS before we
    // trust it enough to overwrite the running CLI. SHA256SUMS is regenerated
    // over the SIGNED bytes at publish time (scripts/sign-release.*), so it is
    // the same integrity anchor install.sh/.ps1 verify. Fail closed: a missing
    // or mismatched checksum aborts the update rather than installing unverified
    // bytes.
    if let Err(message) = verify_downloaded_binary(&tmp_path, &asset_name, &latest_tag) {
        std::fs::remove_file(&tmp_path).ok();
        eprintln!("{} {}", icon_fail().red(), message);
        std::process::exit(1);
    }

    // Replace current binary
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(&tmp_path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&tmp_path, perms).ok();
        }
    }

    let backup_path = current_exe.with_extension("old");
    // On Windows, can't replace running exe directly — rename current first
    if std::fs::rename(&current_exe, &backup_path).is_err() {
        // Try copy instead
        if std::fs::copy(&current_exe, &backup_path).is_err() {
            eprintln!("{} Cannot backup current binary", icon_fail().red());
            std::fs::remove_file(&tmp_path).ok();
            return;
        }
    }

    if std::fs::rename(&tmp_path, &current_exe).is_err() {
        if std::fs::copy(&tmp_path, &current_exe).is_err() {
            eprintln!("{} Cannot replace binary — restoring backup", icon_fail().red());
            std::fs::rename(&backup_path, &current_exe).ok();
            std::fs::remove_file(&tmp_path).ok();
            return;
        }
        std::fs::remove_file(&tmp_path).ok();
    }

    // Clean up backup
    std::fs::remove_file(&backup_path).ok();

    println!(
        "{} Updated tina4 CLI {} → {}",
        icon_ok().green(),
        CURRENT_VERSION.dimmed(),
        latest_ver.cyan()
    );

    refresh_installed_skills();

    // Also update the framework package in the current project
    update_framework_package();
}

/// True when dotted-numeric version `candidate` is strictly older than `base`.
/// Compares the numeric MAJOR.MINOR.PATCH components; any pre-release suffix
/// (after `-`) is ignored for ordering, which is all the downgrade guard needs.
/// A component that does not parse is treated as 0.
fn version_is_older(candidate: &str, base: &str) -> bool {
    fn parts(v: &str) -> Vec<u64> {
        v.split('-')
            .next()
            .unwrap_or(v)
            .split('.')
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect()
    }
    let (a, b) = (parts(candidate), parts(base));
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x < y;
        }
    }
    false
}

/// Verify a just-downloaded binary against the release's SHA256SUMS. Returns
/// Ok(()) when the file's SHA-256 matches its entry, or Err(message) explaining
/// why the update must not proceed. Fail closed: a missing SHA256SUMS, a missing
/// entry, or a mismatch all return Err.
fn verify_downloaded_binary(
    binary: &std::path::Path,
    asset_name: &str,
    tag: &str,
) -> Result<(), String> {
    let url = format!(
        "https://github.com/{}/releases/download/{}/SHA256SUMS",
        REPO, tag
    );
    let sums_path = binary.with_extension("sha256sums");
    if download_file_classified(&url, &sums_path) != DownloadOutcome::Ok {
        return Err(format!(
            "Could not download SHA256SUMS for {} — refusing to install an unverified binary.",
            tag
        ));
    }
    let sums = std::fs::read_to_string(&sums_path);
    std::fs::remove_file(&sums_path).ok();
    let sums = sums.map_err(|e| format!("Could not read SHA256SUMS: {}", e))?;

    verify_binary_checksum(binary, asset_name, &sums)?;
    println!("{} Checksum verified (sha256).", icon_ok().green());
    Ok(())
}

fn verify_binary_checksum(binary: &std::path::Path, asset_name: &str, sums: &str) -> Result<(), String> {
    let expected = sha256sums_lookup(sums, asset_name).ok_or_else(|| {
        format!(
            "{} has no unique valid entry in SHA256SUMS — refusing to install.",
            asset_name
        )
    })?;
    let actual = sha256_of_file(binary)
        .ok_or_else(|| "No SHA-256 tool available to verify the download.".to_string())?;
    if actual != expected {
        return Err(format!(
            "Checksum mismatch for {} — refusing to install.\n  expected: {}\n  actual:   {}",
            asset_name, expected, actual
        ));
    }
    Ok(())
}

/// Find the lowercase hex digest for `asset_name` in `sha256sum`-format text
/// ("<hash>  <name>", the name optionally prefixed with `*` for binary mode).
fn sha256sums_lookup(sums: &str, asset_name: &str) -> Option<String> {
    let mut matches = sums.lines().filter_map(|line| {
        let mut fields = line.split_whitespace();
        let hash = fields.next()?;
        let name = fields.next()?;
        let name = name.strip_prefix('*').unwrap_or(name);
        (name == asset_name).then_some((hash, fields.next().is_none()))
    });
    let (hash, exact) = matches.next()?;
    if matches.next().is_some() || !exact || hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(hash.to_ascii_lowercase())
}

/// SHA-256 of a file via the platform tool (no crypto dependency — the same
/// approach install.sh uses). Returns the lowercase hex digest, or None when no
/// tool is available or the output cannot be parsed.
fn sha256_of_file(path: &std::path::Path) -> Option<String> {
    let p = path.to_string_lossy().to_string();
    if console::is_windows() {
        // Resolve the interpreter path (not a bare "powershell") so it still runs
        // on a box whose PATH has lost System32\WindowsPowerShell\v1.0.
        let out = std::process::Command::new(setup::windows_powershell())
            .args([
                "-NoProfile",
                "-Command",
                "(Get-FileHash -Algorithm SHA256 -LiteralPath $env:TINA4_VERIFY_FILE).Hash",
            ])
            .env("TINA4_VERIFY_FILE", path)
            .output()
            .ok()?;
        if !out.status.success() { return None; }
        let s: String = String::from_utf8_lossy(&out.stdout)
            .trim()
            .to_lowercase();
        return (s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())).then_some(s);
    }
    for args in [vec![p.as_str()], vec!["-a", "256", p.as_str()]] {
        let cmd = if args.len() == 1 { "sha256sum" } else { "shasum" };
        if let Ok(out) = std::process::Command::new(cmd).args(&args).output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout);
                if let Some(first) = s.split_whitespace().next() {
                    if first.len() == 64 && first.chars().all(|c| c.is_ascii_hexdigit()) {
                        return Some(first.to_lowercase());
                    }
                }
            }
        }
    }
    None
}

const TINA4_SKILL_NAMES: &[&str] = &[
    "tina4-developer",
    "tina4-developer-python",
    "tina4-developer-php",
    "tina4-developer-ruby",
    "tina4-developer-nodejs",
    "tina4-js",
    "tina4-maintainer",
];

/// Return every AI target that already contains a Tina4 skill. This makes an
/// update additive only for the developer's existing tool choices.
fn installed_skills_targets(home: &std::path::Path) -> Vec<&'static str> {
    let has_tina4_skill = |dir: &std::path::Path| {
        TINA4_SKILL_NAMES
            .iter()
            .any(|skill| dir.join(skill).join("SKILL.md").is_file())
    };
    // One entry per distinct directory: ~/.agents/skills is reported as `codex`
    // (DeepSeek reads the same directory, so refreshing it serves both).
    skills::distinct_destinations(home)
        .into_iter()
        .filter_map(|(target, dir)| has_tina4_skill(&dir).then_some(target))
        .collect()
}

/// Keep every installed Tina4 AI target current when the client is updated.
/// We only refresh locations that already contain a Tina4 skill, so an update
/// never enables a coding tool the developer did not choose.
fn refresh_installed_skills() {
    let home = match std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        Some(home) => std::path::PathBuf::from(home),
        None => return,
    };
    let targets = installed_skills_targets(&home);
    if targets.is_empty() {
        return;
    }

    let target = if targets.len() == skills::distinct_destinations(&home).len() {
        "all"
    } else if targets.len() == 1 {
        targets[0]
    } else {
        // Some but not all: refresh each present target so we never enable a
        // tool the developer did not choose.
        for t in &targets {
            println!("{} Refreshing Tina4 AI skills for {}...", icon_play().green(), t);
            if !setup::install_skills(t) {
                eprintln!("{} Tina4 skills refresh failed for {}; the client update is still complete.", icon_warn().yellow(), t);
            }
        }
        return;
    };

    println!("{} Refreshing Tina4 AI skills for {}...", icon_play().green(), target);
    if !setup::install_skills(target) {
        eprintln!("{} Tina4 skills refresh failed; the client update is still complete.", icon_warn().yellow());
    }
}

/// Ask the user if they want to update the framework package too.
fn update_framework_package() {
    use std::io::Write;

    let info = match detect::detect_language() {
        Some(i) => i,
        None => return, // Not in a project directory — skip
    };

    let lang = info.language.as_str();

    let pkg: &str = match lang {
        "python" => "tina4-python",
        "php" => "tina4stack/tina4php",
        "ruby" => "tina4ruby",
        "nodejs" => "tina4-nodejs",
        _ => return,
    };

    println!();
    print!(
        "  Also update {} framework package? [Y/n]: ",
        pkg.cyan()
    );
    std::io::stdout().flush().ok();

    let mut input = String::new();
    let should_update = match std::io::stdin().read_line(&mut input) {
        Ok(0) | Err(_) => false,
        _ => {
            let trimmed = input.trim().to_lowercase();
            trimmed.is_empty() || trimmed == "y" || trimmed == "yes"
        }
    };

    if !should_update {
        let hint = match lang {
            "python" if console::is_ish() => ".venv/bin/python -m pip install --upgrade tina4-python".to_string(),
            "python" => "uv lock --upgrade-package tina4-python && uv sync".to_string(),
            "php" => "composer update tina4stack/tina4php".to_string(),
            "ruby" => "bundle update tina4ruby".to_string(),
            "nodejs" => "npm update tina4-nodejs".to_string(),
            _ => return,
        };
        println!("  Skipped. To update later: {}", hint);
        return;
    }

    println!(
        "{} Updating {}...",
        icon_play().green(),
        pkg.cyan()
    );

    let success = run_framework_update(lang);

    if success {
        println!("{} {} updated", icon_ok().green(), pkg.cyan());
    } else {
        eprintln!(
            "{} Framework update failed. Check the output above for details.",
            icon_warn().yellow(),
        );
    }
}

/// Run the per-language framework-package update command, returning true on
/// success. Split out of update_framework_package so the prompt/report flow
/// stays readable.
fn run_framework_update(lang: &str) -> bool {
    match lang {
        "python" if console::is_ish() => init::pip_upgrade_framework("."),
        "python" => {
            // Python needs two steps: update lockfile then sync
            let lock_ok = std::process::Command::new("uv")
                .args(["lock", "--upgrade-package", "tina4-python"])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if lock_ok {
                std::process::Command::new("uv")
                    .args(["sync"])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            } else {
                false
            }
        }
        "php" => std::process::Command::new(console::resolve_cmd("composer"))
            .args(["update", "tina4stack/tina4php"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false),
        "ruby" => {
            // Projects scaffolded while tina4ruby still declared sqlite3 itself
            // have no gem "sqlite3" line; without it the update would take their
            // default SQLite database away (ADR-0067).
            if init::ensure_gemfile_sqlite3(std::path::Path::new("Gemfile")) {
                println!(
                    "  {} Added gem \"sqlite3\" to Gemfile — tina4ruby no longer bundles the SQLite driver",
                    icon_ok().green()
                );
            }
            std::process::Command::new(console::resolve_cmd("bundle"))
                .args(["update", "tina4ruby"])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        }
        "nodejs" => std::process::Command::new(console::resolve_cmd("npm"))
            .args(["update", "tina4-nodejs"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false),
        _ => false,
    }
}

/// What running `<cli> --version` says about which generation a binary is.
///
/// The point of this type is that "we could not tell" is a distinct answer from
/// "it is v3". The old test had no such state: it asked whether the output
/// contained `1.` or `2.` anywhere, so a v3 CLI printing its runtime's version
/// -- `Tina4 PHP CLI 3.13.136 (PHP 8.2.1)` -- answered yes on the `8.2.1`, and
/// the file was deleted. The substring was never evidence about the version.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum CliGeneration {
    /// A version was parsed and its major is 1 or 2, or the output carries a
    /// marker only the v2 CLI ever printed.
    V2,
    /// A version was parsed and its major is 3 or higher.
    V3,
    /// No version could be read. Says nothing either way -- and therefore is
    /// never a reason to delete anything.
    Unknown,
}

/// Every `<major>.<minor>` version token in a CLI's own `--version` text, in
/// order, as majors.
///
/// All of them, not the first: a CLI names itself and its runtime in whichever
/// order it likes, and a single token cannot be told apart from the other's.
/// `Ruby 2.7.0 -- Tina4 Ruby CLI 3.13.136` leads with the interpreter, and
/// reading only the leading token called a current CLI v2.
fn version_majors(text: &str) -> Vec<u32> {
    let bytes = text.as_bytes();
    let mut majors = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        // A digit run preceded by a digit or a dot is the tail of a token
        // already being read (the `2` of `8.2.1`), not a new one.
        if i > 0 && (bytes[i - 1] == b'.' || bytes[i - 1].is_ascii_digit()) {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        // `<digits>.<digits>` is a version; `7146` on its own is a port.
        if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
            // A number too large to be a major is not a version we understand.
            // Skip it and keep reading -- returning here would hide every token
            // after a build number.
            if let Ok(major) = text[start..i].parse::<u32>() {
                majors.push(major);
            }
        }
    }
    majors
}

/// Decide a binary's generation from its `--version` output.
///
/// A v3 anywhere wins. That is deliberately asymmetric: mistaking a v2 for
/// current leaves a stale binary on PATH, and mistaking a current one for v2
/// offers to delete a working CLI. Only the second is unrecoverable.
fn classify_cli_generation(text: &str) -> CliGeneration {
    let majors = version_majors(text);
    if majors.iter().any(|m| *m >= 3) {
        return CliGeneration::V3;
    }
    if majors.iter().any(|m| (1..=2).contains(m)) {
        return CliGeneration::V2;
    }
    // `Thor` is the v2 Ruby CLI's own banner and no v3 CLI prints it, so it
    // gets a vote only where no version settled it. A major of 0 is not
    // evidence either way -- tina4-python has shipped 0.2.x in the v3 era.
    if text.contains("Thor") {
        return CliGeneration::V2;
    }
    CliGeneration::Unknown
}

/// Ask before deleting, and treat silence as no.
///
/// Returns false without printing anything when stdin is not a terminal. A
/// scaffold that prompts a pipe blocks for ever (`tina4 init` does exactly
/// that today), and an unattended `tina4 update` in CI must not lose files
/// because nobody was there to say no.
fn confirm_removal(paths: &[String]) -> bool {
    use std::io::{IsTerminal, Write};

    if !std::io::stdin().is_terminal() {
        println!(
            "  {} Not a terminal, so nothing was removed. Delete manually if these are v2:",
            icon_warn().yellow()
        );
        for p in paths {
            println!("      rm {}", p);
        }
        return false;
    }

    print!("  Remove {} file(s)? [y/N]: ", paths.len());
    std::io::stdout().flush().ok();
    let mut input = String::new();
    match std::io::stdin().read_line(&mut input) {
        Ok(0) | Err(_) => false,
        _ => matches!(input.trim().to_lowercase().as_str(), "y" | "yes"),
    }
}

/// Run `<cli> --version` and read which generation answered.
fn cli_generation_at(path: &std::path::Path) -> CliGeneration {
    std::process::Command::new(path)
        .arg("--version")
        .output()
        .map(|o| {
            let out = String::from_utf8_lossy(&o.stdout).to_string()
                + &String::from_utf8_lossy(&o.stderr);
            classify_cli_generation(&out)
        })
        .unwrap_or(CliGeneration::Unknown)
}

/// Detect and offer to remove old v2 CLI binaries that may shadow the v3 CLI.
///
/// Nothing is deleted without a yes. These files are on `PATH`, they are not
/// ours, `remove_file` has no undo, and the test that nominates them is a
/// guess about text -- a wrong guess used to cost the user a working CLI with
/// no prompt and no way back.
fn clean_v2_binaries() {
    let stale_names = ["tina4python", "tina4php", "tina4ruby", "tina4nodejs"];
    // The bool is upstream's own asymmetry, preserved: the four named CLIs
    // only ever removed a `.bat` sibling when the main removal FAILED, while
    // the second `tina4` arm removed it on success. Only the silent deletion
    // is being fixed here, not which files each arm touches.
    let mut candidates: Vec<(std::path::PathBuf, bool)> = Vec::new();

    for name in &stale_names {
        if let Ok(path) = which::which(name) {
            // A binary inside a project's own dependency tree belongs to that
            // project, whatever generation it is.
            let path_str = path.to_string_lossy();
            if path_str.contains("vendor")
                || path_str.contains(".venv")
                || path_str.contains("node_modules")
            {
                continue;
            }
            if cli_generation_at(&path) == CliGeneration::V2 {
                candidates.push((path, false));
            }
        }
    }

    // A second `tina4` on PATH that is not this executable. The rule here is
    // its own -- "it does not even say tina4" -- and is left as it was; only
    // the silent deletion changes.
    if let Ok(tina4_path) = which::which("tina4") {
        let current_exe = console::current_exe().unwrap_or_default();
        if tina4_path != current_exe {
            let is_old = std::process::Command::new(&tina4_path)
                .arg("--version")
                .output()
                .map(|o| {
                    let out = String::from_utf8_lossy(&o.stdout).to_string()
                        + &String::from_utf8_lossy(&o.stderr);
                    out.contains("Thor") || out.contains("Deprecation") || !out.contains("tina4")
                })
                .unwrap_or(false);
            if is_old {
                candidates.push((tina4_path, true));
            }
        }
    }

    if candidates.is_empty() {
        return;
    }

    println!(
        "\n{} Found what look like old v2 CLI binaries on PATH:",
        icon_warn().yellow()
    );
    let shown: Vec<String> = candidates
        .iter()
        .map(|(p, _)| p.to_string_lossy().to_string())
        .collect();
    for p in &shown {
        println!("  {} {}", icon_fail().red(), p.dimmed());
    }

    if !confirm_removal(&shown) {
        println!();
        return;
    }

    for (path, bat_on_success) in &candidates {
        let path_str = path.to_string_lossy().to_string();
        match std::fs::remove_file(path) {
            Ok(_) => {
                if *bat_on_success {
                    // A Windows install is a shim plus a .bat wrapper.
                    std::fs::remove_file(path.with_extension("bat")).ok();
                }
                println!("    {} Removed {}", icon_ok().green(), path_str.dimmed());
            }
            Err(_) => {
                std::fs::remove_file(path.with_extension("bat")).ok();
                println!(
                    "    {} Cannot remove — delete manually: {}",
                    icon_warn().yellow(),
                    path_str
                );
            }
        }
    }

    println!();
}

fn get_latest_version() -> Option<String> {
    // Resolve the latest tag from GitHub's `releases/latest` redirect, NOT the
    // releases.atom feed and NOT the REST API. Two separate traps this avoids:
    //   * api.github.com's unauthenticated 60-requests/hour/IP limit - a user
    //     behind a shared or NAT'd IP, or who has just run a handful of `tina4`
    //     commands, gets a rate-limit body with no tag and sees "Could not
    //     check latest version" even though an update exists.
    //   * the atom feed lists every pushed TAG, including one whose release is
    //     still an unpublished DRAFT during a sign-and-publish window. Reading
    //     "latest" from it points `tina4 update` at assets that 404 until the
    //     draft is published - a self-inflicted outage for everyone already on
    //     the previous version. `releases/latest` is served from github.com (so
    //     no rate limit) and GitHub excludes drafts AND prereleases from it, so
    //     a tagged-but-unpublished draft is never returned. The binary download
    //     already uses the non-API `releases/download/<tag>/...` path.
    // Every downloader here (curl -fsSL, GNU/busybox wget -qO-, PowerShell
    // Invoke-WebRequest) follows the 302 to the published release's page, whose
    // HTML this parses.
    let url = format!("https://github.com/{}/releases/latest", REPO);

    let output = if console::is_windows() {
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command",
                &format!("(Invoke-WebRequest -Uri '{}' -Headers @{{'User-Agent'='tina4-cli'}} -UseBasicParsing).Content", url)])
            .output()
            .ok()?
    } else {
        let Some(dl) = console::unix_downloader() else {
            eprintln!("{} {}", icon_fail().red(), console::NO_DOWNLOADER);
            return None;
        };
        std::process::Command::new(dl.program())
            .args(dl.stdout_args(&url, &["User-Agent: tina4-cli"]))
            .output()
            .ok()?
    };

    parse_latest_tag(&String::from_utf8_lossy(&output.stdout))
}

/// Extract the release tag from the HTML that GitHub's `releases/latest`
/// redirect lands on. Pure, so the parse is unit-tested without a network call.
///
/// Prefers the canonical `og:url` meta - the single authoritative
/// `/releases/tag/<TAG>` on the page - and only if that is missing falls back
/// to the first `/releases/tag/<TAG>` whose tag begins with an alphanumeric.
/// That guard skips the `/releases/tag/*name` placeholder the "Draft a new
/// release" form emits, which otherwise wins a naive first-match. A tag never
/// contains '"', '<', '/', '&' or whitespace, so each is a terminator.
fn parse_latest_tag(html: &str) -> Option<String> {
    let marker = "/releases/tag/";
    let read_tag = |rest: &str| -> String {
        rest.chars()
            .take_while(|&c| c != '"' && c != '<' && c != '/' && c != '&' && !c.is_whitespace())
            .collect()
    };
    let looks_real = |tag: &str| tag.chars().next().is_some_and(|c| c.is_ascii_alphanumeric());

    // Primary: the canonical og:url meta.
    if let Some(og) = html.find("og:url") {
        if let Some(rel) = html[og..].find(marker) {
            let tag = read_tag(&html[og + rel + marker.len()..]);
            if looks_real(&tag) {
                return Some(tag);
            }
        }
    }
    // Fallback: first tag link whose tag looks real (skips `*name`).
    let mut from = 0;
    while let Some(rel) = html[from..].find(marker) {
        let start = from + rel + marker.len();
        let tag = read_tag(&html[start..]);
        if looks_real(&tag) {
            return Some(tag);
        }
        from = start;
    }
    None
}

/// Return a list of possible binary names to try, handling naming
/// variations across releases (amd64 vs x86_64, darwin vs macos).
fn get_binary_name_candidates() -> Vec<String> {
    // Never let a self-update swap libc. A musl build (containers, iSH) must be
    // replaced by a musl build, and Android (Termux) only by the native
    // Android build: Bionic has no glibc loader, and Termux's termux-exec runs
    // binaries through /system/bin/linker64, which rejects the non-PIE static
    // musl build ("unexpected e_type: 2"). Checked at runtime too, so a musl
    // binary someone forced onto Termux updates to the Android build.
    let musl_first = cfg!(target_env = "musl");
    let arch = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else if cfg!(target_arch = "x86") {
        "x86" // iSH on iOS: only a static musl build exists
    } else {
        "x86_64"
    };
    binary_name_candidates(
        cfg!(target_os = "macos"),
        cfg!(target_os = "windows"),
        console::is_android(),
        arch,
        musl_first,
    )
}

/// Release asset names to try, best match first. Pure, so the platform matrix
/// is unit-tested without needing each platform to run the tests.
fn binary_name_candidates(
    macos: bool,
    windows: bool,
    android: bool,
    arch: &str,
    musl_first: bool,
) -> Vec<String> {
    // 32-bit x86 is only ever published as a static musl build.
    let musl_first = musl_first || arch == "x86";
    let ext = if windows { ".exe" } else { "" };

    let arch_variants: &[&str] = match arch {
        "aarch64" => &["arm64", "aarch64"],
        "x86" => &["386"],
        _ => &["amd64", "x86_64"],
    };
    asset_os_variants(macos, windows, android, musl_first)
        .iter()
        .flat_map(|os| arch_variants.iter().map(move |a| format!("tina4-{}-{}{}", os, a, ext)))
        .collect()
}

/// The OS part of the asset name, best match first.
fn asset_os_variants(macos: bool, windows: bool, android: bool, musl: bool) -> &'static [&'static str] {
    if macos {
        &["darwin", "macos"]
    } else if windows {
        &["windows"]
    } else if android {
        // Only the native Android build runs under Termux (see above).
        &["android"]
    } else if musl {
        // Only the musl asset: falling back to the glibc one would install a
        // binary that cannot run here.
        &["linux-musl"]
    } else {
        &["linux"]
    }
}

/// What one download attempt did, and whether another asset name could help.
///
/// The distinction is the whole point of this type. `Http` means the server
/// refused the URL -- under `curl -f` that is the 404 you get for an asset
/// name a release does not publish, and the next candidate is worth trying.
/// Anything else went wrong on this machine (no space, no permission, no
/// route, curl killed), and no other asset name can change that. Retrying
/// under one only buries the real error beneath a list of 404s.
#[derive(Debug, PartialEq, Eq)]
enum DownloadOutcome {
    Ok,
    Http,
    Local(FailureCause),
}

/// What curl's exit status says about *why* it failed.
///
/// The update path only ever needed "would another asset name help?", and the
/// answer to that is no for everything here. But every call site also has to
/// tell the user something, and naming the wrong cause is the defect this
/// change exists to remove -- the stock build printed "Check your connection"
/// for a full disk, and the identical line for a real connection failure.
///
/// So the verdict is deliberately conservative. Codes that mean one thing get
/// one, and everything else reports what curl said and stops there, rather
/// than inventing a story that contradicts curl's own line further up the
/// terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
enum FailureCause {
    /// The bytes never arrived: DNS, connect, TLS, timeout, transport.
    Network(String),
    /// They arrived and could not be stored: disk full, quota, file-size limit.
    Write(String),
    /// Some other failure, or an interruption. No verdict offered.
    Unclassified(String),
}

impl FailureCause {
    /// What went wrong, in curl's terms, for embedding in a sentence.
    fn why(&self) -> &str {
        match self {
            FailureCause::Network(why)
            | FailureCause::Write(why)
            | FailureCause::Unclassified(why) => why,
        }
    }
}

/// Map a curl exit code onto a cause.
///
/// The network codes are curl's own documented set for "never got to the
/// server or lost it mid-transfer". 23 is its write error. Everything else --
/// including 56, which curl uses both for a receive error and for a failed
/// write to the destination -- stays unclassified on purpose: a wrong verdict
/// is worse than none, because the user acts on it.
fn cause_for_curl_code(code: i32) -> FailureCause {
    match code {
        5 | 6 | 7 | 28 | 35 | 52 | 55 | 60 | 92 | 97 => FailureCause::Network(format!(
            "curl exited {} -- it could not reach the server",
            code
        )),
        23 => FailureCause::Write("curl exited 23 -- it could not write the file".to_string()),
        _ => FailureCause::Unclassified(format!("curl exited {}", code)),
    }
}

/// Why the walk over candidate names ended without a download.
#[derive(Debug, PartialEq, Eq)]
enum DownloadFailure {
    /// Every candidate was refused by the server: this release genuinely has
    /// no asset under any name we know for this platform.
    NoAssetForPlatform,
    /// A candidate failed before the server could refuse it. Carries the name
    /// it was trying and why, because that is the part the user has to act on.
    Local { name: String, cause: FailureCause },
}

/// Download with curl. stderr is captured to classify the failure, then passed
/// through so the user still sees curl's own reason -- the same shape as the
/// wget path below.
fn download_with_curl(program: &str, url: &str, dest: &str) -> DownloadOutcome {
    download_with_curl_limited(program, url, dest, None)
}

/// [`download_with_curl`], optionally bounded by [`curl_limit_args`].
fn download_with_curl_limited(
    program: &str,
    url: &str,
    dest: &str,
    stall: Option<std::time::Duration>,
) -> DownloadOutcome {
    let mut args: Vec<String> = ["-fsSL", "-o", dest, url].iter().map(|a| a.to_string()).collect();
    if let Some(stall) = stall {
        args.extend(curl_limit_args(stall));
    }
    match std::process::Command::new(program)
        .args(&args)
        .stdout(std::process::Stdio::inherit())
        .output()
    {
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            eprint!("{}", stderr);
            classify_curl_status(&out.status, &stderr)
        }
        Err(e) => DownloadOutcome::Local(FailureCause::Unclassified(format!(
            "the downloader could not be started: {}",
            e
        ))),
    }
}

/// Download with wget (Alpine / iSH ship busybox wget and no curl). stderr is
/// captured to classify the failure, then passed through so the user still
/// sees wget's own reason.
fn download_with_wget(url: &str, dest: &str, stall: Option<std::time::Duration>) -> DownloadOutcome {
    let mut args = console::Downloader::Wget.file_args(url, dest);
    if let Some(stall) = stall {
        // `-T` is the network read timeout in GNU wget and busybox wget alike
        // (busybox, the Alpine / iSH case this path exists for, has no `--tries`).
        args.splice(0..0, ["-T".to_string(), stall.as_secs().max(1).to_string()]);
    }
    match std::process::Command::new("wget")
        .args(args)
        .stdout(std::process::Stdio::inherit())
        .output()
    {
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            eprint!("{}", stderr);
            if out.status.success() {
                DownloadOutcome::Ok
            } else {
                classify_wget_failure(out.status.code(), &stderr)
            }
        }
        Err(e) => DownloadOutcome::Local(FailureCause::Unclassified(format!(
            "the downloader could not be started: {}",
            e
        ))),
    }
}

/// The wget version of `classify_curl_status`: only a server refusal means
/// another asset name could help. GNU wget says so with exit 8; busybox wget
/// exits 1 for everything, so its message has to tell the cases apart.
fn classify_wget_failure(code: Option<i32>, stderr: &str) -> DownloadOutcome {
    let msg = stderr.to_ascii_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| msg.contains(w));
    let exited = |what: &str| match code {
        Some(c) => format!("wget exited {}{}", c, what),
        None => "wget was killed by a signal".to_string(),
    };
    if code == Some(8) || says(&["server returned error"]) {
        DownloadOutcome::Http
    } else if matches!(code, Some(4 | 5))
        || says(&["bad address", "can't connect", "connection refused", "timed out"])
    {
        DownloadOutcome::Local(FailureCause::Network(exited(" -- it could not reach the server")))
    } else if code == Some(3) || says(&["can't open", "no space"]) {
        DownloadOutcome::Local(FailureCause::Write(exited(" -- it could not write the file")))
    } else {
        DownloadOutcome::Local(FailureCause::Unclassified(exited("")))
    }
}

/// Map curl's exit status onto whether a different asset name could help.
///
/// 22 is what `--fail` returns when the HTTP response was an error, so that
/// and only that means "wrong name, try the next one". Every other code is a
/// condition on this machine -- 23 write error, 7 connect failure, 6 DNS, and
/// so on. A curl killed by a signal reports no code at all (SIGXFSZ when a
/// file-size limit is hit, for instance), which is why this takes the whole
/// `ExitStatus` and not `.code()`: treating "no code" as a server refusal
/// would resume the loop over a failure that had already written a truncated
/// file to disk.
///
/// The exit code is not always enough on its own. The curl macOS ships has been
/// seen exiting 56, not 22, for an HTTP error under `--fail`, and 56 for a
/// failed write to the destination as well, both in the field. curl's own
/// line tells them apart, so `stderr` decides those two cases and nothing else.
fn classify_curl_status(status: &std::process::ExitStatus, stderr: &str) -> DownloadOutcome {
    if status.success() {
        return DownloadOutcome::Ok;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            // SIGXFSZ is 25 on Linux and macOS alike. It is what a file-size
            // limit raises -- RLIMIT_FSIZE, and some container quotas -- and
            // it is a write failure under another name. Any other signal is
            // an interruption we should not pretend to understand.
            const SIGXFSZ: i32 = 25;
            return DownloadOutcome::Local(if signal == SIGXFSZ {
                FailureCause::Write(
                    "curl was killed by a file-size limit (SIGXFSZ)".to_string(),
                )
            } else {
                FailureCause::Unclassified(format!("curl was killed by signal {}", signal))
            });
        }
    }
    let msg = stderr.to_ascii_lowercase();
    match status.code() {
        // "The requested URL returned error: 404" is the line `--fail` prints
        // for an HTTP error, whatever exit code this curl pairs it with.
        Some(22) => DownloadOutcome::Http,
        Some(_) if msg.contains("the requested url returned error") => DownloadOutcome::Http,
        Some(56) if msg.contains("failure writing output to destination") => {
            DownloadOutcome::Local(FailureCause::Write(
                "curl exited 56 -- it could not write the file".to_string(),
            ))
        }
        Some(code) => DownloadOutcome::Local(cause_for_curl_code(code)),
        None => DownloadOutcome::Local(FailureCause::Unclassified(
            "curl was killed by a signal".to_string(),
        )),
    }
}

/// Try each candidate asset name in turn, stopping at the first that lands.
///
/// A local failure ends the walk immediately. That is the behaviour change:
/// the bytes never reached the disk, so the remaining names would each fail
/// the same way, and the only thing continuing achieves is to replace a real
/// diagnosis with a list of missing platform binaries.
fn download_first_candidate(
    candidates: &[String],
    mut attempt: impl FnMut(&str) -> DownloadOutcome,
) -> Result<String, DownloadFailure> {
    for name in candidates {
        match attempt(name) {
            DownloadOutcome::Ok => return Ok(name.clone()),
            DownloadOutcome::Http => continue,
            DownloadOutcome::Local(cause) => {
                return Err(DownloadFailure::Local {
                    name: name.clone(),
                    cause,
                })
            }
        }
    }
    Err(DownloadFailure::NoAssetForPlatform)
}

/// Can this process create a file in `dir`?
///
/// Probed by actually creating one, not by reading permission bits. Bits give
/// the wrong answer under root, with a POSIX ACL, on a read-only mount, and on
/// Windows, and this decides whether to tell someone to re-run under sudo --
/// a wrong answer either strands a user who could have updated or sends one
/// who could not chasing free disk space.
fn can_create_file_in(dir: &std::path::Path) -> bool {
    let probe = dir.join(format!(".tina4-write-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(file) => {
            drop(file);
            std::fs::remove_file(&probe).ok();
            true
        }
        Err(_) => false,
    }
}

/// What to say when the binary lives somewhere this user cannot write.
///
/// Names the directory, because the reason is a property of that directory and
/// not of the release, the network, or the disk -- all three of which the old
/// message left open. The remedy differs by platform and there is no point
/// offering `sudo` to someone on Windows.
fn unwritable_install_dir_message(install_dir: &std::path::Path) -> String {
    let remedy = if cfg!(windows) {
        "Re-run it from a terminal opened with \"Run as administrator\".".to_string()
    } else {
        "Re-run it with: sudo tina4 update".to_string()
    };
    format!(
        "Cannot update: {} is not writable by this user.\n  \
         The new binary is downloaded into that directory and then renamed over \
         the current one, so the update needs to write there.\n  {}",
        install_dir.display(),
        remedy
    )
}

/// Clean up after a failed download and produce what to tell the user.
///
/// The partial file has to go: curl leaves whatever it managed to write, and
/// a truncated binary sitting next to the real one is both confusing and, if
/// anything ever installed it, dangerous.
fn report_failed_download(
    tmp_path: &std::path::Path,
    failure: &DownloadFailure,
    candidates: &[String],
    tag: &str,
) -> String {
    std::fs::remove_file(tmp_path).ok();
    match failure {
        DownloadFailure::Local { name, cause } => {
            let dir = tmp_path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| ".".to_string());
            // Common to every cause: the release asset is not the problem, so
            // the fallback names are not the answer. What follows is the part
            // that differs, and it is only ever as strong as the evidence.
            let lead = format!(
                "Could not download {} to {} ({}).\n  \
                 The release asset is fine -- trying another asset name would not \
                 have helped.\n  ",
                name,
                tmp_path.display(),
                cause.why()
            );
            match cause {
                FailureCause::Write(_) => format!(
                    "{}This failed on this machine: check free space with `df -h` and \
                     that you can write to {}.",
                    lead, dir
                ),
                FailureCause::Network(_) => format!(
                    "{}Check the connection, and any proxy or firewall between here \
                     and github.com.",
                    lead
                ),
                FailureCause::Unclassified(_) => {
                    format!("{}The downloader printed its own reason above.", lead)
                }
            }
        }
        DownloadFailure::NoAssetForPlatform => format!(
            "Release {} publishes no asset this build knows how to ask for (tried: {}).\n  \
             Download manually from:\n  https://github.com/{}/releases",
            tag,
            candidates.join(", "),
            REPO
        ),
    }
}

/// The two ways a download of a single, fixed URL can fail.
///
/// `DownloadOutcome` carries a success variant as well, and a function whose
/// only job is to explain a failure should not have to pretend that case can
/// reach it.
#[derive(Debug, PartialEq, Eq)]
enum SingleDownloadFailure {
    /// The server refused it -- a 404 or another HTTP error under `curl --fail`.
    Http,
    /// It failed before the server refused it. Carries why, because that is
    /// the part the user can act on.
    Local(FailureCause),
}

impl DownloadOutcome {
    /// `None` when the download succeeded.
    fn into_failure(self) -> Option<SingleDownloadFailure> {
        match self {
            DownloadOutcome::Ok => None,
            DownloadOutcome::Http => Some(SingleDownloadFailure::Http),
            DownloadOutcome::Local(cause) => Some(SingleDownloadFailure::Local(cause)),
        }
    }
}

/// Clean up after a failed single-URL download and say what actually happened.
///
/// `tina4 docs` and `tina4 books` each have exactly one URL, so the only
/// question is whether the server refused it or this machine could not write
/// it -- and guessing was the whole defect. The stock build printed
/// "Check your connection" for a full disk, and printed the byte-identical
/// line for a genuine connection failure, so it told the user nothing either
/// time. When curl has already printed its own diagnosis, a fixed guess also
/// contradicts it on screen.
///
/// The partial file goes, for the same reason the update path deletes its
/// temporary: curl leaves whatever it managed to write, and a truncated zip is
/// worth nothing to anybody.
fn report_single_download_failure(
    tmp_path: &std::path::Path,
    failure: &SingleDownloadFailure,
    url: &str,
    what: &str,
) -> String {
    std::fs::remove_file(tmp_path).ok();
    match failure {
        SingleDownloadFailure::Local(cause) => {
            // A bare filename has an empty parent, and "check the permissions
            // on ." helps nobody -- name the directory the user is standing in.
            let dir = tmp_path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| p.display().to_string())
                .or_else(|| {
                    std::env::current_dir()
                        .ok()
                        .map(|p| p.display().to_string())
                })
                .unwrap_or_else(|| "the current directory".to_string());
            let lead = format!("Could not download {} ({}).\n  ", what, cause.why());
            match cause {
                FailureCause::Write(_) => format!(
                    "{}Check the free space and write permissions on {}.",
                    lead, dir
                ),
                FailureCause::Network(_) => format!(
                    "{}Check the connection, and any proxy or firewall in the way. \
                     The file is at:\n  {}",
                    lead, url
                ),
                FailureCause::Unclassified(_) => format!(
                    "{}The downloader printed its own reason above. The file is at:\n  {}",
                    lead, url
                ),
            }
        }
        SingleDownloadFailure::Http => format!(
            "The server refused the download of {}.\n  \
             Try again later, or fetch it yourself from:\n  {}",
            what, url
        ),
    }
}

fn download_file_classified(url: &str, dest: &std::path::Path) -> DownloadOutcome {
    download_file_limited(url, dest, None)
}

/// The most a bounded download may take in total, as a multiple of its stall
/// limit. The stall limit is what catches a silent host; this only stops a
/// server that trickles a byte at a time from holding a download forever.
const DOWNLOAD_MAX_TIME_FACTOR: u32 = 10;

/// curl arguments that bound one download (tina4#160). `--speed-limit 1
/// --speed-time <stall>` aborts once less than one byte a second has arrived
/// for `stall` seconds: a no-progress timeout, so a large file on a slow link
/// that is still moving is never cut off, while a host that accepts and then
/// says nothing is. `--connect-timeout` covers the connect, `--max-time` the
/// trickle. A timeout is curl exit 28, which [`cause_for_curl_code`] already
/// reports as a network failure.
fn curl_limit_args(stall: std::time::Duration) -> Vec<String> {
    let stall_secs = stall.as_secs().max(1);
    let max_secs = stall_secs * u64::from(DOWNLOAD_MAX_TIME_FACTOR);
    vec![
        "--connect-timeout".to_string(),
        stall_secs.to_string(),
        "--speed-limit".to_string(),
        "1".to_string(),
        "--speed-time".to_string(),
        stall_secs.to_string(),
        "--max-time".to_string(),
        max_secs.to_string(),
    ]
}

/// [`download_file_classified`] for a download that must not hang: it fails as
/// a network error once nothing has arrived for `stall`. For the many small
/// files of a skills install. The self-update download stays unbounded, so a
/// large binary on a slow link is never cut short.
pub(crate) fn download_file_bounded(
    url: &str,
    dest: &std::path::Path,
    stall: std::time::Duration,
) -> DownloadOutcome {
    download_file_limited(url, dest, Some(stall))
}

fn download_file_limited(
    url: &str,
    dest: &std::path::Path,
    stall: Option<std::time::Duration>,
) -> DownloadOutcome {
    let dest_str = dest.to_string_lossy();

    let status = if console::is_windows() {
        // Use curl.exe (ships with Windows 10+) for reliable GitHub downloads.
        // PowerShell's Invoke-WebRequest struggles with GitHub's TLS/redirect chain.
        let curl_path = "C:\\Windows\\System32\\curl.exe";
        if std::path::Path::new(curl_path).exists() {
            return download_with_curl_limited(curl_path, url, &dest_str, stall);
        } else {
            // Fallback to PowerShell with TLS 1.2 forced. Note the trade-off:
            // Invoke-WebRequest exits 1 for everything, so on this branch a
            // 404 and a full disk are indistinguishable and both come back as
            // a local failure, which stops the walk. That loses the fallback
            // names on Windows machines with no curl.exe -- worth it only
            // because no release since v3.2.0 has used one of those names,
            // while a misreported local failure costs every user who hits it.
            // Untested: this path needs a Windows box without curl.exe.
            // Resolved, not named. This site sits BEFORE the skills spawn on the
            // same code path, and it is reached exactly when the hardcoded
            // `C:\Windows\System32\curl.exe` above is absent -- which includes
            // a Windows installed to a SystemRoot other than `C:\Windows`, the
            // machine the resolution exists for. Left bare, the download would
            // die first and a local PATH fault would be reported as a download
            // problem.
            // Invoke-WebRequest has one timeout, for the whole request; a
            // bounded download gets the same ceiling curl's `--max-time` has.
            let timeout = stall
                .map(|s| format!(" -TimeoutSec {}", s.as_secs().max(1) * u64::from(DOWNLOAD_MAX_TIME_FACTOR)))
                .unwrap_or_default();
            std::process::Command::new(setup::windows_powershell())
                .args(["-NoProfile", "-Command",
                    &format!("[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing{}", url, dest_str, timeout)])
                .status()
        }
    } else {
        match console::unix_downloader() {
            Some(console::Downloader::Curl) => {
                return download_with_curl_limited("curl", url, &dest_str, stall)
            }
            Some(console::Downloader::Wget) => return download_with_wget(url, &dest_str, stall),
            None => {
                return DownloadOutcome::Local(FailureCause::Unclassified(
                    console::NO_DOWNLOADER.to_string(),
                ))
            }
        }
    };

    match status {
        // Only PowerShell reaches here; it has no curl line to read.
        Ok(status) => classify_curl_status(&status, ""),
        // curl itself could not be started at all -- not a server problem.
        // curl never started, so nothing was reached and nothing was written.
        Err(e) => DownloadOutcome::Local(FailureCause::Unclassified(format!(
            "the downloader could not be started: {}",
            e
        ))),
    }
}

// ── Tina4-js AI context ─────────────────────────────────────────

/// Check if the current directory is a tina4-js (frontend) project.
fn is_tina4js_project() -> bool {
    if let Ok(content) = std::fs::read_to_string("package.json") {
        // Has tina4js dependency but no app.ts (not a Node.js backend project)
        content.contains("\"tina4js\"") && !std::path::Path::new("app.ts").exists()
    } else {
        false
    }
}

/// Handle `tina4 ai` for tina4-js projects — install the tina4-js skill directly.
fn handle_tina4js_ai(_all: bool, force: bool) {
    use std::fs;
    use std::path::Path;

    println!("  {} Detected tina4-js (frontend) project", icon_info());

    // Install CLAUDE.md with tina4-js context
    let claude_path = Path::new("CLAUDE.md");
    if claude_path.exists() && !force {
        println!("  {} CLAUDE.md already exists (use --force to overwrite)", icon_warn());
    } else {
        let content = r#"# Tina4-js Project

Frontend project using tina4-js — the sub-3KB reactive framework.

## Build & Dev

- Install: `npm install`
- Dev: `npm run dev`
- Build: `npm run build`

## Tina4-js Features

- Signals for reactive state
- HTML tagged templates
- Tina4Element for web components
- Built-in routing (hash and history mode)
- WebSocket client with auto-reconnect
- API client with auth headers
- Zero dependencies, ~13KB bundled

## Skills

Always read and follow `.claude/skills/tina4-js/SKILL.md` when working with this project.
"#;
        if fs::write(claude_path, content).is_ok() {
            println!("  {} Created CLAUDE.md", icon_ok());
        }
    }

    // Install tina4-js skill
    let skill_dir = Path::new(".claude/skills/tina4-js");
    if skill_dir.exists() && !force {
        println!("  {} tina4-js skill already installed", icon_ok());
    } else {
        // Try to copy from the tina4-js repo or create a basic one
        let skill_source = std::env::var("HOME").ok()
            .map(|h| Path::new(&h).join("IdeaProjects/tina4-js/.claude/skills/tina4-js"))
            .filter(|p| p.exists());

        if let Some(src) = skill_source {
            // Copy the whole skill directory
            fn copy_dir(src: &Path, dst: &Path) {
                let _ = fs::create_dir_all(dst);
                if let Ok(entries) = fs::read_dir(src) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        let dest = dst.join(entry.file_name());
                        if path.is_dir() {
                            copy_dir(&path, &dest);
                        } else {
                            let _ = fs::copy(&path, &dest);
                        }
                    }
                }
            }
            copy_dir(&src, skill_dir);
            println!("  {} Installed tina4-js skill from local repo", icon_ok());
        } else {
            let _ = fs::create_dir_all(skill_dir);
            let skill_content = "# tina4-js Skill\n\nUse tina4-js signals, Tina4Element, html tagged templates, and the built-in router.\n\nSee https://tina4.com for documentation.\n";
            let _ = fs::write(skill_dir.join("SKILL.md"), skill_content);
            println!("  {} Created basic tina4-js skill", icon_ok());
        }
    }

    println!("  {} AI context installed for tina4-js project", icon_ok());
}

#[cfg(test)]
mod tests {

    // ---- self-update asset selection: never swap libc ---------------------

    #[test]
    fn glibc_linux_updates_to_the_glibc_asset() {
        let names = super::binary_name_candidates(false, false, false, "aarch64", false);
        assert_eq!(names[0], "tina4-linux-arm64");
        assert!(names.iter().all(|n| !n.contains("musl")));
    }

    #[test]
    fn musl_linux_updates_only_to_the_musl_asset() {
        // A static musl build (containers, Alpine) must stay musl: the glibc
        // build may not even have a loader there.
        let arm = super::binary_name_candidates(false, false, false, "aarch64", true);
        assert_eq!(arm[0], "tina4-linux-musl-arm64");
        assert!(arm.iter().all(|n| n.starts_with("tina4-linux-musl-")));
        let x64 = super::binary_name_candidates(false, false, false, "x86_64", true);
        assert_eq!(x64[0], "tina4-linux-musl-amd64");
    }

    #[test]
    fn termux_updates_only_to_the_android_asset() {
        // Termux (Bionic, termux-exec) can run neither the glibc build nor the
        // non-PIE static musl build, so neither may ever be a fallback.
        let names = super::binary_name_candidates(false, false, true, "aarch64", false);
        assert_eq!(names[0], "tina4-android-arm64");
        assert!(names.iter().all(|n| n.starts_with("tina4-android-")));
    }

    #[test]
    fn termux_on_x86_64_updates_to_the_android_amd64_asset() {
        // The emulator, Chromebooks and x86 tablets: the release publishes
        // tina4-android-amd64, the same name install.sh asks for.
        let names = super::binary_name_candidates(false, false, true, "x86_64", false);
        assert_eq!(names[0], "tina4-android-amd64");
        assert!(names.iter().all(|n| n.starts_with("tina4-android-")));
    }

    #[test]
    fn a_musl_build_on_termux_moves_to_the_android_asset() {
        // Someone who forced the musl build onto Termux gets the native build
        // on their next update instead of the same broken one.
        let names = super::binary_name_candidates(false, false, true, "aarch64", true);
        assert_eq!(names[0], "tina4-android-arm64");
        assert!(names.iter().all(|n| !n.contains("musl")));
    }

    #[test]
    fn musl_and_android_flags_do_not_change_macos_or_windows() {
        assert_eq!(super::binary_name_candidates(true, false, true, "aarch64", true)[0], "tina4-darwin-arm64");
        assert_eq!(super::binary_name_candidates(false, true, true, "x86_64", true)[0], "tina4-windows-amd64.exe");
    }

    #[test]
    fn every_musl_and_android_candidate_is_a_published_release_asset() {
        // Names must match release.yml's matrix exactly, or update 404s.
        let published = [
            "tina4-linux-musl-amd64",
            "tina4-linux-musl-arm64",
            "tina4-linux-musl-386",
            "tina4-android-arm64",
        ];
        for arch in ["x86_64", "aarch64", "x86"] {
            let first = &super::binary_name_candidates(false, false, false, arch, true)[0];
            assert!(published.contains(&first.as_str()), "{first}");
        }
        let android = &super::binary_name_candidates(false, false, true, "aarch64", false)[0];
        assert!(published.contains(&android.as_str()), "{android}");
    }

    #[test]
    fn i386_ish_on_ios_only_gets_the_musl_386_asset() {
        // iSH emulates 32-bit x86; there is no glibc i386 build to fall back to.
        let names = super::binary_name_candidates(false, false, false, "x86", false);
        assert_eq!(names, vec!["tina4-linux-musl-386".to_string()]);
    }

    // ---- wget fallback (Alpine / iSH have no curl) -------------------------

    #[test]
    fn a_wget_404_means_try_the_next_asset_name() {
        use super::{classify_wget_failure, DownloadOutcome};
        // GNU wget: exit 8. busybox wget: exit 1, so only the message says so.
        assert_eq!(classify_wget_failure(Some(8), ""), DownloadOutcome::Http);
        assert_eq!(
            classify_wget_failure(Some(1), "wget: server returned error: HTTP/1.1 404 Not Found\n"),
            DownloadOutcome::Http
        );
    }

    #[test]
    fn a_wget_network_or_disk_failure_is_local_not_a_missing_asset() {
        use super::{classify_wget_failure, DownloadOutcome, FailureCause};
        assert!(matches!(
            classify_wget_failure(Some(1), "wget: bad address 'github.com'\n"),
            DownloadOutcome::Local(FailureCause::Network(_))
        ));
        assert!(matches!(classify_wget_failure(Some(4), ""), DownloadOutcome::Local(FailureCause::Network(_))));
        assert!(matches!(
            classify_wget_failure(Some(1), "wget: can't open '/x/tina4.tmp': Permission denied\n"),
            DownloadOutcome::Local(FailureCause::Write(_))
        ));
        assert!(matches!(classify_wget_failure(Some(1), "?"), DownloadOutcome::Local(FailureCause::Unclassified(_))));
    }

    #[test]
    fn wget_and_curl_get_equivalent_arguments() {
        use crate::console::Downloader;
        let url = "https://api.github.com/x";
        assert_eq!(
            Downloader::Wget.stdout_args(url, &["User-Agent: tina4-cli"]),
            vec!["-qO-", "--header", "User-Agent: tina4-cli", url]
        );
        assert_eq!(
            Downloader::Curl.stdout_args(url, &["User-Agent: tina4-cli"]),
            vec!["-fsSL", "-H", "User-Agent: tina4-cli", url]
        );
        assert_eq!(Downloader::Wget.file_args(url, "/tmp/t"), vec!["-q", "-O", "/tmp/t", url]);
        assert_eq!(Downloader::Wget.stdout_command(url), format!("wget -qO- {url}"));
    }

    // ---- v2 cleanup: which binary is old ---------------------------------
    //
    // `tina4 update` deletes files off PATH as its first act. The test that
    // nominates them used to be `out.contains("1.") || out.contains("2.")`
    // over the whole of `<cli> --version`, which is a claim about text and
    // not about a version: `Tina4 PHP CLI 3.13.136 (PHP 8.2.1)` matched on
    // the PHP runtime's `2.`, and a current CLI was removed with no prompt
    // and no undo.

    use super::{classify_cli_generation, version_majors, CliGeneration};

    #[test]
    fn an_explicit_port_always_wins() {
        // --port is the highest-priority source: it is returned verbatim,
        // regardless of TINA4_PORT / PORT / .env or the framework default. This
        // pins the invariant now that the resolution lives in its own function.
        assert_eq!(super::resolve_requested_port(Some(9999), 7146), 9999);
        assert_eq!(super::resolve_requested_port(Some(3000), 8080), 3000);
    }

    // ---- self-update integrity: downgrade guard + checksum lookup ---------
    //
    // `tina4 update` overwrites the running CLI. Before it does, it must (a)
    // refuse to move to an older version and (b) verify the download against the
    // release SHA256SUMS. These pin both pure decisions.

    use super::{sha256sums_lookup, version_is_older};

    #[test]
    fn updater_hashes_real_bytes_and_rejects_ambiguous_manifests() {
        let path = std::env::temp_dir().join(format!("tina4-sha-'quoted-{}.bin", std::process::id()));
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(super::sha256_of_file(&path).as_deref(), Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
        let valid = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  asset\n";
        assert!(super::verify_binary_checksum(&path, "asset", valid).is_ok());
        std::fs::write(&path, b"tampered").unwrap();
        assert!(super::verify_binary_checksum(&path, "asset", valid).is_err());
        assert!(super::verify_binary_checksum(&path, "asset", "").is_err());
        std::fs::remove_file(&path).unwrap();
        assert_eq!(super::sha256_of_file(&path), None);
        let h = "a".repeat(64);
        assert_eq!(sha256sums_lookup(&format!("{h}  asset\n{h}  asset\n"), "asset"), None);
        assert_eq!(sha256sums_lookup(&format!("{}  asset\n", "z".repeat(64)), "asset"), None);
        assert_eq!(sha256sums_lookup(&format!("{h}  asset extra\n"), "asset"), None);
    }

    #[test]
    fn version_is_older_orders_numeric_components() {
        assert!(version_is_older("3.8.89", "3.8.90"));
        assert!(version_is_older("3.7.0", "3.8.0"));
        assert!(version_is_older("2.9.9", "3.0.0"));
        // Not older: equal, newer, or a longer-but-not-smaller series.
        assert!(!version_is_older("3.8.90", "3.8.90"));
        assert!(!version_is_older("3.8.91", "3.8.90"));
        assert!(!version_is_older("3.9.0", "3.8.90"));
        assert!(!version_is_older("3.8.90", "3.8.90-rc.1"));
    }

    #[test]
    fn sha256sums_lookup_finds_the_named_asset() {
        let h = "a".repeat(64);
        let g = "b".repeat(64);
        let sums = format!("{h}  tina4-linux-amd64\n{g} *tina4-windows-amd64.exe\n");
        assert_eq!(sha256sums_lookup(&sums, "tina4-linux-amd64"), Some(h));
        // The `*` binary-mode marker on the name is stripped before matching.
        assert_eq!(sha256sums_lookup(&sums, "tina4-windows-amd64.exe"), Some(g));
        // A name that is not listed yields None (the caller then fails closed).
        assert_eq!(sha256sums_lookup(&sums, "tina4-darwin-arm64"), None);
    }

    // ---- production server per language (ADR-0067) ------------------------

    /// Ruby's production server is tina4ruby's own; `--production` must not
    /// shell out to `gem install puma` (a network fetch that a bundled app
    /// cannot even load).
    #[test]
    fn ruby_production_installs_nothing() {
        let (name, command) = super::production_server_install("ruby").expect("ruby has a production step");
        assert_eq!(name, "tina4-server");
        assert!(command.is_empty(), "ruby must install nothing, got {command:?}");
        assert!(!command.contains("puma"));
    }

    /// Negative control: Python still installs uvicorn, so the table is not
    /// simply empty.
    #[test]
    fn python_production_still_installs_uvicorn() {
        assert_eq!(super::production_server_install("python"), Some(("uvicorn", "uv add uvicorn")));
        assert_eq!(super::production_server_install("cobol"), None);
    }

    /// Positive: the generation this feature exists to clear out.
    #[test]
    fn classify_v2_positive_old_cli_is_v2() {
        assert_eq!(classify_cli_generation("tina4ruby 2.1.4"), CliGeneration::V2);
        assert_eq!(classify_cli_generation("tina4python 1.9.0"), CliGeneration::V2);
    }

    /// Negative: a current CLI is not a candidate at all.
    #[test]
    fn classify_v2_negative_current_cli_is_v3() {
        assert_eq!(
            classify_cli_generation("Tina4 PHP CLI 3.13.136"),
            CliGeneration::V3
        );
    }

    /// Positive edge — the guard must not be too tight. A v3 CLI that also
    /// names its runtime is still v3. This is the case that was deleting
    /// people's binaries, measured on the released 3.8.88.
    #[test]
    fn classify_v2_positive_edge_runtime_version_does_not_make_it_v2() {
        for text in [
            "Tina4 PHP CLI 3.13.136 (PHP 8.2.1)",
            // The runtime comes FIRST here, and its major is 2. Reading only
            // the leading token called this current CLI a v2.
            "Ruby 2.7.0 -- Tina4 Ruby CLI 3.13.136",
            "Python 2.7.18 -- Tina4 Python CLI 3.13.100",
            "Tina4 Python CLI 3.13.100 (Python 3.12.7)",
            "Tina4 Node CLI 3.13.136 (node v22.1.0)",
        ] {
            assert_eq!(
                classify_cli_generation(text),
                CliGeneration::V3,
                "the leading token is this CLI's own version: {text}"
            );
        }
    }

    /// Negative edge — the guard must not be too loose either. A genuine v2
    /// still has to be caught, including one that prints no version but does
    /// print the banner only the v2 Ruby CLI ever printed.
    #[test]
    fn classify_v2_negative_edge_still_catches_a_real_v2() {
        assert_eq!(classify_cli_generation("tina4ruby 2.0.1"), CliGeneration::V2);
        assert_eq!(
            classify_cli_generation("Tina4 Ruby CLI (Thor)"),
            CliGeneration::V2
        );
    }

    /// A CLI that prints no version says nothing, and "nothing" is never a
    /// reason to delete a file. Every shipped v3 CLI measured on 2026-09-22
    /// lands here: none of them implements `--version`.
    #[test]
    fn classify_v2_unreadable_version_is_unknown_not_v2() {
        let help = "Unknown command: --version\n\nTina4 Python — CLI\n\n\
                    Usage: tina4python <command> [options]\n  \
                    serve [--port P]   Start dev server (default: 0.0.0.0:7146)\n";
        assert_eq!(classify_cli_generation(help), CliGeneration::Unknown);
    }

    /// A port, a path and a bare number are not versions, and every version
    /// in the text is read, not only the first.
    #[test]
    fn version_majors_reads_versions_not_any_digits() {
        assert_eq!(version_majors("listening on 0.0.0.0:7146"), vec![0]);
        assert_eq!(version_majors("no numbers here"), Vec::<u32>::new());
        assert_eq!(version_majors("port 7146"), Vec::<u32>::new());
        // The `2` of `8.2.1` is mid-token and must never start a match.
        assert_eq!(version_majors("Tina4 PHP CLI 3.13.136 (PHP 8.2.1)"), vec![3, 8]);
        // A number too large to be a major does not stop the scan.
        assert_eq!(version_majors("build 1234567890123.0 then tina4ruby 2.1.4"), vec![2]);
    }


    // ---- tina4js serve command (Windows npx-shim fix) --------------------

    /// `tina4 serve` must launch a tina4js project's OWN `tina4js dev` (esbuild)
    /// through `node`, not a bare `npx`. On Windows `npx` is `npx.cmd`, which
    /// Rust's Command cannot spawn -- the "program not found" that stopped
    /// `tina4 serve` on a tina4js project. `node` is a real executable
    /// everywhere. The port/host come from env, not flags.
    #[test]
    fn tina4js_serve_runs_tina4js_dev_through_node_not_bare_npx() {
        let (prog, args) =
            super::tina4js_serve_command(Some("node_modules/tina4js/bin/tina4.js"));
        assert!(prog.contains("node") && !prog.contains("npx"), "must launch via node: {prog}");
        assert_eq!(args.first().map(String::as_str), Some("node_modules/tina4js/bin/tina4.js"));
        assert_eq!(args.get(1).map(String::as_str), Some("dev"));
        assert_ne!(prog, "npx", "bare npx is the Windows failure");
    }

    /// Only a project with no local tina4js CLI falls back to `npx tina4js dev`.
    #[test]
    fn tina4js_serve_falls_back_to_npx_when_local_cli_absent() {
        let (prog, args) = super::tina4js_serve_command(None);
        assert!(prog.contains("npx"), "{prog}");
        assert_eq!(args.first().map(String::as_str), Some("tina4js"));
        assert_eq!(args.get(1).map(String::as_str), Some("dev"));
    }

    #[test]
    fn write_probe_answers_both_ways_and_leaves_nothing_behind() {
        let dir = std::env::temp_dir().join(format!("tina4-probe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(can_create_file_in(&dir), "a fresh temp dir must be writable");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
            assert!(
                !can_create_file_in(&dir),
                "a directory with no write bit must read as unwritable"
            );
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        // The probe must not leave its own file behind: this directory is the
        // one holding the binary, and a stray dotfile there is our litter.
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            0,
            "the probe left a file behind"
        );
        assert!(
            !can_create_file_in(&dir.join("does-not-exist")),
            "a missing directory is not writable"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn unwritable_message_names_the_directory_and_the_remedy() {
        let message = unwritable_install_dir_message(std::path::Path::new("/usr/local/bin"));
        assert!(message.contains("/usr/local/bin"), "{message}");
        assert!(message.contains("not writable"), "{message}");
        if cfg!(windows) {
            assert!(message.contains("administrator"), "{message}");
        } else {
            assert!(message.contains("sudo tina4 update"), "{message}");
        }
    }



    // ---- download failure reporting --------------------------------------
    //
    // Every download in the CLI went through one function that returned a
    // bool, so no caller could tell a refused HTTP response from a failure on
    // this machine, and each invented a reason. `tina4 update` moved on to the
    // next candidate name, 404'd through the rest, and summarised it as a list
    // of platform binaries -- read by users as "there is no build for my
    // machine" while the build was fine and their disk was not. `tina4 books`
    // told them to check a connection that was working. `tina4 docs` said
    // nothing at all.
    //
    // The bool is gone. What replaced it has to earn the diagnosis it prints,
    // which is what these tests hold: the classification, the wording that
    // follows from it, and the cases where the honest answer is that we do not
    // know.

    /// Real `ExitStatus` values, from real processes. Hand-built statuses
    /// would only prove that the mapping matches itself.
    fn status_of(script: &str) -> std::process::ExitStatus {
        std::process::Command::new("sh")
            .args(["-c", script])
            .status()
            .expect("sh should run")
    }

    #[test]
    fn curl_http_failure_is_the_only_one_worth_another_asset_name() {
        assert_eq!(classify_curl_status(&status_of("exit 0"), ""), DownloadOutcome::Ok);
        assert_eq!(classify_curl_status(&status_of("exit 22"), ""), DownloadOutcome::Http);
        // 23 is curl's write error -- the full-disk case.
        assert!(matches!(
            classify_curl_status(&status_of("exit 23"), ""),
            DownloadOutcome::Local(_)
        ));
        // 7 is a connect failure.
        assert!(matches!(
            classify_curl_status(&status_of("exit 7"), ""),
            DownloadOutcome::Local(_)
        ));
    }

    /// The curl macOS ships has been seen exiting 56 for both an HTTP error
    /// under `--fail` and a failed write. The stderr lines are the field reports, verbatim. Read on
    /// its code alone, the 404 told the user "the release asset is fine".
    #[test]
    fn curl_56_is_read_by_its_message() {
        assert_eq!(
            classify_curl_status(
                &status_of("exit 56"),
                "curl: (56) The requested URL returned error: 404\n"
            ),
            DownloadOutcome::Http
        );
        assert!(matches!(
            classify_curl_status(
                &status_of("exit 56"),
                "curl: (56) Failure writing output to destination, passed 1369 returned 4294967295\n"
            ),
            DownloadOutcome::Local(FailureCause::Write(_))
        ));
        // A 56 that says neither is a receive error or something unknown: no verdict.
        assert!(matches!(
            classify_curl_status(
                &status_of("exit 56"),
                "curl: (56) Recv failure: Connection reset by peer\n"
            ),
            DownloadOutcome::Local(FailureCause::Unclassified(_))
        ));
        // The write text only decides a 56; on a code that already means
        // something else it does not override it.
        assert!(matches!(
            classify_curl_status(
                &status_of("exit 7"),
                "curl: (7) Failed to connect\n"
            ),
            DownloadOutcome::Local(FailureCause::Network(_))
        ));
    }

    /// The download itself has to hand curl's line to the classifier. A stand-in
    /// curl that prints the macOS field line and exits 56: unread, that line
    /// leaves a 404 looking like a local failure.
    #[test]
    #[cfg(unix)]
    fn the_curl_download_reads_curls_own_line() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("tina4-curl56-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("curl");
        std::fs::write(
            &fake,
            "#!/bin/sh\necho 'curl: (56) The requested URL returned error: 404' >&2\nexit 56\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let dest = dir.join("out");
        let outcome = download_with_curl(
            fake.to_str().unwrap(),
            "https://example.invalid/x",
            dest.to_str().unwrap(),
        );
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(outcome, DownloadOutcome::Http);
    }

    // Windows has no signals, so no process there ends without an exit code.
    #[cfg(unix)]
    #[test]
    fn a_signalled_curl_is_local_not_a_missing_asset() {
        // curl hitting RLIMIT_FSIZE dies on SIGXFSZ and reports no exit code
        // at all, having already written a partial file. Reading that as a
        // server refusal is exactly how a truncated download used to be
        // followed by 404s for names nobody was ever going to get.
        let status = status_of("kill -XFSZ $$");
        assert!(status.code().is_none(), "expected a signalled status, got {:?}", status);
        assert!(matches!(classify_curl_status(&status, ""), DownloadOutcome::Local(_)));
    }

    #[test]
    fn a_local_failure_stops_the_walk_instead_of_trying_more_names() {
        let names: Vec<String> = ["real", "old-name", "older-name"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let mut tried: Vec<String> = Vec::new();
        let result = download_first_candidate(&names, |name| {
            tried.push(name.to_string());
            DownloadOutcome::Local(FailureCause::Write(
                "no space left on device".to_string(),
            ))
        });
        assert_eq!(
            tried,
            vec!["real".to_string()],
            "a local failure must not be followed by more candidates"
        );
        match result {
            Err(DownloadFailure::Local { name, cause }) => {
                assert_eq!(name, "real");
                assert!(cause.why().contains("no space"));
            }
            other => panic!("expected a local failure, got {:?}", other),
        }
    }

    #[test]
    fn every_name_is_tried_when_the_server_refuses_each_one() {
        let names: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let mut tried = 0;
        let result = download_first_candidate(&names, |_| {
            tried += 1;
            DownloadOutcome::Http
        });
        assert_eq!(tried, 3, "an HTTP refusal is what the fallback names exist for");
        assert_eq!(result, Err(DownloadFailure::NoAssetForPlatform));
    }

    #[test]
    fn the_first_name_that_lands_wins_and_the_rest_are_left_alone() {
        let names: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let mut tried: Vec<String> = Vec::new();
        let result = download_first_candidate(&names, |name| {
            tried.push(name.to_string());
            if name == "b" { DownloadOutcome::Ok } else { DownloadOutcome::Http }
        });
        assert_eq!(result, Ok("b".to_string()));
        assert_eq!(tried, vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn a_failed_download_leaves_no_partial_file_behind() {
        let dir = std::env::temp_dir().join(format!("tina4-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tmp = dir.join("tina4.tmp");
        std::fs::write(&tmp, vec![0u8; 65536]).unwrap();
        assert!(tmp.is_file());

        let names = vec!["tina4-linux-amd64".to_string()];
        let failure = DownloadFailure::Local {
            name: "tina4-linux-amd64".to_string(),
            cause: cause_for_curl_code(23),
        };
        let message = report_failed_download(&tmp, &failure, &names, "v3.8.78");

        assert!(!tmp.exists(), "the truncated download must be removed");
        std::fs::remove_dir_all(&dir).ok();

        // The message has to point at this machine, not at the release.
        assert!(message.contains("this machine"), "message was: {}", message);
        assert!(message.contains("df -h"), "message was: {}", message);
        assert!(
            !message.contains("Download manually"),
            "a local failure must not send the user to the releases page: {}",
            message
        );
    }

    #[test]
    fn a_genuinely_missing_asset_still_names_every_candidate() {
        let dir = std::env::temp_dir().join(format!("tina4-dl2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tmp = dir.join("tina4.tmp");
        let names: Vec<String> = ["tina4-plan9-amd64", "tina4-plan9-x86_64"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let message =
            report_failed_download(&tmp, &DownloadFailure::NoAssetForPlatform, &names, "v3.8.78");
        std::fs::remove_dir_all(&dir).ok();
        assert!(message.contains("tina4-plan9-amd64"));
        assert!(message.contains("tina4-plan9-x86_64"));
        assert!(message.contains("v3.8.78"));
        assert!(message.contains("Download manually"));
    }

    /// Every advice line has to match the cause it was given.
    ///
    /// This is the property the whole change turns on: the stock build printed
    /// "Check your connection" for a full disk and the identical line for a
    /// real connection failure, so the advice carried no information. Naming
    /// the wrong remedy is worse than naming none, because the user acts on
    /// it. Both message builders are checked against every cause, which is the
    /// cell the earlier fix missed -- it classified the status and then gave
    /// disk advice for all of them.
    #[test]
    fn no_message_recommends_a_remedy_that_does_not_match_its_cause() {
        let dir = std::env::temp_dir().join(format!("tina4-dl3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tmp = dir.join("tina4.tmp");
        let names = vec!["tina4-linux-amd64".to_string()];

        let disk = ["df -h", "free space"];
        let net = ["connection", "proxy", "firewall"];

        for cause in [
            FailureCause::Write("curl exited 23".to_string()),
            FailureCause::Network("curl exited 7".to_string()),
            FailureCause::Unclassified("curl exited 56".to_string()),
        ] {
            let update = report_failed_download(
                &tmp,
                &DownloadFailure::Local {
                    name: "tina4-linux-amd64".to_string(),
                    cause: cause.clone(),
                },
                &names,
                "v3.8.78",
            );
            let single = report_single_download_failure(
                &tmp,
                &SingleDownloadFailure::Local(cause.clone()),
                "https://example.invalid/thing.zip",
                "the Tina4 book",
            );

            for (label, message) in [("update", &update), ("single", &single)] {
                let says_disk = disk.iter().any(|n| message.contains(n));
                let says_net = net.iter().any(|n| message.contains(n));
                match cause {
                    FailureCause::Write(_) => {
                        assert!(says_disk, "{} write message gave no disk advice: {}", label, message);
                        assert!(!says_net, "{} write message blamed the network: {}", label, message);
                    }
                    FailureCause::Network(_) => {
                        assert!(says_net, "{} network message gave no network advice: {}", label, message);
                        assert!(!says_disk, "{} network message blamed the disk: {}", label, message);
                    }
                    FailureCause::Unclassified(_) => {
                        assert!(
                            !says_disk && !says_net,
                            "{} unclassified message invented a cause: {}",
                            label, message
                        );
                    }
                }
                // Whatever the cause, curl's own words have to survive into it.
                assert!(
                    message.contains(cause.why()),
                    "{} message dropped what curl reported: {}",
                    label, message
                );
            }
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// curl's exit codes carry the cause. Reading only "is it 22?" is what let
    /// a connect failure be reported as a full disk.
    #[test]
    fn curl_exit_codes_are_mapped_to_the_cause_they_mean() {
        assert!(matches!(cause_for_curl_code(23), FailureCause::Write(_)));
        for network in [5, 6, 7, 28, 35, 52, 55, 60, 92, 97] {
            assert!(
                matches!(cause_for_curl_code(network), FailureCause::Network(_)),
                "curl {} should read as a network failure",
                network
            );
        }
        // 56 is curl's code for both a receive error and a failed write to the
        // destination -- the exact code from the report that started this. It
        // must stay unclassified rather than pick one and be wrong half the time.
        assert!(matches!(cause_for_curl_code(56), FailureCause::Unclassified(_)));
        assert!(matches!(cause_for_curl_code(99), FailureCause::Unclassified(_)));
    }

    /// A file-size limit kills curl with SIGXFSZ and sets no exit code at all.
    /// That is a write failure; any other signal is an interruption we should
    /// not pretend to diagnose.
    #[test]
    #[cfg(unix)]
    fn a_size_limit_signal_reads_as_a_write_failure_and_other_signals_do_not() {
        let xfsz = std::process::Command::new("sh")
            .arg("-c")
            .arg("kill -XFSZ $$")
            .status()
            .expect("sh should run");
        assert!(
            matches!(
                classify_curl_status(&xfsz, ""),
                DownloadOutcome::Local(FailureCause::Write(_))
            ),
            "SIGXFSZ should read as a write failure"
        );

        let term = std::process::Command::new("sh")
            .arg("-c")
            .arg("kill -TERM $$")
            .status()
            .expect("sh should run");
        assert!(
            matches!(
                classify_curl_status(&term, ""),
                DownloadOutcome::Local(FailureCause::Unclassified(_))
            ),
            "an interrupted curl should not be diagnosed as anything"
        );
    }

    /// The single-URL path is what `tina4 docs` and `tina4 books` use. A
    /// success must produce no failure at all, and a failure must take the
    /// partial file with it.
    #[test]
    fn a_successful_single_download_has_no_failure_and_a_failed_one_cleans_up() {
        assert_eq!(DownloadOutcome::Ok.into_failure(), None);
        assert_eq!(
            DownloadOutcome::Http.into_failure(),
            Some(SingleDownloadFailure::Http)
        );

        let dir = std::env::temp_dir().join(format!("tina4-dl4-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tmp = dir.join("tina4-book.zip");
        std::fs::write(&tmp, vec![0u8; 1024]).unwrap();

        let message = report_single_download_failure(
            &tmp,
            &SingleDownloadFailure::Http,
            "https://example.invalid/main.zip",
            "the Tina4 book",
        );
        assert!(!tmp.exists(), "the truncated zip must be removed");
        assert!(
            message.contains("refused"),
            "an HTTP failure should say the server refused it: {}",
            message
        );
        std::fs::remove_dir_all(&dir).ok();
    }
    use super::*;

    /// Create a temp .env file and hand its path to the test. Each test
    /// uses a unique filename so parallel test runners don't collide.
    fn with_env_file<F: FnOnce(&std::path::Path)>(name: &str, contents: &str, f: F) {
        let path = std::env::temp_dir().join(format!("tina4-dotenv-{}-{}-{}", std::process::id(), name, fastrand_like()));
        std::fs::write(&path, contents).unwrap();
        f(&path);
        let _ = std::fs::remove_file(&path);
    }

    fn fastrand_like() -> u64 {
        // Tiny per-thread counter; avoids pulling in a rng crate.
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    }

    /// A `.env` saved as "UTF-8 with BOM" starts with the mark. Unstripped, it
    /// glues onto the first key and `TINA4_NO_BROWSER=true` stops counting.
    #[test]
    fn dotenv_bool_reads_the_first_key_after_a_byte_order_mark() {
        with_env_file("bom", "\u{feff}TINA4_NO_BROWSER=true\n", |p| {
            assert!(read_dotenv_bool_from(p, "TINA4_NO_BROWSER"));
        });
    }

    #[test]
    fn dotenv_bool_reads_true() {
        with_env_file("true", "TINA4_NO_BROWSER=true\n", |p| {
            assert!(read_dotenv_bool_from(p, "TINA4_NO_BROWSER"));
        });
    }

    #[test]
    fn dotenv_bool_reads_quoted_true() {
        with_env_file("qtrue", "TINA4_NO_BROWSER=\"true\"\n", |p| {
            assert!(read_dotenv_bool_from(p, "TINA4_NO_BROWSER"));
        });
    }

    #[test]
    fn dotenv_bool_reads_yes_and_one() {
        with_env_file("yesone", "A=yes\nB=1\n", |p| {
            assert!(read_dotenv_bool_from(p, "A"));
            assert!(read_dotenv_bool_from(p, "B"));
        });
    }

    #[test]
    fn dotenv_bool_returns_false_for_false() {
        with_env_file("false", "TINA4_NO_BROWSER=false\n", |p| {
            assert!(!read_dotenv_bool_from(p, "TINA4_NO_BROWSER"));
        });
    }

    #[test]
    fn dotenv_bool_returns_false_for_missing_key() {
        with_env_file("missing", "SOMETHING_ELSE=true\n", |p| {
            assert!(!read_dotenv_bool_from(p, "TINA4_NO_BROWSER"));
        });
    }

    #[test]
    fn dotenv_bool_returns_false_for_no_env_file() {
        assert!(!read_dotenv_bool_from("/does/not/exist/.env", "TINA4_NO_BROWSER"));
    }

    #[test]
    fn production_turns_debug_off() {
        let env = production_env();
        assert!(
            env.contains(&("TINA4_DEBUG", "false")),
            "--production must turn debug off; a production server with the dev \
             toolbar and error overlay on publishes its own stack traces"
        );
    }

    #[test]
    fn production_sets_tina4_production() {
        // Node reads TINA4_PRODUCTION to decide whether to fork a worker per
        // CPU core. Nothing set it, so `tina4 serve --production` ran ONE
        // process on ONE core and the cluster path was unreachable from the
        // CLI at all. Measured: without this the banner read
        // "Server: http://localhost:7148"; with it, "(cluster, 8 workers)".
        let env = production_env();
        assert!(
            env.contains(&("TINA4_PRODUCTION", "true")),
            "--production must set TINA4_PRODUCTION, or Node never clusters"
        );
    }

    #[test]
    fn production_env_sets_nothing_else() {
        // A guard on scope. Every variable here lands in every framework's
        // process, so an addition is a cross-language decision, not a detail.
        assert_eq!(production_env().len(), 2);
    }

    #[test]
    fn dotenv_bool_ignores_comments_and_blanks() {
        with_env_file("comments", "# comment\n\nTINA4_NO_BROWSER=yes\n# TINA4_DEBUG=true\n", |p| {
            assert!(read_dotenv_bool_from(p, "TINA4_NO_BROWSER"));
            assert!(!read_dotenv_bool_from(p, "TINA4_DEBUG"));
        });
    }

    // ── ADR-0070 browser-open gate ───────────────────────────────
    // Case names match plan/v3/fixtures/browser_open_contract.json in
    // tina4-documentation; the contract auditor greps for them here.

    /// A lookup over a fixed table, standing in for "process env, then .env".
    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let owned: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |key| owned.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
    }

    const DEV: ServeMode = ServeMode::Development;
    const PROD: ServeMode = ServeMode::Production;

    #[test]
    fn browser_opens_in_development_with_nothing_set() {
        assert!(should_open_browser(env_of(&[]), false, DEV));
    }

    #[test]
    fn browser_never_opens_in_production() {
        assert!(!should_open_browser(env_of(&[]), false, PROD));
        // A falsy TINA4_NO_BROWSER does not re-enable it.
        assert!(!should_open_browser(
            env_of(&[("TINA4_NO_BROWSER", "false")]),
            false,
            PROD
        ));
    }

    #[test]
    fn browser_never_opens_with_the_no_browser_flag() {
        assert!(!should_open_browser(env_of(&[]), true, DEV));
        // The flag wins even when the variable says "go ahead".
        assert!(!should_open_browser(
            env_of(&[("TINA4_NO_BROWSER", "false")]),
            true,
            DEV
        ));
    }

    #[test]
    fn browser_never_opens_when_no_browser_env_is_truthy() {
        for v in [
            "true", "1", "yes", "on", "TRUE", "Yes", "ON", " on ", "True",
        ] {
            let pairs = [("TINA4_NO_BROWSER", v)];
            assert!(
                !should_open_browser(env_of(&pairs), false, DEV),
                "TINA4_NO_BROWSER={v:?} must veto the browser"
            );
        }
    }

    #[test]
    fn browser_opens_when_no_browser_env_is_not_truthy() {
        for v in ["false", "0", "no", "off", "", "maybe", "y", "t", "enabled"] {
            let pairs = [("TINA4_NO_BROWSER", v)];
            assert!(
                should_open_browser(env_of(&pairs), false, DEV),
                "TINA4_NO_BROWSER={v:?} is outside the truthy set and must not veto"
            );
        }
    }

    #[test]
    fn browser_never_opens_under_ci() {
        for v in ["true", "1", "TRUE", "yes", "woodpecker"] {
            let pairs = [("CI", v)];
            assert!(
                !should_open_browser(env_of(&pairs), false, DEV),
                "CI={v:?} must veto the browser"
            );
        }
    }

    #[test]
    fn browser_opens_when_ci_is_empty_or_falsy() {
        for name in CI_ENV_VARS {
            for v in ["", "  ", "false", "0", "FALSE", " False ", "no", "NO", "off", " Off "] {
                let pairs = [(name, v)];
                assert!(
                    should_open_browser(env_of(&pairs), false, DEV),
                    "{name}={v:?} is not a CI run and must not veto"
                );
            }
        }
    }

    #[test]
    fn every_ci_variable_vetoes_on_its_own() {
        let values = [
            ("CI", "true"),
            ("CONTINUOUS_INTEGRATION", "true"),
            ("GITHUB_ACTIONS", "true"),
            ("GITLAB_CI", "true"),
            ("BUILDKITE", "true"),
            ("JENKINS_URL", "http://jenkins.example:8080/"),
            ("TF_BUILD", "True"),
            ("TEAMCITY_VERSION", "2024.12"),
        ];
        assert_eq!(values.len(), CI_ENV_VARS.len());
        for pair in values {
            assert!(
                !should_open_browser(env_of(&[pair]), false, DEV),
                "{}={:?} must veto the browser",
                pair.0,
                pair.1
            );
        }
    }

    /// Element for element, the `ci_env_vars` array in tina4-documentation
    /// `plan/v3/fixtures/browser_open_contract.json` (ADR-0070). Change both
    /// together, or neither.
    #[test]
    fn ci_env_vars_match_the_contract_fixture() {
        let fixture = [
            "CI",
            "CONTINUOUS_INTEGRATION",
            "GITHUB_ACTIONS",
            "GITLAB_CI",
            "BUILDKITE",
            "JENKINS_URL",
            "TF_BUILD",
            "TEAMCITY_VERSION",
        ];
        assert_eq!(CI_ENV_VARS.len(), fixture.len());
        for (i, (ours, theirs)) in CI_ENV_VARS.iter().zip(fixture.iter()).enumerate() {
            assert_eq!(ours, theirs, "CI_ENV_VARS[{i}] drifted from the fixture");
        }
        // ...and its `ci_not_set_values` array.
        assert_eq!(CI_NOT_SET_VALUES, ["false", "0", "no", "off"]);
    }

    #[test]
    fn development_needs_a_truthy_debug_flag() {
        let debug = |v: &str| -> ServeMode {
            let pairs = [("TINA4_DEBUG", v)];
            resolve_serve_mode(env_of(&pairs), false, false, false)
        };
        for v in ["true", "1", "yes", "on", "TRUE"] {
            assert_eq!(debug(v), DEV, "TINA4_DEBUG={v:?} is development");
        }
        for v in ["false", "0", "", "no", "off", "y"] {
            assert_eq!(debug(v), PROD, "TINA4_DEBUG={v:?} is not development");
        }
        // Unset is production: the frameworks' own default is debug off.
        assert_eq!(resolve_serve_mode(env_of(&[]), false, false, false), PROD);
    }

    #[test]
    fn production_flag_beats_dev_flag_and_debug() {
        let on = env_of(&[("TINA4_DEBUG", "true")]);
        assert_eq!(resolve_serve_mode(&on, true, true, false), PROD);
        assert_eq!(resolve_serve_mode(&on, false, true, true), PROD);
        // --dev forces development over a project that sets debug off.
        let off = env_of(&[("TINA4_DEBUG", "false")]);
        assert_eq!(resolve_serve_mode(&off, true, false, false), DEV);
    }

    #[test]
    fn a_frontend_only_project_serves_in_development_without_debug() {
        assert_eq!(resolve_serve_mode(env_of(&[]), false, false, true), DEV);
    }

    #[test]
    fn dotenv_bool_accepts_on() {
        with_env_file("on", "TINA4_NO_BROWSER=on\nB=OFF\n", |p| {
            assert!(read_dotenv_bool_from(p, "TINA4_NO_BROWSER"));
            assert!(!read_dotenv_bool_from(p, "B"));
        });
    }

    #[test]
    fn installed_skills_refreshes_only_existing_targets() {
        let root = std::env::temp_dir().join(format!(
            "tina4-installed-skills-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        for (directory, skill) in [
            (".claude/skills", "tina4-js"),
            (".cursor/skills", "tina4-developer"),
        ] {
            let path = root.join(directory).join(skill);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join("SKILL.md"), "# Tina4\n").unwrap();
        }

        assert_eq!(installed_skills_targets(&root), vec!["claude", "cursor"]);

        // A Hermes install is picked up, and the shared ~/.agents/skills (Codex +
        // DeepSeek) is reported once, as `codex`.
        for directory in [".hermes/skills", ".agents/skills"] {
            let path = root.join(directory).join("tina4-js");
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join("SKILL.md"), "# Tina4\n").unwrap();
        }
        assert_eq!(installed_skills_targets(&root), vec!["claude", "codex", "cursor", "hermes"]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn parse_latest_tag_prefers_og_url() {
        // A faithful slice of GitHub's releases/latest page: the "Draft a new
        // release" template emits /releases/tag/*name BEFORE the canonical
        // og:url, so a first-match parse would return "*name". og:url wins.
        let html = r#"
            <a href="/tina4stack/tina4/releases/tag/*name">Draft a new release</a>
            <meta property="og:url" content="/tina4stack/tina4/releases/tag/v3.8.104" />
            <a href="/tina4stack/tina4/releases/tag/v3.8.104">v3.8.104</a>
        "#;
        assert_eq!(parse_latest_tag(html).as_deref(), Some("v3.8.104"));
    }

    #[test]
    fn parse_latest_tag_og_url_wins_over_an_earlier_real_tag() {
        // A stale/older real tag link appearing BEFORE the canonical og:url must
        // not win - og:url is authoritative for the latest published release.
        let html = r#"
            <a href="/x/y/releases/tag/v3.8.100">older</a>
            <meta property="og:url" content="/x/y/releases/tag/v3.8.104" />
        "#;
        assert_eq!(parse_latest_tag(html).as_deref(), Some("v3.8.104"));
    }

    #[test]
    fn parse_latest_tag_falls_back_past_placeholder() {
        // No og:url (a layout change): the *name placeholder must still be
        // skipped and the first real tag returned.
        let html = r#"
            <a href="/tina4stack/tina4/releases/tag/*name">New</a>
            <a href="/tina4stack/tina4/releases/tag/v3.8.104">v3.8.104</a>
        "#;
        assert_eq!(parse_latest_tag(html).as_deref(), Some("v3.8.104"));
    }

    #[test]
    fn parse_latest_tag_handles_bare_version() {
        // Framework-style bare tags (no leading v) are alphanumeric too.
        let html = r#"<meta property="og:url" content="/x/y/releases/tag/3.13.154">"#;
        assert_eq!(parse_latest_tag(html).as_deref(), Some("3.13.154"));
    }

    #[test]
    fn parse_latest_tag_none_when_absent() {
        assert_eq!(parse_latest_tag("<html>no releases here</html>"), None);
        // Only the placeholder present -> nothing real to return.
        assert_eq!(parse_latest_tag("/releases/tag/*name"), None);
    }
}
