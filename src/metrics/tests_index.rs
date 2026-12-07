// Copyright (c) 2026 Code Infinity
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pragmatic test-reference detection for the untested-module offender. Split out of the metrics engine (ADR-0002); behaviour unchanged.

use super::*;

// ── Test detection (pragmatic; drives only the `info untested` offender) ────────
// A best-effort, language-agnostic reimplementation — NOT a byte-exact port of
// metrics.py's Python-dotted-path heuristic. It never affects `--fail-on`
// (untested is `info`). Signals: a dedicated test file named for the module, or a
// test file that mentions the module stem on an import/require/use line.

#[derive(Default)]
pub(crate) struct TestIndex {
    pub(crate) file_names: HashSet<String>,
    pub(crate) contents: Vec<String>,
    pub(crate) import_subjects: HashMap<Lang, HashSet<String>>,
}

pub(crate) fn normalise_reference_subject(value: &str) -> String {
    value
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

impl TestIndex {
    pub(crate) fn add(&mut self, file: &Path, content: String) {
        if let Some(name) = file.file_name().and_then(|name| name.to_str()) {
            self.file_names.insert(name.to_ascii_lowercase());
        }
        if let Some(lang) = Lang::from_path(file) {
            let mut parser = Parser::new();
            if parser.set_language(&lang.tree_sitter_language()).is_ok() {
                if let Some(tree) = parser.parse(&content, None) {
                    let subjects = self.import_subjects.entry(lang).or_default();
                    for specifier in extract_import_specs(tree.root_node(), lang, content.as_bytes()) {
                        let without_extension = [
                            ".tsx", ".ts", ".jsx", ".js", ".mjs", ".cjs", ".py", ".php", ".rb", ".rs",
                            ".hpp", ".hxx", ".hh", ".h", ".cpp", ".cxx", ".cc", ".c",
                        ]
                        .iter()
                        .find_map(|extension| specifier.strip_suffix(extension))
                        .unwrap_or(&specifier);
                        let subject = without_extension
                            .rsplit(['/', '\\', '.', ':'])
                            .find(|part| !part.is_empty())
                            .unwrap_or("");
                        subjects.insert(normalise_reference_subject(subject));
                    }
                }
            }
        }
        self.contents.push(content);
    }
}

pub(crate) fn build_test_index(root: &str) -> TestIndex {
    let mut index = TestIndex::default();
    let base = {
        let p = Path::new(root);
        if p.is_file() { p.parent().map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")) } else { p.to_path_buf() }
    };
    // Test dirs in the scan root and up to 5 of its ancestors. Not the working
    // directory: scanning another tree from here must not let this tree's tests
    // mark that tree's files as tested.
    // Absolute first: a relative `src` has no parent to walk up to.
    let base = fs::canonicalize(&base).unwrap_or(base);
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut cur = base.clone();
    for _ in 0..6 {
        roots.push(cur.clone());
        match cur.parent() {
            Some(p) if p != cur && !p.as_os_str().is_empty() => cur = p.to_path_buf(),
            _ => break,
        }
    }
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut add_files = |index: &mut TestIndex, files: Vec<PathBuf>| {
        for f in files {
            let key = fs::canonicalize(&f).unwrap_or_else(|_| f.clone());
            if seen.insert(key) {
                if let Ok(c) = fs::read_to_string(&f) {
                    index.add(&f, c);
                }
            }
        }
    };
    for r in roots {
        for td in ["tests", "test", "spec"] {
            let dir = r.join(td);
            if dir.is_dir() {
                let mut tf = Vec::new();
                walk_dir(&dir, &mut tf, &[], true);
                add_files(&mut index, tf);
            }
        }
    }
    // Tests that sit beside the code: Go's `x_test.go`, GoogleTest's
    // `foo_test.cc` next to `foo.cc`, a colocated `x.test.ts`. They are not in
    // any test dir, so without this every such module reads as untested.
    let mut beside = Vec::new();
    walk_dir(&base, &mut beside, &[], true);
    beside.retain(|f| is_default_non_production_source(f));
    add_files(&mut index, beside);
    index
}

/// A function or method that is not inside another function or a class: the
/// names a test would call directly. A Ruby `module` is a namespace, not a class.
fn is_top_level_callable(node: Node, lang: Lang) -> bool {
    if !is_free_callable(node, lang) {
        return false;
    }
    let mut parent = node.parent();
    while let Some(ancestor) = parent {
        let inside_function = ancestor.is_named() && is_function_node(ancestor.kind(), lang);
        let inside_class = is_class_node(ancestor.kind(), lang)
            && !(lang == Lang::Ruby && ancestor.kind() == "module");
        if inside_function || inside_class {
            return false;
        }
        parent = ancestor.parent();
    }
    true
}

/// A callable that is not a member of a type. A Go method is declared at the
/// top level but belongs to its receiver type, and its short name (`String`,
/// `Close`) collides constantly; the receiver type is already a declared name.
fn is_free_callable(node: Node, lang: Lang) -> bool {
    let go_method = lang == Lang::Go && node.kind() == "method_declaration";
    node.is_named() && is_function_node(node.kind(), lang) && !go_method
}

/// A type this file declares. `struct foo *p;` is a struct_specifier with no
/// body: a REFERENCE to a type declared elsewhere, so it must not read as this
/// file declaring it.
fn declares_type(node: Node, lang: Lang) -> bool {
    is_type_decl_node(node.kind(), lang)
        && !(lang.is_c_family() && node.child_by_field_name("body").is_none())
}

/// The name a test could reference this node by, if it declares one.
fn reference_name(node: Node, lang: Lang, src: &[u8]) -> Option<String> {
    if lang.is_c_family() && node.kind() == "type_definition" {
        // `typedef struct { .. } Point;` is how C names a type: the name is the
        // declarator, and the struct inside has no name of its own.
        return node
            .child_by_field_name("declarator")
            .filter(|d| d.kind() == "type_identifier")
            .and_then(|d| d.utf8_text(src).ok())
            .map(str::to_string);
    }
    if !(declares_type(node, lang) || is_top_level_callable(node, lang)) {
        return None;
    }
    let name = node_name(node, src)?;
    if lang.is_c_family() && is_c_private_function(node, &name, src) {
        return None;
    }
    Some(name)
}

/// `main` and file-local `static` functions are not something a test calls by
/// name. `main` in particular appears in every C test program, so counting it
/// marked any main.c as tested.
fn is_c_private_function(node: Node, name: &str, src: &[u8]) -> bool {
    if node.kind() != "function_definition" {
        return false;
    }
    let mut cursor = node.walk();
    let is_static = node.children(&mut cursor).any(|c| {
        c.kind() == "storage_class_specifier" && c.utf8_text(src).is_ok_and(|t| t == "static")
    });
    is_static || name == "main"
}

/// Publicly referenceable names declared by this source file.
///
/// A test may import through a package barrel and never mention the file stem.
/// Named types and top-level callables are therefore valid reference signals.
/// Nested helpers and class methods are excluded because their short names
/// collide constantly and the containing type is the honest public subject.
pub(crate) fn declared_reference_names(source: &str, lang: Lang) -> Vec<String> {
    let mut parser = Parser::new();
    if parser.set_language(&lang.tree_sitter_language()).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(source, None) else { return Vec::new() };
    let bytes = source.as_bytes();
    let mut names = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if let Some(name) = reference_name(node, lang, bytes) {
            names.push(name);
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            stack.push(child);
        }
    }
    names
}

/// True when `needle` appears in `haystack` as a whole identifier.
///
/// A substring match would let `Order` mark `OrderItem` as tested, and every
/// 3-char name would collide constantly. Identifier characters on either side
/// disqualify the hit.
pub(crate) fn mentions_symbol(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let n = needle.len();
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut from = 0usize;
    while let Some(rel) = haystack[from..].find(needle) {
        let start = from + rel;
        let end = start + n;
        let before_ok = start == 0 || !is_ident(bytes[start - 1]);
        let after_ok = end == bytes.len() || !is_ident(bytes[end]);
        if before_ok && after_ok {
            return true;
        }
        from = start + 1;
    }
    false
}

pub(crate) fn module_has_tests(file: &Path, idx: &TestIndex, declared_types: &[String]) -> bool {
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let stem = if matches!(stem, "__init__" | "index" | "mod") {
        file.parent().and_then(|p| p.file_name()).and_then(|s| s.to_str()).unwrap_or(stem)
    } else {
        stem
    };
    if stem.is_empty() {
        return false;
    }
    let stem_l = stem.to_ascii_lowercase();
    // Stage 1: a dedicated test file named for this module.
    //
    // `{stem}test.` covers PHPUnit's PascalCase convention (Metrics.php ->
    // MetricsTest.php), which every other pattern here misses because it uses no
    // separator. Stage 3 cannot rescue it either: whole-identifier matching
    // correctly refuses to find `Widget` inside `WidgetTest`. Comparison is
    // lowercased and anchored with starts_with, so `Base` never matches
    // `DatabaseTest.php`.
    for pat in [
        format!("test_{stem_l}."),
        format!("test_{stem_l}s."),
        format!("{stem_l}_test."),
        format!("{stem_l}_spec."),
        format!("{stem_l}.test."),
        format!("{stem_l}.spec."),
        format!("{stem_l}test."),
    ] {
        if idx.file_names.iter().any(|n| n.starts_with(&pat)) {
            return true;
        }
    }
    // Stage 2: a parsed import/require/use/dynamic-import specifier that names
    // this module. Tests are parsed once while building the index, not once per
    // production file; this keeps the scan linear in the corpus size.
    let source_lang = Lang::from_path(file);
    if source_lang
        .and_then(|lang| idx.import_subjects.get(&lang))
        .is_some_and(|subjects| subjects.contains(&normalise_reference_subject(stem)))
    {
        return true;
    }
    // Stage 3: a TYPE DECLARED here is referenced by a test.
    //
    // A test that imports through the package root (`from src import ORM`) never
    // mentions the module's file stem, so stages 1 and 2 both miss it and a
    // well-tested module is reported untested. The class symbol is the only
    // signal in that case, and it is a real one.
    //
    // No minimum name length. A >3-char gate was the bug the Python master
    // fixed: it silently excluded exactly the short framework types that matter
    // most (ORM, Api, Log). Whole-identifier matching is what keeps a short name
    // honest, not a length floor.
    for ty in declared_types {
        for content in &idx.contents {
            if mentions_symbol(content, ty) {
                return true;
            }
        }
    }
    false
}

/// Rust keeps its unit tests INSIDE the file they test, behind `#[cfg(test)]`,
/// rather than in a sibling `tests/` tree. Every stage of `module_has_tests`
/// looks for an external test file, so without this the convention reads as "no
/// test anywhere" and every single .rs file raises a false `untested` offender —
/// which is exactly the noise that makes an offender list get ignored.
///
/// Matched on the source text, not the AST: `#[cfg(test)]` is an attribute whose
/// node shape varies across grammar versions, and the string is unambiguous.
pub(crate) fn rust_has_inline_tests(source: &str) -> bool {
    source.contains("#[cfg(test)]")
}

/// A file the engine REFUSED to measure because too little of it parsed.
///
/// Deliberately a first-class part of the report rather than an omission. A
/// refused file is excluded from `file_metrics` so it cannot skew an average
/// with numbers derived from rubble, and listed here so it is never merely
/// ABSENT - "the engine could not read this" and "this file is fine" must not
/// look the same to anyone reading the output.
#[derive(Serialize, Clone, Debug)]
pub(crate) struct RefusedFile {
    pub path: String,
    /// Fraction of lines that parsed cleanly, rounded to 3 dp.
    pub parse_health: f64,
    pub lines: usize,
    pub reason: String,
}
