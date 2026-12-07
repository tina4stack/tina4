# Task: Go in the native metrics engine

**Outcome:** SHIPPED on `feat/metrics-go`, branched from `feat/metrics-engine-review` at `bf374a0` (pushed, no PR - folded into the
metrics-engine-review PR). `tina4 metrics` measures `.go` source with the same LOC / CC /
Halstead / MI / coupling / duplication rules as the other languages. Files the grammar
cannot read are refused by the existing parse-health guard and named in the report.

## Scope

- [x] Prove the grammar loads on this runtime (ABI), by a real parse.
- [x] Measure parse damage on a real Go corpus: Go's own `src` plus six modules, 5.1M
      lines (see below). 0.011% damage in accepted files on GOROOT.
- [x] Multi-module trees and `go.work`: every go.mod under the scan root is read.
- [x] `module std` (GOROOT/src) resolves its own imports.
- [x] A symlinked file is skipped like a symlinked directory.
- [x] `Lang::Go`: extension mapping, grammar, comment-line rule (the C one).
- [x] Cyclomatic complexity decision nodes, one function per language (`go_decision`).
- [x] Function nodes: `function_declaration`, `method_declaration`, `func_literal`.
      Not the interface `method_elem`.
- [x] Names: `(*T).Name` / `T.Name` from the receiver, type arguments stripped; closures
      take the variable they are bound to.
- [x] Types for test detection only (`type_spec`, `type_alias`); kept out of `is_class_node`.
- [x] Halstead operand leaves and operator tokens, gated on the language.
- [x] Coupling per package, resolved through go.mod's `module` line.
- [x] `_test.go` is test source, `testdata/` is not scanned, `.pb.go` is generated.
- [x] Go string bodies fold into the duplicate detector's shape hash.

## Grammar

| crate | version | licence | ABI | source |
|---|---|---|---|---|
| tree-sitter-go | 0.23.4 | MIT | 14 | github.com/tree-sitter/tree-sitter-go |

The tree-sitter organisation's own grammar. `parser.c` declares `LANGUAGE_VERSION 14`;
the 0.26 runtime accepts 13 to 15, so it loads. `go_grammar_loads_on_this_runtime`
asserts the ABI is inside the runtime's range and parses a real file at health 1.0.

Release binary: 15,026,688 -> 15,240,704 bytes (+214,016, +0.21 MB), Windows x64,
release profile, base `bf374a0` vs this branch.

## The damage measurement (the Pascal gate)

Measured on 2026-12-07, owner-approved download (shallow clones, scratchpad, deleted
afterwards). Same method as `plan/metrics-c-cpp.md`, through the engine itself
(`--include-non-production`, `testdata/` and `vendor/` excluded; `testdata` holds
deliberately broken Go). Damaged lines are in ACCEPTED files only.

| corpus | Go-tree files | lines | damaged lines | % | refused |
|---|---|---|---|---|---|
| gin | 98 | 24,258 | 0 | 0.000% | 0 |
| cobra | 36 | 16,765 | 0 | 0.000% | 0 |
| caddy | 429 | 139,843 | 0 | 0.000% | 0 |
| prometheus (with its TS UI) | 1,029 | 450,747 | 4 (all `.tsx`) | 0.001% | 0 |
| consul (with its JS UI) | 3,530 | 791,266 | 2 (a `.js` blueprint) | 0.000% | 4 `.js` templates |
| etcd | 1,067 | 201,368 | 195 | 0.097% | 17 |
| **Go `src` (GOROOT)** | 5,917 | 1,762,824 | 193 | **0.011%** | 9 |

Why files are refused or damaged - every case is Go syntax newer than the grammar:

- **`new(expr)`** (Go 1.26): `new(uint64(10))`, `new(time.Unix(0, 0).UTC())`. A MISSING `)`
  on that one line; in a large composite-literal table the whole file becomes ERROR
  (`encoding/json/v2/arshal_test.go`, `bench_test.go`). All 6 non-symlink etcd refusals.
- **Generic methods** (`func (t T[P]) G[R any](...)`, `runtime/traceback_test.go` from
  line 831).
- `simd/internal/spec/mathlib_test.go`: elided composite literals as call arguments.
- etcd's other 11 refusals are symlinks checked out as one-line text files on Windows
  (`core.symlinks=false`); on Linux they are now skipped (see the symlink fix).
- The `.c`/`.h` refusals in GOROOT are cgo test stubs and assembler headers.

tree-sitter-go 0.25.0 was tried: no better on any of these files, and worse on
`traceback_test.go` (whole file ERROR). The grammar stays at 0.23.4. Refusal is the
right outcome: the guard names the files, and nothing in an accepted file is distorted.

Coupling before and after reading every go.mod (Go files only):

| corpus | edges before | after | isolated files before | after |
|---|---|---|---|---|
| etcd (`go.work`, 14 modules) | 16 | 15,227 | 1,049 / 1,067 | 122 |
| Go `src` (`module std` + `cmd`) | 0 | 732,520 | 5,852 / 5,852 | 146 |
| consul (15 go.mod) | 118,736 | 118,668 | 212 | 211 |
| gin, cobra, caddy, prometheus | unchanged | | | |

consul's 68 fewer edges are its `proto-gen-rpc-glue/e2e` fixture: a stub module that
declares `github.com/hashicorp/consul/agent/structs`. Its own imports now reach its own
stub. A plain longest-prefix rule sent the root module's 49,818 imports of the real
package to that stub, which is why the importing file's own module answers first.

What is known without a corpus: Go has no preprocessor, so the cause that refused 139
Firebird files (an `#if` splitting a construct) cannot occur. Every Go construct the
engine reads was dumped from a real parse of the test sources, including generics
(`Box[T]`, `Map[K, V]`, `New[K comparable, V any]`), type switches, `select`,
channel types, labels, `goto`, raw strings and imaginary literals, all at health 1.0.

## Design

- **Case counting.** `case 1, 2:` is ONE `expression_case` and scores +1. C's
  `case 1: case 2:` is two `case_statement`s and scores +2. Go has no implicit
  fall-through: a value list selects one body, and McCabe counts branches, not the values
  that select them. Kept as +1 per case clause; locked by
  `a_go_case_list_is_one_branch_where_c_case_labels_are_two`, which measures both
  languages side by side.
- **Decisions.** `if_statement` (else-if nests a second one under `alternative`, counted
  once), `for_statement` (C-style, `range`, condition-only and the bare `for {}`),
  `expression_case`, `type_case`, `communication_case`, `&&` / `||`. Not counted:
  `default_case`, `goto`, `defer`, `go`, `fallthrough`.
- **Package coupling.** A Go import names a package, which is a directory of files. The
  engine resolves `<module>/pkg/x` to the directory `pkg/x` through the `module` line of
  the nearest go.mod at or above the scan root, plus the scan root's offset below it
  (scanning `internal/` of `module app` gives the import root `app/internal`). The edge
  set is ONE EDGE TO EACH NON-TEST `.go` FILE in that directory, via a new
  `resolve_import_targets` (one file for every other language). Why not a
  representative file: it would pile the whole package's afferent coupling onto an
  arbitrary file and leave its siblings reading as unused, while every file in a package
  is part of what the importer depends on. The cost: efferent coupling of an importer
  counts the files of the packages it imports, not the packages. `dep_count` still counts
  imports as written (one per import).
- **External.** Anything not under the module path: the standard library (`fmt`,
  `net/http`), third-party modules, and - with no go.mod - everything. A module directory
  named `fmt` does not capture `import "fmt"`.
- **Names.** `(*Store).Get`, `Square.Area`, `Map.Len` (type arguments dropped, so a
  method has one name however its type is instantiated). Closures bound with `:=`, `var`
  or `=` take the variable's name, by position when several are bound at once; others
  are `(anonymous)`.
- **Types.** `type_spec` and `type_alias` (struct, interface, defined type, alias) are
  declared names for test detection only. Not `is_class_node`: Go methods are not nested
  in their type, so there is no class body to name them or to stop a walk at.
- **Test detection.** Go methods are excluded from the declared names a test can match:
  `String`, `Close` and `Read` collide everywhere; the receiver type is the subject.
  Tests beside the code (`x_test.go`) are already indexed on this branch.
- **Halstead.** Operands `int_literal`, `float_literal`, `imaginary_literal`,
  `rune_literal`, `interpreted_string_literal_content`, `raw_string_literal_content`
  (both names verified in the grammar's node-types.json), `field_identifier`,
  `package_identifier`, `label_name`, `iota`; operators `:=`, `<-`, `&^`, `&^=`, `...`.
  Both lists are gated on the language: `...` is also TypeScript's spread and PHP's
  variadic, and sharing it would have moved their volumes.
- **LOC.** The C comment rule (`//`, `/*`, leading `*`).
- **Discovery.** `testdata` joins `IGNORED_DIRS` for every language: the go tool ignores
  it and it routinely holds deliberately malformed source. `.pb.go` is a generated asset
  by name (it also carries the `DO NOT EDIT` header already skipped).

## Tests

- [x] Grammar ABI in range and a real parse at 1.0.
- [x] `.go` claimed, case-insensitive; `go.mod` / `go.sum` not.
- [x] CC of one function holding every decision kind, exact; defaults, goto, defer,
      fallthrough not counted; the closure owns its branch.
- [x] Case list +1 against C's two labels +2; `go` statement and bare block add nothing.
- [x] Receiver naming: pointer, value, unnamed receiver, one and two type parameters;
      interface `method_elem` not a function.
- [x] Closure naming: top-level `var`, `:=`, `var`, `=`, multi-binding by position,
      `go func(){}()` anonymous.
- [x] Every Go operand kind raises n2 when distinct; every Go operator counts.
- [x] Comment lines.
- [x] go.mod `module` line: plain, quoted with comment, `modules` rejected.
- [x] Coupling in a real temp module: per-package edges, `_test.go` not a target,
      stdlib / third-party / missing package external, a `fmt/` dir does not capture `fmt`.
- [x] Scan root below go.mod; segment-boundary prefix check.
- [x] No go.mod: nothing resolves.
- [x] `_test.go` non-production, `contest.go` production, `.pb.go` generated,
      `testdata/` not walked (real temp tree).
- [x] Declared names: types and functions yes, methods and closures no.
- [x] A per-package test file (named for no source file) marks the package's file tested;
      a sibling it never names stays untested.
- [x] Duplicate detector: Go string bodies are data, number literals are not.
- [x] Go added to the shared lists: HEALTHY (parse-health calibration and the full-scan
      negative control), the broken-file refusal list, the nested-callable boundary list
      and the comment-shape list.
- [x] Every test proven by mutation.

Mutation record (each mutation applied alone, the metrics suite run, then restored):

| # | mutation | went red |
|---|---|---|
| M1 | `.go` not claimed | `go_extension_is_claimed` + every scan test that writes a `.go` file, HEALTHY and broken lists |
| M2 | Go uses the `#` comment rule | `go_comment_lines_are_not_code` |
| M3 | `for_statement` not a decision | `go_complexity_counts_every_decision_kind_once` |
| M4 | `expression_case` not a decision | same + `a_go_case_list_is_one_branch_where_c_case_labels_are_two` |
| M5 | `default_case` counted | `go_complexity_counts_...` |
| M6 | `type_case` not a decision | same |
| M7 | `communication_case` not a decision | same |
| M8 | `&&` / `||` not counted for Go | same |
| M9 | `func_literal` not a function | `go_complexity_...`, `go_closures_...`, `nested_callable_boundaries_match_in_all_languages` |
| M10 | `method_declaration` not a function | `go_methods_are_named_for_their_receiver_type` |
| M11 | interface `method_elem` counted | same + `go_types_and_functions_are_reference_names_but_methods_are_not` |
| M12 | pointer receiver not marked `(*T)` | `go_methods_...` |
| M13 | type arguments kept in the receiver | same |
| M14 | `:=` binding not named | `go_closures_...` + `go_complexity_...` |
| M15 | `var` binding not named | `go_closures_...` |
| M16 | multi-binding named by the first name, not position | same |
| M17 | Go naming dispatch removed (generic fallback) | `go_closures_...`, `go_complexity_...`, `go_methods_...` |
| M18 | `Lang::Go` loads the C grammar | `go_grammar_loads_on_this_runtime` + every Go parse test |
| M19-M28 | each Go operand kind removed in turn (`int_literal`, `float_literal`, `imaginary_literal`, `rune_literal`, `interpreted_string_literal_content`, `raw_string_literal_content`, `field_identifier`, `package_identifier`, `label_name`, `iota`) | `go_literals_selectors_and_packages_are_halstead_operands`, all ten |
| M29-M33 | each Go operator removed in turn (`:=`, `<-`, `&^`, `&^=`, `...`) | `go_operators_are_halstead_operators`, all five |
| M34 | Go `interpreted_string_literal_content` not a string leaf | `go_string_bodies_shape_a_clone_and_number_literals_do_not` |
| M35 | `raw_string_literal` not a string leaf (see note) | same |
| M36 | `testdata` not ignored | `go_tests_testdata_and_protobuf_output_are_not_production` |
| M37 | `.pb.go` not generated | same |
| M38 | `_test.go` not test source | same + `a_go_test_beside_its_package_marks_it_tested` |
| M39 | specs read from `import_declaration`, not `import_spec` | `go_imports_resolve_per_package_against_go_mod`, `go_imports_without_a_go_mod_stay_external` |
| M40 | `_test.go` files become coupling targets | `go_imports_resolve_per_package_...` |
| M41 | module prefix not required to end at a `/` | `go_imports_resolve_from_a_scan_root_below_go_mod` |
| M42 | scan root offset below go.mod dropped | same |
| M43 | `module` directive without the whitespace check | `go_mod_module_line_is_read_as_written` |
| M44 | trailing `//` comment kept in the module path | same |
| M45 | Go resolved against the basename root, not go.mod | `go_imports_resolve_per_package_...` |
| M46 | Go resolved to ONE file (the first candidate) | same |
| M47 | Go methods kept in the declared reference names | `go_types_and_functions_...` |
| M48 | `type_alias` not a declared type | same |
| M49 | `type_spec` not a declared type | same |

Every mutation went red; none survived. Note on M35: the first attempt removed a `raw_string_literal_content` entry from `is_string_leaf` and SURVIVED, because Go's `raw_string_literal` node shares its kind name with Rust's and was already folded whole. The redundant entry was deleted and the mutation re-aimed at the shared kind, which goes red. M37 / M38 were re-run after `.pb.go` and `_test.go` moved into suffix lists (see Gate). Run with `cargo test --bin tina4 metrics::` per mutation; the runner script lived in the session scratchpad.

## Gate

`cargo test --release --no-fail-fast` on Windows: unit tests 417 passed, 2 failed (the two
known Windows-only failures, `termux_linker_exec_resolves_to_the_real_binary` and
`a_signalled_curl_is_local_not_a_missing_asset`); integration tests 14 passed; 5 ignored,
all pre-existing (`tests/manifest.rs`, `tests/scaffold.rs`). 18 new Go tests plus Go
rows in four shared lists; none skipped. The metrics suite: 132 passed.

`tina4 metrics --path src --fail-on-regression`: passes. Offenders 116 -> 115 against the
committed baseline, duplicated lines unchanged at 75. Two adjustments made for it:
`is_top_level_callable` crossed CC 10 with the Go method check, so the check moved into
`is_free_callable`; and instead of another `||` in `is_generated_asset` /
`is_default_non_production_source`, `.pb.go` and `_test.go` went into suffix lists
(`GENERATOR_SUFFIXES`, and the existing test-suffix list), which took
`is_generated_asset` off the offender list. No clippy on this machine; code written to
be clippy-clean, CI runs it.

## Real run

No real Go project exists on this machine, so the run is a small hand-written module
(`module example.com/kv`: an HTTP `main`, a generic bounded `Store`, a `select` loop, a
test beside the package, a `testdata/` file that does not parse, a `.pb.go`):

```
files: 3   functions: 7   avg complexity: 3.14   avg maintainability: 47.1
cmd/server/main.go       loc 42  cc 8  fns 3  MI 43.8  Ce 2  Ca 0  deps 8  untested
internal/store/store.go  loc 33  cc 6  fns 3  MI 46.8  Ce 0  Ca 1  deps 1  tested
internal/store/watch.go  loc 29  cc 8  fns 1  MI 50.6  Ce 0  Ca 1  deps 1  untested
  Drain 8, (anonymous) 3, (anonymous) 3, (*Store).Put 3, main 2, New 2, (*Store).Get 1
dependency_graph: cmd/server/main.go -> [internal/store/store.go, internal/store/watch.go]
unparsed: []
```

Checked by hand: `Drain` = 1 + `for` + 3 `select` cases + `if` + `case 0, 1` + `case 2` = 8.
`store_test.go` names `New`, so `store.go` is tested; `watch.go` is in the same package
but no test names it, so it is not (per-file, see open questions). `testdata/bad.go` was
never scanned (no refusal), `api/kv.pb.go` was never measured. The one import of
`internal/store` gave one edge to each of its two non-test files.

## Open questions

1. ~~Parse damage on a real corpus is unmeasured.~~ Measured, see above. Go 1.26
   syntax (`new(expr)`, generic methods) is refused until the grammar learns it.
2. **Package coupling: per-file edges or one representative?** Chosen: one edge per
   non-test file of the imported package. It makes `coupling_efferent` count files, not
   packages (an importer of a 20-file package gets Ce 20). If the owner prefers Ce to
   count packages, the alternative is a representative file (`<dir>/<dir>.go`, else
   the first non-test file), at the cost of piling Ca on one file.
3. ~~Multi-module trees.~~ Fixed: every go.mod under the scan root is read; the
   importing file's own module answers first, then the longest module path, and a
   module only answers when the package has files in it.
4. **`testdata` is ignored for every language,** not just Go. No other language here uses
   the name for source, but it is a global change.
5. **Receiver naming:** `(*Store).Put` and `Store.String` for one type, as Go prints
   them. Every other language writes `Class.method` once. If one name per type is
   preferred, drop the `(*...)`.
6. **Test detection is per file, Go tests are per package.** A package test that never
   names a file's declarations (`watch.go` above) leaves that file untested. Treating any
   `_test.go` in the directory as covering every file in it would be closer to Go, but
   would also hide genuinely untested files.
7. **External test packages** (`package store_test` importing the package path) reach a
   file through stage 2 only if a file stem equals the package's last path segment.

## Commits

- `5a481cd` - the grammar dependency.
- `d552249` - language wiring (lang, complexity, halstead, imports, report, discovery,
  tests_index, clones, help text, CLAUDE.md, the tina4-cli skill).
- `d8d8f26` - tests.
- this file.

## Status: Complete on the branch; pushed, awaiting fold into the review PR
