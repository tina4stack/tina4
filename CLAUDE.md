# Tina4 CLI

Version 3.8.118 — Unified CLI for Python, PHP, Ruby, Node.js, and tina4-js projects.

## Build & Test

- Language: Rust (2021 edition)
- Build: `cargo build --release`
- Test: `cargo test`
- Install: `cargo install tina4` or download from crates.io
- Update: `cargo install tina4 --force`

## Commands

```
tina4 setup                      Guided menu: language + AI tool + projects folder +
                                 project name, then installs runtime/git/skills/AI tool
                                 (via Chocolatey/Homebrew), scaffolds the project with its
                                 own CLAUDE.md + .mcp.json. Claude Desktop (the default) and
                                 "none" get a "start it now?" prompt (`tina4 serve` → opens app
                                 + /__dev, and launches Desktop); Claude Code opens a real
                                 seeded session in the project.
                                 --dry-run = preview only. --skip-install = scaffold, no installs.
tina4 init [language] <name|path>  Scaffold a new project. Language is OPTIONAL — when
                                 omitted the first installed runtime is used
                                 (Python -> PHP -> Node.js -> Ruby), announced. A bare
                                 name is created in your configured projects folder;
                                 an explicit path (./app, /abs) is used verbatim.
tina4 serve [project]            Start dev server (file watcher + SCSS + browser). With a
                                 project name, cd into ./<name> (then the configured projects
                                 folder) and serve that project. Bare `tina4 serve` outside a
                                 project falls back to the configured projects folder: one
                                 project there → cd in + serve it; several → list them; none →
                                 guidance. cd into the resolved project happens automatically.
tina4 serve --production         Auto-install and use production server
tina4 serve --no-browser         Don't open browser on startup
tina4 serve --no-kill            Opt out of port takeover (sets TINA4_NO_TAKEOVER):
                                 a busy port is never reclaimed, even from this
                                 project's own dev server; the holder is left
                                 running and serve stops (TAKEOVER-DEC-03)
tina4 doctor                     Check installed languages/tools, ports, AND global
                                 Tina4 AI-skills currency (~/.claude, ~/.agents, ~/.cursor
                                 and ~/.hermes skills vs the latest published ref). Strictly READ-ONLY: it reports + suggests a
                                 refresh; it writes nothing and NEVER touches a project CLAUDE.md.
tina4 install <target>           Install a language runtime, tina4-js, or codeql (for tina4 codeql)
tina4 generate <what> <name>     Generate model, route, migration, middleware
tina4 migrate                    Run database migrations
tina4 test                       Run tests
tina4 lint [--fix]               Lint the project's src/. Forwarded to the framework
                                 CLI. Zero new dependency: runs the project's OWN
                                 linter if it has one (ruff / rubocop / eslint /
                                 phpcs — detected, never installed), else the
                                 runtime's built-in syntax check (py compile /
                                 ruby -c / node --check / php -l). Exit 0 clean,
                                 non-zero on findings (CI gate). --fix applies safe
                                 autofixes when the detected tool supports them.
tina4 routes                     List registered routes
tina4 metrics                    Report code-health top offenders (complexity, large files,
                                 low maintainability, missing test references, duplication).
                                 Flags: --top N, --json, --fail-on warn|error (CI gate),
                                 --fail-on-regression (ratchet CI gate), --path DIR|FILE,
                                 repeatable --exclude GLOB,
                                 --include-non-production, --no-history, and --suggest.
                                 RULE IDS (feature 141): every offender carries a stable,
                                 never-recycled rule_id and a remedy naming the refactoring
                                 move. A `kind` is the family; the rule_id names the exact
                                 case inside it. complexity splits by function length -
                                 TINA4-M001 (long method) vs TINA4-M002 (dense logic) - and
                                 duplication/large_file/too_many_functions/low_maintainability/
                                 no_test_reference/unparsed map to D010/S020/S021/S022/C101/
                                 U901. `--json` always carries rule_id + remedy; `--suggest`
                                 prints the remedy under each row (the default table is
                                 unchanged). The remedy names the MOVE (extract, unify, split),
                                 never a design pattern - intent a metric does not carry stays
                                 out of the engine. RUN HISTORY
                                 (3.8.80): each scan records .tina4-metrics.json in the
                                 scan root, and the next scan of the same scope reports a
                                 "Since last run" delta (offenders / duplicate lines / avg
                                 maintainability / avg complexity, marked better|worse, plus
                                 improved/regressed files). --json carries it under `delta`;
                                 --no-history reads and writes nothing. The history file
                                 retains full per-file metric snapshots for a bounded
                                 commit-friendly changelog; delete `.tina4-metrics.json`
                                 to clear it.
                                 REGRESSION GATE (3.8.95): `--fail-on-regression` exits 1
                                 when this scan is measurably WORSE than the committed
                                 `.tina4-metrics.json` baseline — a new offender file, more
                                 offenders on a file, a worse worst-case complexity on a file
                                 that still offends, or more duplicated lines — reusing the
                                 same "Since last run" classification so it never fails on
                                 movement the report calls clean/improved. It is READ-ONLY on
                                 the baseline (a check never advances the ratchet), so
                                 re-baselining is a deliberate plain `tina4 metrics` run whose
                                 `.tina4-metrics.json` you then commit. No baseline = nothing
                                 to gate (it warns and passes); cannot combine with
                                 --no-history. Independent of --fail-on; either may trip the
                                 exit. This is the structural CI gate wired across all four
                                 frameworks (ADR-0002); it is preferred over `--fail-on error`,
                                 whose absolute severity bar fires on inherent file-size
                                 maintainability and pre-existing sub-40 complexity.
                                 `--path` accepts any supported source directory or file;
                                 it does not require a Tina4 project. Use repeatable
                                 `--exclude` switches for project-specific generated or
                                 distributed trees (for example `**/public/js/**`).
                                 Tests/specs/declarations are excluded
                                 from production scoring by default. NATIVE +
                                 language-agnostic (ADR-0002, src/metrics.rs): scans SOURCE
                                 directly for Python/PHP/Ruby/TypeScript+JS/Rust/C/C++/Go via tree-sitter,
                                 with NO Tina4 project and NO running framework required.
                                 Shared CC/MI formulas and thresholds are locked against the
                                 retired Python engine on scope-neutral source. Nested callable
                                 boundaries are parity-locked across all eight languages.
                                 DRY: cross-file duplicate detection via AST-shape hashing
                                 (Baxter-style), language-agnostic so it covers all eight
                                 languages through one code path. Finds Type-1 (exact)
                                 clones plus consistent identifier and numeric/boolean
                                 literal renaming (Type-2); comments are ignored. JSON
                                 duplication groups include every occurrence's file and
                                 start/end line. Since
                                 3.8.80 a string/template literal's CONTENT is folded into
                                 the shape hash, so two unrelated big string blobs that
                                 share the same ${...} interpolation skeleton no longer
                                 collide as a phantom clone (identical strings still match).
                                 Executable Python docstrings remain significant. Type-3/4
                                 are NOT detected. `has_referencing_test` is a parsed-reference
                                 signal, explicitly not test execution or coverage.
                                 PARSE-HEALTH GUARD: a file the engine cannot read is
                                 REFUSED, never reported and never silently dropped. Two
                                 reasons trigger it, both per file: under 95% of lines
                                 parsing cleanly, or an AST nesting deeper than 800 levels
                                 (which used to abort the whole scan with a stack
                                 overflow). A refused file is excluded from every average,
                                 listed under `unparsed` in --json, counted as
                                 `files_refused` in the summary, and raised as a `warn`
                                 offender so --fail-on warn goes red on it.
tina4 codeql                     Run CodeQL locally as a pre-check, matching CI's GitHub
                                 "default setup (extended)" scan (the per-language
                                 security-extended suite) over JS/TS, Ruby, Python and
                                 GitHub Actions — so findings show BEFORE CI. Needs the
                                 codeql CLI (`brew install codeql`, then
                                 `codeql pack download codeql/javascript-queries
                                 codeql/ruby-queries codeql/python-queries
                                 codeql/actions-queries`). Auto-detects the project
                                 language (+ actions when .github/workflows exists);
                                 override with repeatable --language, skip workflows with
                                 --no-actions, scan elsewhere with --path. Creates a
                                 throwaway DB per language, analyses the security-extended
                                 suite, prints findings grouped by rule id + file:line, and
                                 EXITS WITH THE FINDING COUNT so it gates a pre-push hook:
                                 `tina4 codeql || { echo "CodeQL findings"; exit 1; }`.
                                 PHP is skipped (no CodeQL support; CI uses Semgrep). Faithful
                                 to CI: it only flags source→sink taint flows, not a grep.
                                 Cost is DB creation (actions/ruby/python seconds; a full
                                 JS/TS monorepo a few minutes), so it is a pre-push / on-demand
                                 check, not pre-commit.
tina4 scss                       Compile SCSS files
tina4 ai                         Detect AI tools and install context
tina4 skills [target]            Install/refresh the Tina4 AI skills. Targets:
                                 claude (~/.claude/skills), codex (~/.agents/skills),
                                 cursor (~/.cursor/skills), hermes (~/.hermes/skills),
                                 deepseek (~/.agents/skills - the same dir as codex),
                                 all (every dir, each written ONCE). Omit for a menu.
tina4 deploy <target> [--runtime R]
                                 Generate deployment scaffolding: docker, systemd,
                                 nginx, cpanel. --runtime is PHP-only and picks the
                                 docker image's server: cli (default, the framework's
                                 own forking server), fpm (nginx + php-fpm, fresh
                                 process state per request), or swoole (openswoole,
                                 app stays resident). Each writes its own companion
                                 files: server.php for swoole, nginx.fpm.conf +
                                 docker-entrypoint.fpm.sh for fpm. --runtime on a
                                 non-PHP project is REFUSED, not ignored.
tina4 update                     Self-update the binary
tina4 uninstall [--dry-run] [--yes]
                                 Remove everything tina4 put on this machine: the
                                 config + credentials, the installed AI skills (the
                                 tina4-* folders + .tina4-skills-ref marker across
                                 ~/.claude, ~/.agents, ~/.cursor, ~/.hermes), and the binary
                                 itself. Lists every target first and asks before it
                                 removes anything. --dry-run only reports; --yes skips
                                 the prompts. The current project's ./.tina4,
                                 .tina4-metrics.json and .tina4-docs are offered as a
                                 separate, explicit opt-in - no filesystem-wide search.
```

## Windows `tina4 setup` — the "drops to the prompt" symptom (RESOLVED in 3.8.40)

**Root cause (confirmed from a real Windows screenshot, 3.8.39):** the installer
is run as `irm https://tina4.com/install.ps1 | iex`. That makes the PowerShell
host's stdin the *download pipe* — already at EOF. `install.ps1` then chained
straight into `& "$dest" setup`, an interactive wizard. With stdin dead, every
prompt silently defaulted and then the UAC elevation fired from a
non-interactive context and failed → `exit 1` → install.ps1's catch printed
"Setup didn't finish." No menu ever appeared.

**Fix (3.8.40), two parts:**
1. **`install.ps1` / docs-site copy** no longer auto-launch setup. It installs
   the binary and prints `Next step — run: tina4 setup`. The user runs it in
   their own fresh terminal, where stdin is a real console.
2. **`setup.rs` has a stdin-TTY guard** (`io::stdin().is_terminal()`): a
   non-interactive stdin prints "Setup is interactive — open a new terminal and
   run: tina4 setup" and exits **0** (not a scary failure). The elevated re-run
   (`TINA4_SETUP_ELEVATED`) and `--dry-run` / `--skip-install` are exempt.

`install.sh` was already correct — it runs `tina4 setup < /dev/tty`, so the Mac
`curl | sh` flow keeps its single-console auto-launch. The TTY guard passes
there because `/dev/tty` is a terminal.

**Historical handoff detail (the elevation design, still in place):**

**macOS is the reference flow and works end-to-end** (verified): `tina4 setup`
asks the menu in-console → scaffolds the project → `uv sync` → `tina4 serve`
returns HTTP 200. Mac never elevates, so it all happens in one console. Match
this single-console experience on Windows.

**The Windows symptom (reported by Andre):** `tina4 setup` prints "Starting
setup…" then **drops straight back to the prompt** — the wizard never appears.

**Root cause:** `choco install` needs Administrator. The old code elevated
*before* the menu and relaunched the whole wizard into a **new elevated window**
via `Start-Process -Verb RunAs`, exiting the original console → looks like it
"just dropped to the prompt", and the menu is stranded in a window you may not
see (or the relaunch was declined/failed).

**What's already done (v3.8.38, in `src/setup.rs`):**
- The menu (`choose_language`/`choose_ai`/`choose_projects_dir`/name) now runs
  **in the user's console first** — `elevate_for_install()` is called only
  *after* the answers are collected (was `ensure_admin_windows()` up front).
- Elevation passes the answers to the elevated re-run via env
  (`TINA4_SETUP_ELEVATED` + `TINA4_SETUP_LANG`/`_AI`/`_DIR`/`_NAME`); the
  elevated instance reads them in `elevated_answers()` and skips the menu.
  `pause_if_elevated()` holds the elevated window open at the end.
- Installers (`install.ps1`/`install.sh`) print the `tina4 setup` command list
  before launching setup + a "run tina4 setup again" hint on non-zero exit.
- Verified under Wine: `--dry-run` shows the menu; the elevated re-run
  (env answers set) skips the menu and uses the passed lang/dir/name. **Wine
  can't exercise real UAC, so the actual elevation path is UNVERIFIED.**

**Still to confirm / likely finish on a real Windows box:**
1. Does `tina4 setup` (non-admin) now show the menu in-console before any UAC?
   Run `tina4 --version` first to be sure you're on **3.8.38** (a stale
   `tina4` earlier on PATH was a prime suspect).
2. `is_admin_windows()` uses `net session` — confirm it correctly reports
   non-admin on the user's box (Wine false-positives admin).
3. Preferred design (mirror Mac's single console): instead of relaunching the
   whole wizard elevated, keep the **wizard + scaffold in the user's console**
   and elevate **only the Chocolatey install** as a short `Start-Process
   -Verb RunAs -Wait` sub-step that returns control to the original console.
4. Test paths: `tina4 setup --dry-run`, `tina4 setup --skip-install` (both skip
   elevation), then the real `tina4 setup`.

**AI default (3.8.43+): Claude Desktop.** The guided setup targets new /
non-terminal users, so the menu defaults to Claude Desktop (option 1); Claude
Code is option 2. The Desktop/none path ends with a "Start it now?" prompt that
runs `tina4 serve` and opens Desktop via its resolved launcher
(`claude_desktop_exe()` — %LOCALAPPDATA%\AnthropicClaude\claude.exe, never bare
`claude` on PATH). The Claude Code path still launches a seeded session:
`claude "<FIRST_PROMPT>"` in the project dir (`whats_next()`), resolving the
binary via `which::which("claude")` and — because on Windows `claude` is a
`.cmd`/`.ps1` shim `Command::new` can't spawn directly — running it through
`cmd /C <resolved-path> "<prompt>"` on Windows, bare path elsewhere.
- **`open_ide()` is opened AFTER the "Start it now?" prompt** (Desktop/none
  path) so the GUI no longer steals terminal focus before the prompt prints.
- **Per-project `.mcp.json`** (`write_project_mcp_json`) wires Claude Code to the
  project's live `/__dev/mcp` tools (port per language).
- **`tina4 serve <project>`** resolves `./<name>` then the configured projects
  folder, `cd`s in, and serves.

## Key Architecture

- Auto-detects project language from app.py/index.php/app.rb/app.ts
- **Sole file watcher** for the Tina4 stack (notify crate). Watches
  `src/`, `migrations/`, `.env`. On a meaningful change it POSTs
  `/__dev/api/reload` to the running framework server — it does NOT
  restart the server. The framework broadcasts the reload signal to
  connected browsers via WebSocket (`/__dev_reload`) with a polling
  fallback (`GET /__dev/api/mtime`).
- **Event filter** (see `src/watcher.rs`): drops Access / Metadata-only
  events; ignores `__pycache__`, `.git`, `.venv`, `node_modules`,
  `vendor`, `dist`, `target`, `logs`; ignores `.log`, `.db`, `.db-wal`,
  `.db-shm`, `.sqlite`, `.tmp`, `.swp`, `.pyc` files; does a real mtime
  check to defeat overlayfs / polling-mode spurious events.
- SCSS compilation via grass crate (zero-dep, no sass/node required)
- **AI-skills currency check** (`doctor.rs`): `install-skills.sh`/`.ps1` record the
  ref they installed in a GLOBAL marker under each target
  (`~/.claude/skills`, `~/.agents/skills`, `~/.cursor/skills`, `~/.hermes/skills`
  → `.tina4-skills-ref`) and, beside it, the checksums of what they wrote
  (`.tina4-skills.sha256`, the record `tina4 skills` compares against to spot an edited
  skill - every installer must write it); `tina4 doctor` reads the ref markers, fetches the current
  pinned ref from the same installer (`https://tina4.com/install-skills.sh`, so
  "latest" equals what a refresh installs), and reports Claude / Codex + DeepSeek /
  Cursor / Hermes separately (current / update-available / offline / not-recorded).
  Targets: `tina4 skills claude|codex|cursor|hermes|deepseek|all` - the target
  table is `TARGETS` in `src/skills.rs`. `deepseek` (DeepSeek Deep Code CLI) and
  `codex` share `~/.agents/skills`, so `all` deduplicates and writes it once. The path is read-only (curl for the ref,
  no HTTP-client dep) and a refresh only ever writes the chosen home skills dir —
  never a project's CLAUDE.md, AGENTS.md, or repo-local `.cursor/skills` entrypoints.
  The classifier + ref parser are pure and unit-tested.
- Port auto-increment if default port is in use
- Cross-platform: macOS, Linux, Windows (ANSI fallbacks for cmd.exe)
- Default ports: PHP 7145, Python 7146, Ruby 7147, Node.js 7148
- **Child supervision + clean shutdown.** `serve` runs the language dev
  server as a child in its OWN process group (`setpgid`), so a stale tree
  can be group-killed (avoids EADDRINUSE). Because the child is in its own
  group, a signal to the CLI never reaches it on its own. The shutdown
  handler (`ctrlc` with the `termination` feature: SIGINT, SIGTERM, SIGHUP)
  explicitly `killpg`s the whole `npx -> tsx -> node` (or `uv -> python`,
  `bundle -> ruby`) tree. Without this the Node `npx -> tsx -> node` chain
  leaked one orphaned `node app.ts` per shutdown. SIGKILL (-9) stays
  uncatchable, so that one case still reparents to init. The watcher does
  NOT respawn the child on edits (it hot-reloads in-process); the respawn
  loop is dormant and kept only for crash detection.

## Dependencies

- clap: CLI argument parsing
- colored: Terminal colors
- notify: File system watcher
- grass: SCSS compiler
- which: Binary lookup
- ctrlc: Signal handling
- tree-sitter + tree-sitter-python / -php / -ruby / -typescript / -rust / -c / -cpp / -go: real
  per-language AST parsing for the native `tina4 metrics` engine (ADR-0002,
  src/metrics.rs). These grammar crates add ~6MB to the release binary (the C
  parsers); accepted for accurate cross-language complexity/MI. Core frameworks
  stay zero-dep — this is the Rust CLI, and Carbonah already sets the tree-sitter
  precedent in-house.
  `-rust` was added so the engine can measure its own implementation language;
  it cost +1.07MB (8.68MB -> 9.75MB, measured on macOS arm64, release profile).
  There is deliberately NO Pascal/Delphi grammar: the only published crate
  (tree-sitter-pascal 0.10.2) cannot parse Delphi 10.3+ inline loop variables and
  leaves 51.5% of the real tina4delphi corpus unparsed, so `.pas` is not claimed
  rather than reported wrong.
  `-c` and `-cpp` (both MIT, +4.10MB: 13.49MB -> 17.59MB, macOS arm64 release) were measured against the Firebird engine source
  before being wired in: 3.77% of lines in a parse-error region, 0.37% in the
  files the parse-health guard accepts (plan/metrics-c-cpp.md). `.c` uses the C
  grammar; `.h`/`.hpp`/`.cpp`/`.cc`/`.cxx` the C++ one; gpre `.epp` is not claimed.
  `-go` (MIT, ABI 14, +0.21MB: 15.03MB -> 15.24MB, Windows x64 release) claims `.go`. Coupling is per package: an
  import resolves through go.mod's `module` line to every non-test `.go` file in
  that directory; `_test.go` is test source, `testdata/` is never scanned, `.pb.go`
  is generated. Parse damage on a real Go corpus is NOT yet measured - none was
  available when it landed (plan/metrics-go.md).

## Links

- crates.io: https://crates.io/crates/tina4
- GitHub: https://github.com/tina4stack/tina4
- Website: https://tina4.com

## Distribution (package managers)

The CLI ships through package managers as well as the `install.sh`/`install.ps1`
one-liners and `cargo install tina4`. Every channel feeds from the SAME GitHub
Release artifacts (binaries + `SHA256SUMS`), so there is one release pipeline:

- **`.deb` (amd64 + arm64)** is built and attached during the release by
  `release.yml`'s `release-assets` job (`cargo deb --no-build` over the just-built
  glibc binaries; metadata is `[package.metadata.deb]` in `Cargo.toml`).
- **Scoop / Homebrew / Chocolatey / winget** are thin manifests in `packaging/`
  and `homebrew/`, kept current by `.github/workflows/release-published.yml`,
  which renders them from the published tag + `SHA256SUMS`
  (`scripts/render-manifests.sh` - one source of truth) and pushes each channel.
  Each channel skips until its secret exists.

Authoritative guide (install commands, one-time per-channel setup, secrets):
**`packaging/README.md`**. A hosted `apt.tina4.com` repo for `apt-get install
tina4` is a documented follow-up there.

## Releasing the skills installer (install-skills.ps1 is EV-signed)

`install-skills.ps1` is a repo tree file served to users at a tag (raw
githubusercontent + the tina4.com shim), and BOTH the CI gate
(`.github/workflows/ci.yml`) and the runtime shim require a VALID Code Infinity
Authenticode signature. It is marked `binary` in `.gitattributes` so its exact
signed bytes survive commit/checkout.

RULE: any edit to `install-skills.ps1` (e.g. bumping the default
`TINA4_SKILLS_REF` when the skills change) INVALIDATES the signature. Re-sign it
in the SAME change or CI goes red and the Windows installer fails its own
signature check:

  1. Open SimplySign Desktop and log in (mounts the Code Infinity EV cloud card).
  2. `pwsh ./scripts/sign-installers.ps1`   (signs + verifies in place; guards it is the Code Infinity cert)
  3. `git add install-skills.ps1`, commit, then (re)create the skills tag
     `3.13.NNN` on THIS repo at the signed commit.

`install-skills.sh` needs no signature. The tina4.com entry-point shims live in
`tina4-documentation/docs/public/install-skills.{sh,ps1}` and pin the tag to
fetch, so bump those to the new skills tag too. The CLI `.exe` is signed
separately at release by `scripts/sign-release.ps1`.

## First Principle: Documentation Matches Code Reality

**This rule overrides everything else in this file.**

Every command, env var, method, class, or feature mentioned in any
documentation file (`*.md` in this repo, or any tina4-book chapter,
or `tina4-documentation/docs/`) MUST exist in code. No exceptions.
No "we'll build it later" entries. No Laravel/Rails-style commands
that look right but don't exist. No env vars that the framework
doesn't actually read.

When you add a doc reference, add the implementation in the same PR.
When you remove a feature, remove every doc reference in the same PR.
When you find drift, fix it both ways: build the real thing OR delete
the doc.

The `tina4-documentation/scripts/audit-truth.py` script is the source
of truth. It runs as a CI gate (`audit-truth.yml`) on every PR — the
build fails on CLI drift. Run it locally before pushing if you've
touched docs:

```bash
cd /path/to/tina4-documentation
python3 scripts/audit-truth.py --strict
```

If you're unsure whether something exists, run `tina4 <command> --help`
or grep the framework source. Don't guess.
