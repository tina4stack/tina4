// Copyright (c) 2026 Code Infinity
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parse health, McCabe cyclomatic complexity, and the function/class node
//! detection + display-name walk. Split out of the metrics engine (ADR-0002);
//! behaviour unchanged. `use super::*` shares Lang and the tree-sitter types.

use super::*;

// ── Parse health ──────────────────────────────────────────────────────────────
//
// tree-sitter ALWAYS returns a tree. When it cannot parse something it wraps the
// region in an ERROR node and carries on, which is the right behaviour for an
// editor and a trap for a metrics engine: every number downstream is still
// computed, still plausible, and quietly wrong, because the decision points and
// operators inside an ERROR region are invisible to the walks that count them.
//
// A file the engine cannot read must therefore be REFUSED and said so, never
// silently reported and never silently skipped. This was found via Delphi (a
// grammar gap put 51.5% of a real corpus inside ERROR regions) but it is not a
// Delphi problem - it applies to all five shipping languages equally, and a
// malformed .py or a .ts using syntax newer than the vendored grammar hits it
// the same way.

/// Fraction of source lines that parsed cleanly: 1.0 is a perfect parse, 0.0 is
/// a file entirely inside error regions.
///
/// Measured by LINE COVERAGE rather than by counting ERROR nodes, because the
/// two diverge badly. One ERROR node can swallow a thousand lines, and a
/// thousand tiny ones can sit on a single line; only the span says how much of
/// the file the engine actually understood.
///
/// Children of an ERROR node are not descended into - they are junk by
/// definition, and the parent's span already covers them.
pub(crate) fn parse_health(root: Node, total_lines: usize) -> f64 {
    if total_lines == 0 {
        return 1.0;
    }
    let mut bad: HashSet<usize> = HashSet::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        // MISSING nodes are zero-width insertions the parser invented to
        // recover. They mark a real defect but cover no source, so they are
        // counted at their own line rather than over a span.
        if n.is_error() || n.is_missing() {
            for row in n.start_position().row..=n.end_position().row {
                bad.insert(row);
            }
            if n.is_error() {
                continue;
            }
        }
        let mut c = n.walk();
        for child in n.children(&mut c) {
            stack.push(child);
        }
    }
    let clean = total_lines.saturating_sub(bad.len());
    (clean as f64 / total_lines as f64).clamp(0.0, 1.0)
}

/// Below this fraction of cleanly-parsed lines a file is REFUSED rather than
/// reported.
///
/// Calibrated against every corpus to hand rather than guessed. Measured over
/// 1,875 files in tina4-python, tina4-php, tina4-ruby, tina4-nodejs, tina4-js
/// and this CLI's own src:
///
/// * 1,873 parse at health EXACTLY 1.000.
/// * 2 do not, and both sit far above the floor: 0.993
///   (`tina4-php/tests/OrmQueryBuilderBugsPostgresTest.php`) and 0.994
///   (`tina4-nodejs/types/core/src/devAdmin.d.ts`, a `.d.ts` read with the TSX
///   grammar). Real grammar gaps, and small ones.
/// * NONE is below 0.95.
///
/// So the gap between healthy and broken is not a gradient to tune along, it is
/// a cliff, and 0.95 sits in the empty space under it with the nearest real file
/// four points clear. It tolerates a stray region from one unsupported construct
/// - where the surrounding metrics are still broadly meaningful - and refuses
/// anything structurally misread. It is deliberately NOT 1.0: that would refuse
/// those two real files over a single unrecognised construct, and make the
/// engine useless on any codebase slightly ahead of its vendored grammars.
pub(crate) const MIN_PARSE_HEALTH: f64 = 0.95;

/// Deepest AST nesting the engine's RECURSIVE walks will attempt.
///
/// Five walks recurse once per tree level - `collect_functions`,
/// `count_own_decisions`, `py_halstead`, `generic_halstead` and
/// `collect_fragments` - and none of them had a bound. Measured on macOS 26.5.2
/// arm64 against the 58f7f73 release binary: a 60,000-term left-associative
/// Python expression written one term per line parses fine (tree depth 60,003),
/// then aborts the whole process with `fatal runtime error: stack overflow`,
/// exit 134. Nothing upstream catches it - the file is 10 bytes per line, so
/// `looks_minified` (threshold 200) does not fire.
///
/// This is a PRE-EXISTING defect, not something duplication introduced: the
/// three walks that feed LOC / CC / MI have recursed unguarded since the engine
/// was written, so the crash predates both `cd4dae8` and `58f7f73`.
///
/// 800 is bracketed by two measurements rather than picked:
///
/// * DEEPEST REAL FILE = 79, `src/agent.rs`, over 1,875 files in tina4-python,
///   tina4-php, tina4-ruby, tina4-nodejs, tina4-js and this CLI's own src.
///   Per-repo maxima are 50 / 50 / 35 / 56 / 31 / 79. Ten times the deepest
///   thing anyone has actually written is not a limit real code can hit.
/// * FIRST ABORT = depth 1800, measured in the harshest environment the walks
///   run in - a DEBUG build on a 2 MiB cargo-test worker thread (depth 1700
///   still completes). The release binary on the 8 MiB main thread survives far
///   more. Half the worst-case ceiling leaves the guard itself with margin.
///
/// A file past it is REFUSED like any other the engine cannot read. Refusal
/// names the file; a crash names nothing and loses the entire scan with it.
pub(crate) const MAX_AST_DEPTH: usize = 800;

/// Does any node nest deeper than `limit`?
///
/// Deliberately ITERATIVE. A recursive depth check would overflow the very stack
/// it exists to protect, on exactly the input it exists to catch.
pub(crate) fn depth_exceeds(root: Node, limit: usize) -> bool {
    let mut stack = vec![(root, 0usize)];
    while let Some((node, depth)) = stack.pop() {
        if depth > limit {
            return true;
        }
        let mut c = node.walk();
        for child in node.children(&mut c) {
            stack.push((child, depth + 1));
        }
    }
    false
}

// ── Cyclomatic complexity ─────────────────────────────────────────────────────
// CC = 1 + decision points, counted over the function's ENTIRE subtree (nested
// functions included — matching ast.walk in metrics.py). Python's decision set is
// replicated exactly; the other languages use the same McCabe definition applied
// through their grammar (if/loop/case/catch/ternary/&&/||).

pub(crate) fn is_boolean_binary(node: Node, src: &[u8]) -> bool {
    matches!(operator_token(node, src), Some("&&") | Some("||") | Some("and") | Some("or"))
}

pub(crate) fn is_decision(node: Node, lang: Lang, src: &[u8]) -> u32 {
    // Anonymous nodes are the literal keyword tokens. In tree-sitter's Ruby
    // grammar "if" / "unless" / "while" / "when" / "rescue" name BOTH a construct
    // and its keyword, so matching on kind alone counted every Ruby decision
    // twice - `return 1 if y` scored 3 instead of 2, and every Ruby complexity
    // number came out roughly double.
    if !node.is_named() {
        return 0;
    }
    // One function per language keeps each grammar's node kinds together and
    // keeps this dispatcher from growing a branch per kind as languages arrive.
    let decided = match lang {
        Lang::Python => python_decision(node, src),
        Lang::Php => php_decision(node, src),
        Lang::Ruby => ruby_decision(node, src),
        Lang::Ts => ts_decision(node, src),
        Lang::Rust => rust_decision(node, src),
        Lang::C | Lang::Cpp => c_family_decision(node, src),
        Lang::Go => go_decision(node, src),
    };
    decided as u32
}

/// `&&` / `||` (and `and` / `or`) under the grammar's binary-expression kind.
fn is_boolean_kind(node: Node, binary_kind: &str, src: &[u8]) -> bool {
    node.kind() == binary_kind && is_boolean_binary(node, src)
}

fn python_decision(node: Node, src: &[u8]) -> bool {
    let k = node.kind();
    if k == "case_clause" {
        // A `match` case is a branch, except the `case _:` catch-all, which is
        // the fall-through - the same rule as Rust's `_` arm.
        return !is_python_wildcard_case(node, src);
    }
    matches!(
        k,
        "if_statement"
            | "elif_clause"
            | "for_statement"
            | "while_statement"
            | "except_clause"
            | "assert_statement"
            | "conditional_expression"
            | "boolean_operator"
            | "for_in_clause"
            | "if_clause"
    )
}

fn php_decision(node: Node, src: &[u8]) -> bool {
    matches!(
        node.kind(),
        "if_statement"
            | "else_if_clause"
            | "for_statement"
            | "foreach_statement"
            | "while_statement"
            | "do_statement"
            | "case_statement"
            | "catch_clause"
            | "conditional_expression"
            // A PHP 8 `match` arm; `default =>` is a match_default_expression
            // and, as the fall-through, is not counted.
            | "match_conditional_expression"
    ) || is_boolean_kind(node, "binary_expression", src)
}

/// `case _:` - Python's catch-all, compared on text like Rust's `_` arm.
fn is_python_wildcard_case(node: Node, src: &[u8]) -> bool {
    let text = node.utf8_text(src).unwrap_or("");
    let head = text.split(':').next().unwrap_or("");
    head.trim_start().strip_prefix("case").is_some_and(|rest| rest.trim() == "_")
}

fn ruby_decision(node: Node, src: &[u8]) -> bool {
    matches!(
        node.kind(),
        "if" | "elsif" | "unless" | "while" | "until" | "for" | "when" | "rescue"
            | "conditional" | "if_modifier" | "unless_modifier" | "while_modifier"
            | "until_modifier"
    ) || is_boolean_kind(node, "binary", src)
}

fn ts_decision(node: Node, src: &[u8]) -> bool {
    matches!(
        node.kind(),
        "if_statement"
            | "for_statement"
            | "for_in_statement"
            | "while_statement"
            | "do_statement"
            | "switch_case"
            | "catch_clause"
            | "ternary_expression"
    ) || is_boolean_kind(node, "binary_expression", src)
}

// Node kinds verified against tree-sitter-rust 0.24.2 by dumping a real
// parse, not from memory. Three of them are easy to get wrong:
//
//  * `if let` / `while let` do NOT have their own node kinds. The grammar
//    reuses `if_expression` / `while_expression` with a `let_condition`
//    child, so matching the plain kinds already covers both. Adding an
//    `if_let_expression` arm would have matched nothing and looked fine.
//  * `else_clause` is NOT counted. `else` is the fall-through edge, not a
//    decision; `else if` nests a second `if_expression` inside the clause
//    and is counted there, so `if/else if/else` scores 2, which is right.
//  * `try_expression` is the `?` operator. It is a real early-return
//    branch and is invisible if you only look for keywords - this is the
//    one the brief flagged and it is worth 1 per `?`.
//
// `loop_expression` has no condition but still closes a cycle in the
// control-flow graph, so it earns its point like any other loop.
fn rust_decision(node: Node, src: &[u8]) -> bool {
    let k = node.kind();
    if k == "match_arm" {
        // Every arm is a branch EXCEPT the wildcard `_`, which is the
        // fall-through. This follows the precedent already set for
        // TypeScript, where tree-sitter names `default:` `switch_default`
        // (not `switch_case`) and the engine therefore never counts it.
        // Verified: `match { 1 => .., 2 | 3 => .., _ => .. }` scores 2.
        return !is_rust_wildcard_arm(node, src);
    }
    matches!(
        k,
        "if_expression"
            | "while_expression"
            | "loop_expression"
            | "for_expression"
            | "try_expression"
    ) || is_boolean_kind(node, "binary_expression", src)
}

// Node kinds verified against tree-sitter-c 0.24.2 / tree-sitter-cpp
// 0.23.4 by dumping a real parse; both grammars use the same names.
//
//  * `else if` is an `else_clause` wrapping a second `if_statement`, so
//    it is counted once, on the inner `if`. The `else` edge is not.
//  * `default:` is ALSO a `case_statement`, told apart only by having
//    no `value` field. It is the fall-through, not a decision: the same
//    rule as TypeScript's `switch_default` and Rust's `_` arm.
//  * `for_range_loop` is C++'s `for (auto& x : xs)`; C has none.
//  * `catch (...)` is a `catch_clause` like any other and earns its point.
//  * `and` / `or` alternative tokens are caught by `is_boolean_binary`.
//  * `#if` / `#ifdef` are NOT counted: compile-time selection, not a
//    runtime branch.
fn c_family_decision(node: Node, src: &[u8]) -> bool {
    let k = node.kind();
    if k == "case_statement" {
        return node.child_by_field_name("value").is_some();
    }
    matches!(
        k,
        "if_statement"
            | "for_statement"
            | "for_range_loop"
            | "while_statement"
            | "do_statement"
            | "catch_clause"
            | "conditional_expression"
    ) || is_boolean_kind(node, "binary_expression", src)
}

// Node kinds verified against tree-sitter-go 0.23.4 by dumping a real parse.
//
//  * `else if` nests a second `if_statement` under the `alternative` field,
//    so the chain is counted once per `if`, never per `else`.
//  * Every loop is a `for_statement`: C-style, `range`, condition-only and
//    the bare `for {}`. The bare form has no condition but still closes a
//    cycle, the same reasoning that gives Rust's `loop` its point.
//  * `expression_case`, `type_case` and `communication_case` are the case
//    clauses of `switch`, type `switch` and `select`. `default_case` is
//    the fall-through and is not counted, as with C's `default:`.
//  * `case 1, 2:` is ONE `expression_case` and scores +1, where C's
//    `case 1: case 2:` is two `case_statement`s and scores +2. Go has no
//    implicit fall-through, so a list is one branch with one body; McCabe
//    counts branches, not the values that select them.
//  * `goto`, `defer`, `go` and `fallthrough` are not decisions: none of
//    them chooses between paths.
fn go_decision(node: Node, src: &[u8]) -> bool {
    matches!(
        node.kind(),
        "if_statement" | "for_statement" | "expression_case" | "type_case" | "communication_case"
    ) || is_boolean_kind(node, "binary_expression", src)
}

/// Is this `match_arm` the catch-all `_ => ...`?
///
/// Compared on the pattern's TEXT rather than its node kind: the kind name for a
/// wildcard has moved between grammar versions, and `_` is unambiguous.
pub(crate) fn is_rust_wildcard_arm(node: Node, src: &[u8]) -> bool {
    node.child_by_field_name("pattern")
        .and_then(|p| p.utf8_text(src).ok())
        .map(|t| t.trim() == "_")
        .unwrap_or(false)
}

/// True for a node that opens a new measurement scope: a nested function (it is
/// reported as a function in its own right) or a class body (its methods are).
/// Mirrors metrics.py, which skips FunctionDef / AsyncFunctionDef / ClassDef.
pub(crate) fn is_scope_boundary(node: Node, lang: Lang) -> bool {
    let kind = node.kind();
    if node.is_named() && is_function_node(kind, lang) {
        return true;
    }
    match lang {
        Lang::Python => kind == "class_definition",
        Lang::Php => matches!(kind, "class_declaration" | "interface_declaration"
            | "trait_declaration" | "enum_declaration"),
        Lang::Ruby => matches!(kind, "class" | "module"),
        Lang::Ts => matches!(kind, "class_declaration" | "class"),
        Lang::Rust => is_class_node(kind, Lang::Rust),
        Lang::C | Lang::Cpp => is_class_node(kind, lang),
        // A Go method is declared at the top level, never inside its type, so
        // there is no class body to stop at.
        Lang::Go => false,
    }
}

/// Decision points in this function's OWN body.
///
/// Descent stops at a nested function or class, because those are measured
/// separately. Counting them here as well charged a single branch to two
/// different functions, and the over-count compounded with nesting depth: an
/// IIFE wrapper or a registrar defining twenty inner handlers absorbed the whole
/// file's complexity and topped the offenders list, hiding the real hot spots.
///
/// Every callable is a scope boundary. A branch belongs to the callable that
/// executes it, regardless of which supported language spells that callable.
pub(crate) fn count_own_decisions(node: Node, lang: Lang, src: &[u8]) -> u32 {
    let mut total = is_decision(node, lang, src);
    let mut c = node.walk();
    if c.goto_first_child() {
        loop {
            let child = c.node();
            if !is_scope_boundary(child, lang) && !is_alternative_preproc_arm(child, lang) {
                total += count_own_decisions(child, lang, src);
            }
            if !c.goto_next_sibling() {
                break;
            }
        }
    }
    total
}

/// The `#else` / `#elif` arms of a C or C++ conditional. Any one build compiles
/// a single arm, so counting every arm charged a function for branches that
/// never exist together: Firebird-style `#ifdef WIN_NT ... #else ... #endif`
/// doubled the decisions inside. Only the first arm is measured.
fn is_alternative_preproc_arm(node: Node, lang: Lang) -> bool {
    lang.is_c_family()
        && matches!(node.kind(), "preproc_else" | "preproc_elif" | "preproc_elifdef")
}

// ── Functions ─────────────────────────────────────────────────────────────────

pub(crate) fn is_function_node(kind: &str, lang: Lang) -> bool {
    match lang {
        Lang::Python => matches!(kind, "function_definition" | "lambda"),
        Lang::Php => matches!(
            kind,
            "function_definition" | "method_declaration" | "anonymous_function" | "arrow_function"
        ),
        // Ruby's lambda node wraps a block/do_block node. Counting that body is
        // enough and avoids reporting the same lambda twice. Ordinary iterator
        // blocks use the same nodes and are callables too.
        Lang::Ruby => matches!(kind, "method" | "singleton_method" | "block" | "do_block"),
        Lang::Ts => matches!(
            kind,
            "function_declaration"
                | "generator_function_declaration"
                | "method_definition"
                | "function_expression"
                | "arrow_function"
        ),
        // `function_signature_item` (a bodyless trait method) IS counted, on the
        // precedent PHP already sets: tree-sitter-php reports an interface's
        // bodyless `public function sig();` as a `method_declaration`, and the
        // engine has always counted it.
        Lang::Rust => matches!(kind, "function_item" | "function_signature_item" | "closure_expression"),
        // A method DECLARED in a class body (`bool handler(WorkItem&);`) is a
        // `field_declaration`, and a header prototype is a `declaration`; neither
        // is counted. In C and C++ the body usually lives in another file, so
        // counting prototypes would count every function twice. Rust's bodyless
        // trait signature is different: it has no second definition elsewhere.
        // A method DEFINED in a class body is a `function_definition` and counts.
        Lang::C | Lang::Cpp => matches!(kind, "function_definition" | "lambda_expression"),
        // A closure is its own function, as a lambda is everywhere else. An
        // interface's `method_elem` is a signature with no body and no second
        // definition to count; it is a contract, not code.
        Lang::Go => matches!(kind, "function_declaration" | "method_declaration" | "func_literal"),
    }
}

pub(crate) fn is_class_node(kind: &str, lang: Lang) -> bool {
    match lang {
        Lang::Python => kind == "class_definition",
        Lang::Php => matches!(kind, "class_declaration" | "trait_declaration" | "interface_declaration"),
        Lang::Ruby => matches!(kind, "class" | "module"),
        Lang::Ts => matches!(kind, "class_declaration" | "class"),
        // `impl_item` is what gives a Rust method its qualifier: `impl Point`
        // and `impl Draw for Point` both carry the implementing type in a field
        // named `type` (NOT `name` - see `node_name`), so `fn draw` inside either
        // is reported as `Point.draw`.
        Lang::Rust => matches!(
            kind,
            "impl_item" | "trait_item" | "struct_item" | "enum_item" | "union_item"
        ),
        // `namespace_definition` is deliberately NOT here: a namespace is a name
        // prefix, not a type, and `namespace Jrd { void f() {} }` must report `f`,
        // not `Jrd::f` as if it were a method. A specifier without a body
        // (`struct foo *p;`) is a reference, not a declaration; it can never be
        // an ancestor of a function, and `declared_reference_names` filters it.
        Lang::C | Lang::Cpp => matches!(
            kind,
            "class_specifier" | "struct_specifier" | "union_specifier" | "enum_specifier"
        ),
        // Go has no class body: methods sit at the top level and name their
        // type through the receiver (see `go_function_name`). A `type_spec`
        // here would only ever be an ancestor of a closure in a field's
        // initialiser, so Go types live in `is_type_decl_node` alone.
        Lang::Go => false,
    }
}

/// Does this node DECLARE a named type a test could reference by name?
///
/// Wider than `is_class_node` on purpose, and used only by test detection.
/// `is_class_node` also drives function naming (`Calculator.add`), so widening it
/// would start naming interface method signatures after their interface.
///
/// TypeScript needed this: an interface-only module has no class at all, so a
/// test that references it by name was reported UNTESTED and raised a false
/// offender. PHP already counted `interface_declaration` here.
pub(crate) fn is_type_decl_node(kind: &str, lang: Lang) -> bool {
    if is_class_node(kind, lang) && !(lang == Lang::Ruby && kind == "module") {
        return true;
    }
    match lang {
        Lang::Ts => matches!(kind, "interface_declaration" | "type_alias_declaration" | "enum_declaration"),
        // A Rust module's public surface is its types, and a test names them
        // directly (`metrics::FileMetrics`). `type_item` covers `type Alias = ..`.
        // Without this every .rs file raised a false "untested" offender, exactly
        // as an interface-only TypeScript module used to.
        Lang::Rust => kind == "type_item",
        // `type Store struct {..}`, `type Reader interface {..}`, and also a
        // defined type (`type Celsius float64`) or alias (`type ID = string`):
        // each is a name a test can construct or reference.
        Lang::Go => matches!(kind, "type_spec" | "type_alias"),
        _ => false,
    }
}

/// The declared name of a type or function node.
///
/// Falls back to the `type` field because Rust's `impl_item` has no `name`: both
/// `impl Point` and `impl Draw for Point` store the implementing type under
/// `type` (and the trait, when present, under `trait`). Without the fallback
/// every method in the CLI would have been reported bare as `run` or `new`
/// instead of `Report.run`. No other grammar in the set puts a `type` field on a
/// node this is called with, so the fallback cannot affect them.
pub(crate) fn node_name(node: Node, src: &[u8]) -> Option<String> {
    if let Some(n) = node.child_by_field_name("name") {
        return n.utf8_text(src).ok().map(|s| s.to_string());
    }
    // A C / C++ `function_definition` has no `name` field but DOES have a `type`
    // field - the RETURN type - so the fallback below would have named every
    // function `void`. Python and PHP also say `function_definition`, but both
    // carry a `name` field and never reach this line.
    if node.kind() == "function_definition" {
        return c_declarator_name(node, src);
    }
    node.child_by_field_name("type")
        .and_then(|n| n.utf8_text(src).ok())
        .map(|s| s.to_string())
}

/// The name a C / C++ function definition declares, read down its declarator
/// chain: `int *f()` nests the `function_declarator` in a `pointer_declarator`,
/// `T& f()` in a `reference_declarator`. What the function declarator wraps is
/// the name exactly as written - `f`, `A::B::f`, `~Widget`, `operator==`.
pub(crate) fn c_declarator_name(node: Node, src: &[u8]) -> Option<String> {
    let mut d = node.child_by_field_name("declarator")?;
    for _ in 0..16 {
        // A conversion operator has no function_declarator: `operator bool()` is
        // an operator_cast, or a qualified_identifier around one out of class.
        // Its name is everything before the parameter list.
        if d.kind() == "operator_cast" || (d.kind() == "qualified_identifier" && has_operator_cast(d)) {
            let text = d.utf8_text(src).ok()?;
            return Some(strip_template_scopes(text.split('(').next()?.trim()));
        }
        if d.kind() == "function_declarator" {
            let inner = d.child_by_field_name("declarator")?;
            // A function that RETURNS a function pointer, `int (*getfn(void))(int)`,
            // wraps the real function_declarator inside this one's declarator.
            if !is_declarator_wrapper(inner.kind()) {
                return inner.utf8_text(src).ok().map(strip_template_scopes);
            }
            d = inner;
            continue;
        }
        // `reference_declarator` and `parenthesized_declarator` name no field for
        // what they wrap, so fall back to the last named child.
        d = d
            .child_by_field_name("declarator")
            .or_else(|| d.named_child((d.named_child_count() as u32).checked_sub(1)?))?;
    }
    None
}

fn is_declarator_wrapper(kind: &str) -> bool {
    matches!(
        kind,
        "function_declarator" | "pointer_declarator" | "reference_declarator" | "parenthesized_declarator"
    )
}

fn has_operator_cast(node: Node) -> bool {
    let mut cursor = node.walk();
    let found = node.named_children(&mut cursor).any(|c| c.kind() == "operator_cast" || (c.kind() == "qualified_identifier" && has_operator_cast(c)));
    found
}

/// `Foo<T>::g` -> `Foo::g`. An in-class method is named `Foo::f` from its class,
/// so the out-of-class spelling must drop the template arguments, or one class
/// reports its methods under two names. Only `<..>` right before `::` goes:
/// `operator<` and `operator<<` keep theirs.
pub(crate) fn strip_template_scopes(name: &str) -> String {
    let bytes = name.as_bytes();
    let mut out = String::with_capacity(name.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' && i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_') {
            if let Some(close) = matching_angle(bytes, i) {
                if name[close + 1..].starts_with("::") {
                    i = close + 1;
                    continue;
                }
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn matching_angle(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, b) in bytes.iter().enumerate().skip(open) {
        match b {
            b'<' => depth += 1,
            b'>' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Outermost enclosing class name (matches metrics.py `_get_parent_class`, which
/// returns the BFS-first — i.e. outermost — containing class).
pub(crate) fn outer_class_name(node: Node, lang: Lang, src: &[u8]) -> Option<String> {
    let mut found: Option<String> = None;
    let mut cur = node.parent();
    while let Some(p) = cur {
        if is_class_node(p.kind(), lang) {
            if let Some(n) = node_name(p, src) {
                found = Some(n);
            }
        }
        cur = p.parent();
    }
    found
}

pub(crate) fn function_display_name(node: Node, lang: Lang, src: &[u8]) -> String {
    if lang == Lang::Go {
        return go_function_name(node, src);
    }
    let base = node_name(node, src).unwrap_or_else(|| {
        // Arrow / anonymous: derive from `const name = () => …` or `name: () => …`.
        if let Some(parent) = node.parent() {
            // `init_declarator` is C++'s `auto f = [](..) {..};`. It is the only
            // one of these kinds whose target sits under `declarator`.
            if matches!(parent.kind(), "variable_declarator" | "pair" | "assignment_expression" | "init_declarator") {
                if let Some(n) = parent
                    .child_by_field_name("name")
                    .or_else(|| parent.child_by_field_name("key"))
                    .or_else(|| parent.child_by_field_name("left"))
                    .or_else(|| parent.child_by_field_name("declarator"))
                {
                    if let Ok(t) = n.utf8_text(src) {
                        return t.to_string();
                    }
                }
            }
        }
        "(anonymous)".to_string()
    });
    // C++ spells a member `Outer::Inner::method`, and an out-of-class definition
    // is already written that way (`IndexCreateTask::handler`). So in-class
    // definitions get `::` and the FULL class path, not just the outermost class:
    // one function has one name wherever its body lives. Outermost-only named
    // idx.cpp's nested `Item` destructor `IndexCreateTask::~Item`.
    if lang.is_c_family() {
        let mut path: Vec<String> = Vec::new();
        let mut cur = node.parent();
        while let Some(p) = cur {
            if is_class_node(p.kind(), lang) {
                if let Some(n) = node_name(p, src) {
                    path.push(n);
                }
            }
            cur = p.parent();
        }
        path.reverse();
        path.push(base);
        return path.join("::");
    }
    match outer_class_name(node, lang, src) {
        Some(cls) => format!("{cls}.{base}"),
        None => base,
    }
}

/// A Go function's display name.
///
/// A method is named for its receiver type the way Go itself prints it in a
/// stack trace: `(*Store).Get` for a pointer receiver, `Store.Get` for a value
/// receiver. Type arguments are dropped (`(*Box[T]).Get` is `(*Box).Get`), so a
/// method keeps one name however its type is instantiated.
pub(crate) fn go_function_name(node: Node, src: &[u8]) -> String {
    let base = node_name(node, src).unwrap_or_else(|| go_closure_name(node, src));
    if node.kind() != "method_declaration" {
        return base;
    }
    match go_receiver_type(node, src) {
        Some(receiver) => format!("{receiver}.{base}"),
        None => base,
    }
}

/// `(*T)` or `T` from a method's receiver, `(s *Store)` or `(Store)`.
fn go_receiver_type(node: Node, src: &[u8]) -> Option<String> {
    let receiver = node.child_by_field_name("receiver")?;
    let param = receiver.named_children(&mut receiver.walk()).find(|n| n.kind() == "parameter_declaration")?;
    let ty = param.child_by_field_name("type")?;
    let (pointer, ty) = match ty.kind() {
        "pointer_type" => (true, ty.named_child(0)?),
        _ => (false, ty),
    };
    // `Box[T]` is a `generic_type` whose `type` field is the bare name.
    let name_node = ty.child_by_field_name("type").unwrap_or(ty);
    let name = name_node.utf8_text(src).ok()?;
    Some(if pointer { format!("(*{name})") } else { name.to_string() })
}

/// The variable a Go closure is bound to: `f := func() {..}`, `var f = func()
/// {..}` or `f = func() {..}`. One closure per name on the left; with several
/// (`a, b := func(){}, func(){}`) the position on the right picks the name.
fn go_closure_name(node: Node, src: &[u8]) -> String {
    go_bound_name(node, src).unwrap_or_else(|| "(anonymous)".to_string())
}

fn go_bound_name(node: Node, src: &[u8]) -> Option<String> {
    let list = node.parent().filter(|p| p.kind() == "expression_list")?;
    let binding = list.parent()?;
    let names = match binding.kind() {
        "short_var_declaration" | "assignment_statement" => binding.child_by_field_name("left")?,
        "var_spec" => binding,
        _ => return None,
    };
    let index = list.named_children(&mut list.walk()).position(|n| n == node)?;
    let targets: Vec<Node> = match binding.kind() {
        "var_spec" => binding.children_by_field_name("name", &mut binding.walk()).collect(),
        _ => names.named_children(&mut names.walk()).collect(),
    };
    targets.get(index)?.utf8_text(src).ok().map(str::to_string)
}

pub(crate) fn collect_functions<'a>(node: Node<'a>, lang: Lang, src: &[u8], out: &mut Vec<(Node<'a>, u32)>) {
    if node.is_named() && is_function_node(node.kind(), lang) {
        out.push((node, count_own_decisions(node, lang, src) + 1));
    }
    let mut c = node.walk();
    if c.goto_first_child() {
        loop {
            collect_functions(c.node(), lang, src, out);
            if !c.goto_next_sibling() {
                break;
            }
        }
    }
}
