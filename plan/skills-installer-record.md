# Task: the skills install scripts record what they installed

Branch: `fix/skills-installer-manifest` off `main`. PR: tina4stack/tina4#182.

**Outcome:** a script install and a client install leave the same record behind, so
`tina4 skills` backs up the skills a user edited and only those.

## Cause
- `src/skills.rs` writes `.tina4-skills.sha256` after an install and compares the
  installed files against it before the next one.
- `install-skills.sh` and `install-skills.ps1` replaced the same skills and wrote only
  `.tina4-skills-ref`.

## Scope
- [x] `install-skills.sh` writes the verified manifest to every destination
- [x] `install-skills.ps1` does the same, LF and no byte order mark, re-signed
- [ ] the same signed bytes on tina4.com (`tina4-documentation/docs/public/`)

## Tests (real client, real scripts, real files; red before the fix in CI)
- [x] client, script, client: no backup (`tests/skills_native_install.rs`)
- [x] script, edit, client: exactly the edited skill is backed up
- [x] both scripts write the exact manifest to every target (`tests/skills_installer_http.py`)

## Bugs
- [x] 12 false backups after a script install over a client install
- [x] an edit made after a script-only install was overwritten with no backup

## Open question (owner)
- The scripts themselves still replace an edited skill without a backup; only the client
  backs up. Should they back up too?

## Commits
- 5-line fix per script, tests first: see tina4stack/tina4#182

## Status: In Progress
