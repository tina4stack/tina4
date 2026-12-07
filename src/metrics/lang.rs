// Copyright (c) 2026 Code Infinity
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Language detection, LOC (code-line) counting, and the rounding +
//! maintainability-index formula. Split out of the metrics engine (ADR-0002)
//! with no behaviour change; the formulas still mirror the retired metrics.py.

use std::path::Path;

// ── Languages ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Lang {
    Python,
    Php,
    Ruby,
    Ts, // TypeScript + TSX + JavaScript (parsed with the tsx grammar)
    Rust,
    // Two variants because they are two grammars and `Lang` is what picks the
    // grammar. Every rule past the parser is shared through `is_c_family`: the
    // node kinds the engine reads are named the same in both grammars.
    C,
    Cpp,
    Go,
}

impl Lang {
    pub(crate) fn from_path(path: &Path) -> Option<Lang> {
        match path.extension().and_then(|e| e.to_str())?.to_ascii_lowercase().as_str() {
            "py" | "pyw" => Some(Lang::Python),
            "php" => Some(Lang::Php),
            "rb" => Some(Lang::Ruby),
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => Some(Lang::Ts),
            "rs" => Some(Lang::Rust),
            // `.c` is C: valid C that names a variable `new` or `class` is an
            // ERROR under the C++ grammar. `.h` goes to C++, measured on both
            // corpora in plan/metrics-c-cpp.md: the C++ grammar reads plain C
            // headers at least as well as the C grammar and C++ headers far
            // better (Firebird .h: 2.16% damaged lines vs 9.57%).
            //
            // `.epp` is deliberately absent: it is gpre-preprocessed embedded
            // SQL, not C++, and would be measured as rubble.
            "c" => Some(Lang::C),
            "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" | "h" => Some(Lang::Cpp),
            "go" => Some(Lang::Go),
            _ => None,
        }
    }

    pub(crate) fn tree_sitter_language(self) -> tree_sitter::Language {
        match self {
            Lang::Python => tree_sitter_python::LANGUAGE.into(),
            Lang::Php => tree_sitter_php::LANGUAGE_PHP.into(),
            Lang::Ruby => tree_sitter_ruby::LANGUAGE.into(),
            Lang::Ts => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
            Lang::C => tree_sitter_c::LANGUAGE.into(),
            Lang::Cpp => tree_sitter_cpp::LANGUAGE.into(),
            Lang::Go => tree_sitter_go::LANGUAGE.into(),
        }
    }

    /// C or C++: the two share every rule except the grammar.
    pub(crate) fn is_c_family(self) -> bool {
        matches!(self, Lang::C | Lang::Cpp)
    }
}

// ── Rounding + MI formula (mirror metrics.py exactly) ─────────────────────────

pub(crate) fn round_dp(value: f64, dp: i32) -> f64 {
    let m = 10f64.powi(dp);
    (value * m).round() / m
}

/// MI = max(0, min(100, (171 - 5.2*ln(V) - 0.23*CC - 16.2*ln(LOC)) * 100/171)).
/// `V` is Halstead volume, `avg_cc` the mean per-function complexity, `loc` the
/// code-line count. Identical to `_maintainability_index` in metrics.py.
pub(crate) fn maintainability_index(volume: f64, avg_cc: f64, loc: usize) -> f64 {
    if loc == 0 {
        return 100.0;
    }
    let v = volume.max(1.0);
    let mi = 171.0 - 5.2 * v.ln() - 0.23 * avg_cc - 16.2 * (loc as f64).ln();
    (mi * 100.0 / 171.0).clamp(0.0, 100.0)
}

// ── LOC (code lines) ──────────────────────────────────────────────────────────
// Python rule is byte-for-byte what metrics.py uses: a line counts unless it is
// blank or (trimmed) starts with `#`. The others use the analogous line-comment
// prefixes for their language.

pub(crate) fn is_code_line(line: &str, lang: Lang) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return false;
    }
    match lang {
        Lang::Python | Lang::Ruby => !t.starts_with('#'),
        Lang::Php => !(t.starts_with("//") || t.starts_with('#') || t.starts_with("/*") || t.starts_with('*')),
        // Rust shares TypeScript's comment shapes exactly: `//` also covers the
        // doc forms `///` and `//!`, `/*` opens a block (which nests in Rust, but
        // that only matters to the parser, not to a line-prefix count), and a
        // leading `*` is the block-continuation convention.
        //
        // Known, deliberate limitation, identical to the one PHP and TS already
        // carry: a line that STARTS with a dereference (`*counter = 0;`) is read
        // as a comment continuation. Rust hits this more often than TS does, but
        // the point of ADR-0002 is one definition of LOC for every language, so
        // Rust does not get a private rule. It undercounts by a handful of lines
        // in the worst file, never enough to move an MI band.
        // C and C++ use the same comment shapes and carry the same `*ptr = x;`
        // limitation. Preprocessor lines (`#include`, `#ifdef`) are code.
        // Go has exactly the C comment shapes (`//`, `/* */`), so the same rule.
        Lang::Ts | Lang::Rust | Lang::C | Lang::Cpp | Lang::Go => !(t.starts_with("//") || t.starts_with("/*") || t.starts_with('*')),
    }
}

/// LOC for a whole source string. The analyser has the tree already and uses
/// `code_line_flags` directly; this parses its own, for the tests.
#[cfg(test)]
pub(crate) fn count_loc(source: &str, lang: Lang) -> usize {
    let mut parser = tree_sitter::Parser::new();
    let tree = parser
        .set_language(&lang.tree_sitter_language())
        .ok()
        .and_then(|_| parser.parse(source, None));
    match tree {
        Some(tree) => code_line_flags(tree.root_node(), source, lang).iter().filter(|c| **c).count(),
        None => source.lines().filter(|l| is_code_line(l, lang)).count(),
    }
}

/// Which lines are code, one flag per line of `source`.
///
/// Python and Ruby keep the line rule above, byte for byte what metrics.py
/// counts. The brace languages ask the parser instead: a line is code when a
/// token that is not part of a comment sits on it. The prefix rule could not
/// see that the middle of a `/* ... */` block is comment when its lines do not
/// start with `*` (a licence header counted as code), and it read a line that
/// starts with a dereference, `*p = 1;`, as a comment.
pub(crate) fn code_line_flags(root: tree_sitter::Node, source: &str, lang: Lang) -> Vec<bool> {
    if matches!(lang, Lang::Python | Lang::Ruby) {
        return source.lines().map(|l| is_code_line(l, lang)).collect();
    }
    let lines: Vec<&str> = source.lines().collect();
    let mut flags = vec![false; lines.len()];
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind().contains("comment") {
            continue;
        }
        if node.child_count() == 0 {
            if node.start_byte() < node.end_byte() {
                let last = node.end_position().row.min(flags.len().saturating_sub(1));
                // A token spanning rows (a multi-line string) covers its blank
                // rows too, and a blank row is never code.
                for row in node.start_position().row..=last {
                    flags[row] = !lines[row].trim().is_empty();
                }
            }
            continue;
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    flags
}
