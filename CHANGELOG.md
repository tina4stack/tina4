# Changelog

## Unreleased

### Fixed
- `tina4 routes`, `tina4 test` and every other command handed to the framework
  CLI work on Windows for Node and Ruby projects. The CLI spawned `npx` and
  `bundle` by bare name, but on Windows those are `npx.cmd` and `bundle.bat`,
  which Rust's process spawn never finds, so the command stopped with
  "Failed to run npx tina4nodejs routes: program not found". The launcher is now
  resolved to its full path first, the same way `tina4 serve` already resolves
  `php` and `node`. This also fixes the global `tina4ruby` / `tina4nodejs`
  fallbacks and `tina4 install ruby` installing Bundler through `gem`.
- The skills install scripts (`install-skills.sh`, `install-skills.ps1`) record
  what they installed in `.tina4-skills.sha256`, as `tina4 skills` does. Without
  it, the next `tina4 skills` backed up every skill although nothing had been
  edited. On a machine that only ever used the scripts, it missed a real edit and
  overwrote it with no backup. (tina4stack/tina4#182)

## 3.8.118 - 2026-12-07

### Added
- `tina4 metrics` measures C and C++. It reports complexity, function names
  (including methods, operators, conversions and templates), Halstead volume,
  coupling through `#include`, test detection and lines of code. A file the
  grammar can't parse cleanly is refused and listed, rather than scored on a
  damaged tree. (tina4stack/tina4#175)
- `tina4 metrics` measures Go. Methods are named the way Go prints them
  (`(*Store).Get`), imports resolve through every `go.mod` in the tree and
  through GOROOT's standard library, and `_test.go` files, `testdata/`,
  `.pb.go` and generated files are left out. (tina4stack/tina4#176)

### Changed
- Halstead volume is counted the same way in every language. Python had its own
  walk, so the same function scored 12 in Python and 31 in Ruby, PHP and
  TypeScript. Python files now score a little lower on maintainability, in line
  with the rest. (tina4stack/tina4#177)
- The `<` and `>` around type and template arguments (`vector<int>`, `Vec<T>`,
  `Map<K, V>`) no longer count as comparison operators. (tina4stack/tina4#177)
- A Go file's outgoing coupling counts the packages it imports, not their
  files. (tina4stack/tina4#177)
- Python `match` and PHP `match` count one decision per arm. (tina4stack/tina4#176)
- The regression gate tracks which offenders changed, not only how many, so a
  function getting worse behind one that got better no longer passes.
  (tina4stack/tina4#176)

### Fixed
- Lines of code in the brace languages come from the parse tree. A licence
  header whose lines don't start with `*` no longer counts as code, `*p = 1;` is
  no longer read as a comment, and blank lines inside a multi-line string are
  not code. (tina4stack/tina4#176)
- Tests sitting beside the code (`foo_test.cc`, `foo_test.go`) are found, and a
  scan no longer borrows the working directory's `tests/` folder.
  (tina4stack/tina4#176)
- Rust `self::` and `super::` imports resolve from the file's module, not its
  folder. (tina4stack/tina4#176)
- Only the first arm of `#ifdef ... #else` counts, since a build compiles one.
  (tina4stack/tina4#176)
- Symlinked files and folders are skipped, so a link back to a parent no longer
  recurses and a linked file isn't reported as its own clone.
  (tina4stack/tina4#176)
- `serde_json` 1.0.157 for RUSTSEC-2026-0649 and RUSTSEC-2026-0650.
  (tina4stack/tina4#175)

## 3.8.117 - 2026-12-02

### Fixed
- `tina4 codeql` finds the languages in an app kept in subfolders, and reads
  them from `--path` when one is given. It only looked at the top of the
  current folder, so a project with its code one level down was never scanned
  and nothing said so. When it finds no source language it now warns that only
  the workflows will be scanned. A language whose CodeQL database or analysis
  fails now fails the run (exit 2 when there are no findings), so a pre-push
  gate no longer passes a scan that did not happen. (tina4stack/tina4#166,
  tina4stack/tina4#167, tina4stack/tina4#168)
- The `tina4 deploy` Dockerfiles match the framework images: PHP runs on the
  non-thread-safe `php:8.6-nts-alpine3.23` with mbstring, Ruby on 4.0, Python
  on 3.13 and Node.js on `node:24-alpine3.23`, every base pinned by digest. The
  Ruby image starts again - it compiled puma at start and refused to serve
  without the `Gemfile.lock` the build had written. PHP-FPM and Swoole stay on
  PHP 8.4, and the templates say why. (tina4stack/tina4#170)
- The CLI image release step takes its binaries from the GitHub Release itself,
  checked against `SHA256SUMS`, so approving it late no longer fails on expired
  build artifacts. (tina4stack/tina4#165)

## 3.8.116 - 2026-11-24

### Fixed
- `tina4 update` and `tina4 skills` no longer give up on a slow connection.
  The skills install stopped 60 seconds after it STARTED, whatever it was
  doing, so a healthy install of 99 files failed near the end with nothing
  installed. Each download now has its own limit (it fails after 30 seconds
  with no data; `TINA4_SKILLS_STALL_TIMEOUT` overrides it), files download six
  at a time, and the latest-ref lookup is bounded too. A real install takes
  about 5 seconds. When an install does fail, the hint says
  `tina4 skills <target>`, which works from any directory; it said `tina4 ai`,
  which needs a project. (tina4stack/tina4#160, tina4stack/tina4#161)
- `tina4 init ruby` writes `gem "sqlite3", ">= 2.10.2"`. sqlite3-ruby 2.10.1
  and earlier truncate a SQL string of 4 GiB or more (CVE-2026-128084); the
  scaffold left the driver unpinned. (tina4stack/tina4#162)
- Two `serve` environment tests could read their dump file before it was
  written and fail on CI; the stub now renames a finished file into place.
  (tina4stack/tina4#162)

## 3.8.115 - 2026-11-17

### Added
- `tina4 skills hermes` and `tina4 skills deepseek` install the Tina4 skills
  for Hermes Agent (`~/.hermes/skills`) and DeepSeek Deep Code
  (`~/.agents/skills`, the folder Codex reads too). `all` now includes
  `~/.hermes/skills`, `tina4 update` refreshes a Hermes install it finds, and
  `tina4 doctor` reports Hermes beside Claude, Codex + DeepSeek, and Cursor.
  The skills validator enforces Hermes's limits (description, size, name).
  (tina4stack/tina4#152)
- The skills installers serve the 3.13.164 skills: `tina4-test-plan` is new,
  and `tina4-maintainer` gains the seven references its split added. Both
  install scripts take the `hermes` and `deepseek` targets too.
  (tina4stack/tina4#154)

### Fixed
- The `tina4-cli` skill is rebuilt from the client's own command definitions,
  so every command and flag it lists exists. (tina4stack/tina4#151)
- Dependency advisories: quinn-proto 0.11.19, quinn-udp 0.5.16, rustix 1.1.6.
  (tina4stack/tina4#153)
- The release workflow signs off the package-manager manifests commit, so its
  pull request passes the DCO check. (tina4stack/tina4#155)
- Publishing this release puts a `v` tag back on top of `releases.atom` after
  the bare `3.13.164` skills tag, as 3.8.113 did for 3.13.156.

## 3.8.114 - 2026-11-02

### Added
- `tina4 skills` / `tina4 update` now back up a skill you have edited instead of
  overwriting it. Each install records a checksum manifest of what it wrote
  (`.tina4-skills.sha256`, beside the existing `.tina4-skills-ref` marker); the
  next refresh compares the installed files against it, and a skill whose files
  no longer match - an edit, a deletion, or a file you added - is copied aside to
  `.<skill>.tina4-backup-<stamp>` (dot-prefixed, so coding tools skip it) before
  the new version is swung into place. The backup path is printed so you can find
  it. A clean skill is replaced as before, with no backup. A target written by an
  older client has no manifest yet, so the first refresh records one without
  guessing at edits; every refresh after that is precise. (tina4stack/tina4#108)

## 3.8.113 - 2026-11-02

### Fixed
- Maintenance release that restores the `releases.atom` ordering after the
  3.13.156 skills tag. The skills installer's jsDelivr/raw fallbacks fetch
  `tina4/<ref>/skills.sha256` from a bare framework tag on this repo, so the
  3.13.156 release pushed a bare `3.13.156` tag here - which then topped the atom
  feed. `tina4 update` on CLI 3.8.104 (pre-3.8.106, which still takes the first
  `/releases/tag/` link as the latest CLI) therefore reported "Latest: 3.13.156"
  and 404'd on every binary asset. Publishing this `v3.8.113` release puts a `v`
  tag back on top so those installs update cleanly again. No CLI behaviour
  change. (tina4stack/tina4#142)

## 3.8.112 - 2026-10-29

### Fixed
- `tina4 init python` now scaffolds pytest as a dev dependency
  (`[dependency-groups] dev = ["pytest"]`), so `tina4 test` runs on a brand-new
  app. The Python generators write pytest tests under `tests/`, but the scaffold
  declared only `tina4-python`, so `tina4 test` died with "No module named
  pytest" until a manual `uv add --dev pytest`. `uv sync` (which `init` runs)
  installs the dev group by default (PEP 735). PHP/Ruby/Node.js generators do
  not write user-project tests, so this is Python-only. (tina4stack/tina4#133)

## 3.8.111 - 2026-10-29

### Changed
- `tina4 init <name>` with no language now picks the first installed runtime —
  Python -> PHP -> Node.js -> Ruby — and announces it ("No language given —
  using python (first installed runtime)."), instead of silently defaulting or
  prompting. `tina4 init zoo` on a box with only Ruby makes a Ruby project. An
  explicit language (`tina4 init ruby zoo`) is unchanged; the interactive picker
  is kept only as the fallback when no runtime is on PATH. Ships alongside the
  3.8.110 projects-folder fix (a bare name is created in the configured projects
  folder).

## 3.8.110 - 2026-10-29

### Fixed
- `tina4 init <lang> <name>` scaffolds a BARE project name inside the configured
  projects folder (the same place `tina4 serve <name>` and `tina4 setup` resolve
  it), instead of the current directory. An explicit path — one with a separator,
  an absolute path, or a leading `.` (`./app`, `../app`, `/abs/app`) — is honoured
  verbatim, and with no projects folder configured the name is still taken
  relative to the current directory, so existing invocations are unchanged.

## 3.8.108 - 2026-10-26

### Fixed
- `tina4 serve` now resolves the `php`/`ruby` (and node/npx/bundle) interpreter
  reliably on Windows. 3.8.107 (#120) routed resolution through `which`, but the
  `which` crate can return `Err` on Windows for a program `where` finds (a PATH
  entry it parses differently, a PATHEXT it does not read) — and the fallback was
  the BARE name, which Rust's `Command` resolves relative to the current
  directory, so `tina4 serve` still worked in a normal checkout but failed in a
  linked git worktree (#127). On a `which` miss, Windows now does what `where.exe`
  does — a PATH + PATHEXT walk returning a FULL path, which spawns identically
  from any directory — before falling back to the bare name. POSIX is unchanged.
  A not-found spawn error now also points at PATH instead of a bare
  "program not found". (tina4stack/tina4#127, follow-up to #120)

## 3.8.107 - 2026-10-26

### Fixed
- `tina4 serve` resolves the `php` and `ruby` interpreters through `which`
  (like `node` already did) instead of spawning a bare `Command::new("php")` /
  `Command::new("ruby")`. A bare name fails to launch on Windows and inside a
  git worktree where the interpreter is not on the process's login PATH, so
  `tina4 serve` could not start a PHP (or non-Gemfile Ruby) project there. Falls
  back to the bare name when the interpreter is not on PATH, so POSIX behaviour
  is unchanged. (tina4stack/tina4#120)

## 3.8.106 - 2026-10-26

### Fixed
- `tina4 update` and the `install.sh` one-liner now resolve the latest release
  from GitHub's `releases/latest` redirect instead of the `releases.atom` feed.
  The atom feed lists every pushed TAG, so during the window between tagging a
  release and signing-and-publishing it, the still-unpublished DRAFT tag was
  returned as "latest" and every `tina4 update` tried to download assets that
  do not exist yet (HTTP 404). `releases/latest` is served from github.com (so
  it keeps the 3.8.104 fix for api.github.com's 60-request/hour rate limit) and
  GitHub excludes drafts and prereleases from it, so a tagged-but-unpublished
  draft can never break updates again. The tag is read from the resolved page's
  canonical `og:url`, guarded so the `*name` draft-form placeholder is skipped.

## 3.8.105 - 2026-10-25

### Changed
- `tina4 init js` and `tina4 serve` build with esbuild, not Vite. The scaffold no
  longer emits a Vite project (`vite`/`vitest`/`jsdom`/`vite.config.ts`); it
  generates an esbuild project driven by the `tina4js` CLI (`tina4js dev` /
  `tina4js build`), with a hand-written route barrel (esbuild has no
  `import.meta.glob`) and no `import.meta.env`. `tina4 serve` runs `tina4js dev`
  (esbuild dev server + live-reload) instead of the Vite dev server; `tina4 doctor`
  checks for esbuild, and project detection reports esbuild on port 3000. Pairs
  with tina4-js 1.7.5. (tina4stack/tina4-js#33)

### Internal
- `sign-mac.sh` falls back to a direct PE signature-presence check when
  `osslsigncode verify` aborts on macOS, so a release is not blocked after jsign
  has already signed (fails closed if no signature is embedded).

## 3.8.104 - 2026-10-23

### Fixed
- `tina4 update` and `install.sh` resolve the latest release from the releases
  atom feed instead of the GitHub REST API. api.github.com's unauthenticated
  limit is 60 requests/hour per IP, so a user behind a shared or NAT'd IP - or
  who had just run a handful of `tina4` commands - saw "Could not check latest
  version" (and a fresh install could fail) even when an update existed. The atom
  feed is a small static document served from github.com and is not rate-limited;
  the binary download already used the non-API `releases/download/<tag>/` path,
  so only version resolution moved. install.sh now picks the right asset by
  probing its download URL rather than reading the API's asset list.

## 3.8.103 - 2026-10-21

- feat(android): on Termux the installer provisions the project runtime with `pkg` - `tina4 init` and `tina4 doctor` detect Termux and reach for `pkg install` (python, php, ruby, nodejs) instead of the Linux package managers that Termux has no room for, so a fresh phone sets up without a single manual step.
- feat(release): ship a native `tina4-android-amd64` (x86_64) build alongside the arm64 one, so the Android emulator, Chromebooks and x86 tablets run the client under Bionic rather than falling back to a musl binary their loader rejects (#103).

## 3.8.102 - 2026-10-19

- feat(metrics): `tina4 metrics` now carries a stable rule id and a concrete remedy on every finding, and `--suggest` prints the refactoring suggestion for each offender instead of only the symptom. Feature 141, slice A (#66).

## 3.8.101 - 2026-10-18

- fix(release): the Android (Termux) and iSH (iOS) assets now build and ship. The 3.8.100 release pipeline could not produce `tina4-android-arm64` - the workflow read the NDK path from `ANDROID_NDK_LATEST_HOME`, empty on current `ubuntu-latest` runners, so cargo-ndk aborted the whole run. The path is now resolved in the shell from `$ANDROID_NDK_ROOT`. The client binary is unchanged from 3.8.100; this is the build that actually carries the Android and iSH assets.

## 3.8.100 - 2026-10-18

- feat(install): Termux (Android) and iSH (iOS) are first-class. On Android the installer fetches a native, position-independent `tina4-android-arm64` build (built via the NDK, API 24) into `$PREFIX/bin` - the static musl binary that Android's loader rejects with `unexpected e_type: 2` is never used; on iSH it installs the static i686 musl build. Both self-update in place (#91).
- fix(env): a UTF-8 byte order mark at the start of a `.env` file no longer hides the first variable (#89).
- fix(install): the PHP install hint points at `tina4stack/tina4php`, the published Composer package (#87).
- serve: forwards `TINA4_PORT` and `TINA4_HOST` to the framework.

## 3.8.99 - 2026-10-15

- feat(cli): `tina4 uninstall` removes everything the client put on the machine - the config and credentials, the installed Tina4 AI skills across Claude, Codex and Cursor, and the binary itself. It lists every target first and asks before it removes anything; `--dry-run` only reports and `--yes` skips the prompts. The current project's own `.tina4/`, `.tina4-metrics.json` and `.tina4-docs` are a separate, explicit opt-in, so an uninstall never searches the rest of the filesystem (#84).
- refactor: a code-quality batch across the metrics engine, doctor, watcher and serve supervision - import resolution, Halstead scoring and filesystem-event handling split into focused helpers, and the dead respawn machinery removed - with no behaviour change (#73-#83).

## 3.8.96 — 2026-10-04

- fix(skills): `tina4 skills` / `tina4 update` now install the CURRENT published skills. The native installer carried a hardcoded 8-skill list and a baked `3.13.138` ref, so it could neither advance to a newer ref nor install a newly added skill - it attempted an 8-skill install against the 9-skill `3.13.146` ref and failed checksum. It is now data-driven: the ref is resolved from the served `install-skills.sh` (so a skills release reaches `tina4 update` with no CLI release), and the exact file set is derived from the published `skills.sha256` manifest (any skills, any one-level-nested references). CDN-fallback repo routing is a rule, not a list, so a new skill needs no change here and a wrong guess only loses the fallback, never the primary tier. Guards added so the installer can never again drift from the manifest (#60).

## 3.8.95 — 2026-09-30

- feat(metrics): `tina4 metrics --fail-on-regression` — a ratchet CI gate that exits 1 when a scan is measurably worse than the committed `.tina4-metrics.json` baseline: a new offender file, more offenders on a file, a worse worst-case complexity on a file that still offends, or more duplicated lines. It reuses the same "Since last run" classification, so it never fails on movement the report already prints as clean or improved. It is read-only on the baseline — a check never advances the ratchet, so re-baselining stays a deliberate plain `tina4 metrics` run you then commit — warns and passes when there is no baseline, and cannot combine with `--no-history`. Preferred over `--fail-on error` for a cross-framework gate, whose absolute severity bar fires on inherent file-size maintainability and pre-existing sub-40 complexity (#55).

## 3.8.94 — 2026-09-29

- fix(deploy): the generated deploy images pin every base image by digest, run as a non-root user, and stop baking secrets into layers. A build no longer carries a `latest` tag it cannot pin down, and a secret handed in at build time won't survive into the shipped image (#42).
- fix(release): self-update now verifies each download against its checksum before it swaps the binary, and refuses a downgrade instead of walking backwards. When Windows signing runs it patches only the signed exe's checksum line and leaves the others alone. The publish jobs wait behind a protected `release` environment (ADR-0081) (#40).
- fix(installers,scaffold): installs fail closed — the installer checks the checksum first and only then promotes the download into place. Each scaffold now writes its own random `TINA4_SECRET` instead of a shared placeholder, so a fresh project can't ship the same guessable secret as every other one (F8) (#41).
- fix(lint): the async-route lint flags a synchronous database call inside an `async` route (ADR-0074), the thing that actually blocks the loop, instead of the old heuristic that just demanded every handler be async (#39).
- chore(packaging): sync the Scoop, Homebrew, Chocolatey, and winget manifests to the release (#51).

## 3.8.93 — 2026-09-28

- fix(skills): the AI-skills install/refresh now runs fully in-process (native Rust: fetch + `ring` SHA-256 verify + direct writes) instead of shelling out to PowerShell to `iex` a downloaded script. On Windows that PowerShell-download-execute shape from a freshly-updated binary was blocked by Defender/ASR with `os error 225` ("the file contains a virus or potentially unwanted software"), which broke `tina4 update`'s skills refresh; the tina4 binary itself was always correctly EV-signed. No new crates.
- fix(mcp): the generated `.mcp.json` now uses the Streamable HTTP transport (`"type":"http"`, `/__dev/mcp`) instead of the dropped legacy `sse` transport, so modern Claude Code attaches the project's live `/__dev/mcp` tools; a stale Tina4-written `sse` config is upgraded in place, a user's own config is left untouched.
- test(release): cover the SPDX SBOM generator with a real-run test (`tests/test_release_inventory.py`). It builds the inventory from the actual lockfile and asserts the document names the `tina4` package and its dependencies, and it proves the generator refuses an unsound graph. `scripts/release-inventory.py` gains a pure `build_document` seam so the trust boundary is testable without mocks; the emitted release bytes are unchanged.

## 3.8.92 — 2026-09-26

- fix(cli): `tina4 routes` now loads route files in a fresh `tina4 init` Python project — the project root is placed on PYTHONPATH for python delegations, so route modules resolve instead of failing with "No module named 'src'".
- fix(cli): `tina4 generate page|component` in a `tina4 init js` project now delegates to `npx tina4js` instead of `vite`, so scaffolding works instead of failing with "Failed to run vite generate".
- ci: add a 5-language generator-parity gate (matrix over python/php/ruby/nodejs) that runs init → generate model/crud/page/component → routes and asserts produced names/paths/routes/migrations against a committed contract fixture, with cross-language parity. The framework crud route/template double-pluralisation is encoded and tracked (XFAIL) until the framework fix ships.

## 3.8.91 — 2026-09-24

- Verify self-update downloads against mandatory SHA256SUMS before replacement and refuse downgrades. Pass Windows hash paths as data rather than PowerShell code.
- Fail closed when installer integrity data is absent; Windows promotes a temporary download only after checksum and Code Infinity Authenticode verification.
- Preserve checksum lines for unchanged release assets when signing Windows binaries.
- Generate Node examples using tina4-nodejs and migrate retired scoped dependencies through parsed JSON without changing unrelated fields.
- Validate both canonical PowerShell installer signatures in Windows CI. Pin the Zig release build tool and limit the build job to read-only repository access.

## 3.8.90 — 2026-09-24

- Update locked quinn-proto to 0.11.15 and rand 0.8 to 0.8.6 for RUSTSEC-2026-0185 and RUSTSEC-2026-0097. Audit the complete lockfile and transitive unsoundness advisories in PR CI and before release builds.

- Open at most one browser tab, only in development. Recognize all eight ADR-0070 CI variables, including false-like `no` and `off` values.
- Declare SQLite in generated Ruby Gemfiles and add it during update/upgrade. Keep Puma opt-in through the Gemfile; default Ruby serving and deployment no longer install it.
- Make the Docker run hint publish the image’s actual exposed port.
- Remove the withdrawn `TINA4_MAIL_TLS_INSECURE` setting and document mail encryption according to ADR-0071.
- Pin the AI skills installers to framework release 3.13.138, including measured agent-time estimates. Refresh all 48 file checksums and re-sign the PowerShell installer.
- Add contribution/security policies and DCO/CLA checks. Publish package-manager manifest updates through pull requests instead of direct pushes to main.
- Ship a locked SPDX 2.3 dependency inventory and third-party notices, including Debian packages and the CLI container. Require exact CI checksums and tag-bound provenance before signing any release; attest every draft asset including the unsigned Windows input.
- License first-party source under MPL-2.0 with Code Infinity’s separate commercial option. Preserve third-party licences and notices; check dependency licence choices against the reviewed repository policy in PR CI and release audit.
