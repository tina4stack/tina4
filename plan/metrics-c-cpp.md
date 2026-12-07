# Task: C and C++ in the native metrics engine

**Outcome:** IN PROGRESS. `tina4 metrics` measures `.c`, `.cpp`/`.cc`/`.cxx`, and
`.h`/`.hpp`/`.hh`/`.hxx` source with the same LOC / CC / Halstead / MI / coupling /
duplication rules as the other languages. Files the grammar cannot read are refused by
the existing parse-health guard and named in the report, never scored.

## Scope

- [x] Measure parse damage on the real target corpus (Firebird engine `src/`) BEFORE wiring
      anything, with the same method as `plan/metrics-pascal-delphi.md`.
- [ ] `Lang::C` and `Lang::Cpp`: extension mapping, grammar, comment-line rule.
- [ ] Cyclomatic complexity decision nodes (if / else-if, for, range-for, while, do, case
      without `default`, catch, `?:`, `&&` / `||`).
- [ ] Function nodes: `function_definition`, `lambda_expression`; display names from the
      declarator chain, `A::B::f` kept as written, in-class methods `Class::method`.
- [ ] Class nodes: class / struct / union / enum specifier. `namespace_definition` is NOT a class.
- [ ] Halstead operand leaves for the C family, gated on the language like Rust's.
- [ ] Coupling: `#include "..."` resolved against the including file's directory, the scan
      root and a conventional `include/` root. `#include <...>` is external, never coupling.
- [ ] Test-file conventions: `*_test.{c,cc,cpp,cxx}` and PascalCase `*Test.{c,cc,cpp,cxx}`.
- [ ] `.epp` (gpre embedded SQL) is NOT claimed.

## Grammars

| crate | version | licence | source |
|---|---|---|---|
| tree-sitter-c | 0.24.2 | MIT | github.com/tree-sitter/tree-sitter-c |
| tree-sitter-cpp | 0.23.4 | MIT | github.com/tree-sitter/tree-sitter-cpp |

Both are the tree-sitter organisation's own grammars, not a single-author vendored parser,
and both build against tree-sitter 0.26.

## The damage measurement (the Pascal gate)

Method identical to the Pascal one and to the shipped `parse_health`: parse every file,
union the line spans of every ERROR node without descending into its children, plus the
line of every MISSING node, and count DISTINCT lines. Throwaway harness in the session
scratchpad, deleted afterwards.

Corpus: `tina4-phoenix-master/src` (Firebird engine), every `.cpp` / `.h` / `.hpp` / `.c`.

| corpus slice | files | lines | lines in ERROR/MISSING | % | clean files | below 0.95 (refused) |
|---|---|---|---|---|---|---|
| all of `src/`, C++ grammar | 1,231 | 965,409 | 36,422 | **3.77%** | 692 | 139 |
| minus vendored boost-pp (`include/firebird/impl/boost`, 75 `.hpp`) and generated message tables (`include/firebird/impl/msg`, 16 `.h`) | 1,140 | 941,848 | 32,003 | **3.40%** | 691 | 71 |
| `src/jrd` only | 327 | 199,903 | 9,825 | 4.91% | 176 | 16 |
| **`src/jrd/idx.cpp`** | 1 | 2,464 | 2 | **0.08%** | - | no |

What the guard does with it: the 139 refused files hold 72,369 lines (7.5%). The 1,092
ACCEPTED files hold 893,040 lines, of which 3,262 (**0.37%**) sit in an error region. That
residual is the number that matters: it is how much damage a reported metric can carry.

By extension, C++ grammar: `.cpp` 5.55% (146 / 452 clean), `.h` 2.16% (541 / 698 clean),
`.c` 0.07% (5 / 6 clean), `.hpp` 6.81% (0 / 75 clean - all vendored boost-pp).

Worst files: `burp/mvol.cpp`, `common/isc_sync.cpp`, `common/os/posix/isc_ipc.cpp`,
`jrd/os/posix/unix.cpp`, `jrd/svc.cpp` at 100% - the root node itself is ERROR (7 files),
so the whole file is refused. `jrd/event.cpp` 95.3%, `yvalve/YObjects.h` 96.7%.

### Why lines are damaged (classified per top-level ERROR / MISSING node, vendored excluded)

| cause | lines | nodes | effect |
|---|---|---|---|
| `#if`/`#else`/`#endif` splitting a construct (`if (a)\n#else\nif (b)\n#endif\n{`) | 13,778 | 233 | large spans; this is what puts a file under 0.95 |
| MISSING `;` - X-macro tables (`RELATION(...)` rows in `relations.h`, `names.h`, `fields.h`, `ParserTokens.h`, `IdlFbInterfaces.h`) and `x = FB_NEW_POOL(p) T(...)` | 5,219 | 5,230 | one line each |
| a statement starting with an ALL-CAPS macro (`FB_NEW T(...)`, `FB_NEW_POOL(*pool) T(...)`, `TLS_DECLARE(...)`) | 2,544 | 2,363 | one line each |
| other | 833 | 719 | small |

Cause 1 is the same as Pascal's cause 2 (conditional compilation across a syntactic
boundary). It needs a preprocessor and tree-sitter has none, so those files are refused -
"the guard refuses these N files" was already the agreed acceptable outcome. Causes 2 and 3
are the `FB_NEW_POOL(pool) T(args)` idiom: the grammar reads `FB_NEW_POOL(pool)` as a call
and then cannot fit the type name after it. The damage is confined to that one statement;
decision points are rarely on those lines, function boundaries are not disturbed.

Not done, deliberately: rewriting `FB_NEW_POOL(x) T` to `new T` before parsing. The Pascal
plan's rule stands - rewriting source before parsing produces numbers that look fine.

### `.h`: C++ grammar, measured on both corpora

| corpus | C grammar | C++ grammar |
|---|---|---|
| Firebird `src/**/*.h` (698 files) | 9.57% | **2.16%** |
| libtomcrypt `.h` (15) | 6.69% | **0.36%** |
| libtommath `.h` (5) | 19.15% | **8.14%** |
| cloop `.h` (7) | 44.75% | **3.75%** |
| btyacc, decNumber `.h` | 0.00% | 0.00% |

The C++ grammar reads plain C headers at least as well as the C grammar does, and a `.h`
in a C++ tree (the common case) much better. So `.h` maps to C++.

### `.c`: C grammar, on principle

On Firebird `extern/` C (libtomcrypt, libtommath, decNumber, editline, btyacc, cloop: 667
files, 139,700 lines) the two grammars are within noise of each other: C 18.33% / 486 clean /
53 refused, C++ 16.21% / 485 clean / 52 refused. The extern damage is concentrated in
`decNumber` (59%, `#if`-split constructs) and `editline` (18%); libtommath is 0.37%.
Residual damage in accepted `.c` files: 0.78% (C grammar). Since the numbers do not decide
it, correctness does: valid C that uses a C++ keyword as an identifier (`int new;`,
`struct class`, a parameter named `delete`) is an ERROR under the C++ grammar and clean
under the C grammar (verified on a 2-line file). A `.c` file is C.

### Gate decision

PASS. 3.77% (3.40% without vendored/generated files) against Pascal's 51.5%, with 0.37%
residual damage in what is actually reported, and the user's target file at 0.08%. The
existing `MIN_PARSE_HEALTH = 0.95` guard refuses and names the 139 files the grammar cannot
read. Nothing is rewritten before parsing.

## Design

- Two languages, `Lang::C` and `Lang::Cpp`, because they are two grammars and `Lang` is
  what selects the grammar. Every rule beyond the grammar is shared (`Lang::is_c_family`):
  the node kinds the engine reads have the same names in both grammars.
- `default:` is a `case_statement` without a `value` field and is not counted, the same as
  TypeScript's `switch_default` and Rust's `_` arm.
- A method DECLARED in a class body (`bool handler(WorkItem&);`) is a `field_declaration`,
  not a function: counting prototypes would count every function twice (header + body).
- `function_definition` has no `name` field in the C grammars and DOES have a `type` field
  (the return type), so `node_name` would have named every function `void`. The name is
  read from the declarator chain instead (function / pointer / reference / parenthesised
  declarators).

## Tests

- [ ] Extension mapping: `.c` -> C; `.cpp .cc .cxx .hpp .hh .hxx .h` -> C++; case-insensitive;
      `.epp` NOT claimed.
- [ ] CC of one C++ function holding every decision kind, exact number; `default:` not counted.
- [ ] Qualified out-of-class method name `A::B::f`, in-class method `Class::method`, constructor.
- [ ] Lambda: its own function, its branch not charged to the enclosing function.
- [ ] Class with methods; namespace is not a class.
- [ ] `#include "..."` coupling resolved in a real temp dir; `<...>` is not coupling.
- [ ] A C file parsed with the C grammar (C++ keyword as identifier).
- [ ] Comment-line counting.
- [ ] Firebird-like macro snippet (`FB_NEW_POOL`, `SET_TDBB`, `BUGCHECK`, `fb_assert`) is measured, not refused.
- [ ] Every test proven by mutation.

## Bugs

- (none yet)

## Commits

- (pending)

## Status: In progress - gate passed, wiring next
