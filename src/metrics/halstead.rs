// Copyright (c) 2026 Code Infinity
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Halstead volume + the per-language operator/operand token walk that feeds the
//! maintainability index. Split out of the metrics engine (ADR-0002); behaviour
//! unchanged. `use super::*` pulls in Lang and the tree-sitter types it shares
//! with the rest of the engine.

use super::*;

// ── Halstead volume ───────────────────────────────────────────────────────────

#[derive(Default)]
pub(crate) struct Halstead {
    total: usize,
    unique: HashSet<String>,
    /// Every token in the order counted, for tests that name what counted.
    #[cfg(test)]
    pub(crate) seen: Vec<String>,
}
impl Halstead {
    fn add(&mut self, key: impl Into<String>) {
        let key = key.into();
        #[cfg(test)]
        self.seen.push(key.clone());
        self.total += 1;
        self.unique.insert(key);
    }
}

pub(crate) fn operator_token<'a>(node: Node, src: &'a [u8]) -> Option<&'a str> {
    let mut c = node.walk();
    for child in node.children(&mut c) {
        if !child.is_named() {
            return child.utf8_text(src).ok();
        }
    }
    None
}

pub(crate) fn volume(n1: usize, n2: usize, big_n1: usize, big_n2: usize) -> f64 {
    let vocabulary = n1 + n2;
    let length = big_n1 + big_n2;
    if vocabulary > 0 {
        (length as f64) * (vocabulary as f64).log2()
    } else {
        0.0
    }
}

// ---- One Halstead walk for every language --------------------------------------
//
// Operands are every named leaf that is a name or a literal, declarations
// included: a function's own name, its parameters, a field name. Operators are
// the anonymous operator tokens. Python used to have its own walk that copied
// `ast`'s view (no declaration names, no attribute names, no `=`) so it could
// agree with tina4-python's metrics.py; the frameworks now call this engine
// (ADR-0054), so there is nothing left to agree with, and the same function
// scored V=12 in Python against 31 in Ruby, PHP and TypeScript.

const GENERIC_OPERATOR_TOKENS: &[&str] = &[
    "+", "-", "*", "/", "%", "**", "//", "++", "--", "==", "===", "!=", "!==", "<>",
    "<", ">", "<=", ">=", "<=>", "&&", "||", "!", "and", "or", "not", "xor", "&", "|",
    "^", "~", "<<", ">>", "=", "+=", "-=", "*=", "/=", "%=", "**=", "//=", "&=", "|=",
    "^=", "<<=", ">>=", ".=", "??", "?", "=~", "->", "=>", "::",
];

/// Rust's leaf kinds carry names no other grammar in the set uses, EXCEPT
/// `primitive_type`, which tree-sitter-php also emits (for `int`/`string` type
/// hints). That collision is why this list is gated on the language instead of
/// being merged into the shared one: folding it in would silently have moved
/// every PHP file's Halstead volume, and therefore its MI, with nothing in the
/// suite to catch it (the parity lock covers Python only). Gating makes
/// "the other four are untouched" true by construction rather than by luck.
pub(crate) fn rust_is_operand_leaf(kind: &str) -> bool {
    matches!(
        kind,
        "integer_literal"
            | "float_literal"
            | "boolean_literal"
            | "char_literal"
            | "primitive_type"
            | "field_identifier"
            | "self"
            | "super"
            | "crate"
    )
}

/// C / C++ leaf kinds the shared list misses, gated on the language for the same
/// reason as Rust's: `primitive_type` is also a PHP kind, and folding it into the
/// shared list would move every PHP file's volume. `character` is the body of a
/// char literal; `nullptr` arrives as a childless `null`, already shared.
pub(crate) fn c_is_operand_leaf(kind: &str) -> bool {
    matches!(
        kind,
        "number_literal"
            | "character"
            | "primitive_type"
            | "field_identifier"
            | "namespace_identifier"
            | "statement_identifier"
            | "this"
            | "raw_string_content"
    )
}

/// Go leaf kinds the shared list misses, gated on the language like Rust's and
/// C's so no other language's volume moves. A string literal's body is its own
/// `*_content` leaf (the quotes are anonymous tokens), `iota` is a named leaf,
/// and a qualified call `fmt.Println` names its package with `package_identifier`.
pub(crate) fn go_is_operand_leaf(kind: &str) -> bool {
    matches!(
        kind,
        "int_literal"
            | "float_literal"
            | "imaginary_literal"
            | "rune_literal"
            | "interpreted_string_literal_content"
            | "raw_string_literal_content"
            | "field_identifier"
            | "package_identifier"
            | "label_name"
            | "iota"
    )
}

/// Go's operator tokens the shared list lacks. Gated rather than shared: `...`
/// is also TypeScript's spread and PHP's variadic, and adding it to the shared
/// list would have moved those languages' volumes.
const GO_OPERATOR_TOKENS: &[&str] = &[":=", "<-", "&^", "&^=", "..."];

/// Python's operator tokens the shared list lacks. `in` and `is` are only
/// operators inside a comparison (`for x in xs` uses the same token as syntax).
const PY_OPERATOR_TOKENS: &[&str] = &["@", "@=", ":="];
const PY_COMPARISON_TOKENS: &[&str] = &["in", "is", "not in", "is not"];

/// The parents whose `<` and `>` are brackets around type or template
/// arguments, not comparisons: `std::vector<int>`, `Vec<T>`, `Map<K, V>`.
const ANGLE_BRACKET_PARENTS: &[&str] =
    &["template_argument_list", "template_parameter_list", "type_arguments", "type_parameters"];

fn is_operator_token(kind: &str, parent: Option<&str>, lang: Lang) -> bool {
    if matches!(kind, "<" | ">") && parent.is_some_and(|p| ANGLE_BRACKET_PARENTS.contains(&p)) {
        return false;
    }
    match lang {
        Lang::Go if GO_OPERATOR_TOKENS.contains(&kind) => true,
        Lang::Python if PY_OPERATOR_TOKENS.contains(&kind) => true,
        Lang::Python if PY_COMPARISON_TOKENS.contains(&kind) => parent == Some("comparison_operator"),
        _ => GENERIC_OPERATOR_TOKENS.contains(&kind),
    }
}

pub(crate) fn generic_is_operand_leaf(kind: &str, lang: Lang) -> bool {
    if lang == Lang::Go && go_is_operand_leaf(kind) {
        return true;
    }
    if lang == Lang::Rust && rust_is_operand_leaf(kind) {
        return true;
    }
    if lang.is_c_family() && c_is_operand_leaf(kind) {
        return true;
    }
    matches!(
        kind,
        "identifier"
            | "name"
            | "property_identifier"
            | "shorthand_property_identifier"
            | "type_identifier"
            | "constant"
            | "instance_variable"
            | "class_variable"
            | "global_variable"
            | "simple_symbol"
            | "integer"
            | "float"
            | "number"
            | "string_content"
            | "string_fragment"
            | "true"
            | "false"
            | "null"
            | "nil"
            | "none"
    )
}

pub(crate) fn generic_halstead(
    node: Node,
    parent: Option<&str>,
    src: &[u8],
    lang: Lang,
    operators: &mut Halstead,
    operands: &mut Halstead,
) {
    let kind = node.kind();
    if node.is_named() {
        if node.named_child_count() == 0 && generic_is_operand_leaf(kind, lang) {
            operands.add(node.utf8_text(src).unwrap_or("").chars().take(50).collect::<String>());
        }
    } else if is_operator_token(kind, parent, lang) {
        operators.add(kind);
    }
    let mut c = node.walk();
    if c.goto_first_child() {
        loop {
            generic_halstead(c.node(), Some(kind), src, lang, operators, operands);
            if !c.goto_next_sibling() {
                break;
            }
        }
    }
}

pub(crate) fn file_volume(root: Node, src: &[u8], lang: Lang) -> f64 {
    let mut operators = Halstead::default();
    let mut operands = Halstead::default();
    generic_halstead(root, None, src, lang, &mut operators, &mut operands);
    volume(operators.unique.len(), operands.unique.len(), operators.total, operands.total)
}
