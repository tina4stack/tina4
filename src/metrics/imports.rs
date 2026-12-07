// Copyright (c) 2026 Code Infinity
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Per-language import extraction and internal coupling resolution. Split out of the metrics engine (ADR-0002); behaviour
//! unchanged. `use super::*` shares Lang and the tree-sitter types.

use super::*;

// ── Coupling (efferent) ───────────────────────────────────────────────────────

pub(crate) fn is_import_node(kind: &str, lang: Lang) -> bool {
    match lang {
        Lang::Python => matches!(kind, "import_statement" | "import_from_statement"),
        Lang::Php => matches!(kind, "namespace_use_declaration" | "require_once_expression"
            | "require_expression" | "include_expression" | "include_once_expression"),
        Lang::Ruby => false, // require is a plain method call — counted below
        Lang::Ts => matches!(kind, "import_statement"),
        Lang::Rust => matches!(kind, "use_declaration" | "mod_item"),
        Lang::C | Lang::Cpp => kind == "preproc_include",
        Lang::Go => kind == "import_spec",
    }
}

/// Strip one layer of quoting from a string-literal node's text.
pub(crate) fn unquote(raw: &str) -> String {
    let t = raw.trim();
    let t = t.strip_prefix("b").unwrap_or(t); // php b"" / rb byte-ish prefixes
    for q in ['"', '\'', '`'] {
        if let Some(inner) = t.strip_prefix(q).and_then(|s| s.strip_suffix(q)) {
            return inner.to_string();
        }
    }
    t.to_string()
}

/// The first string literal anywhere under `node` (import/require argument).
pub(crate) fn first_string_literal(node: Node, src: &[u8]) -> Option<String> {
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if n.kind().contains("string") && n.child_count() == 0 || n.kind() == "string" {
            if let Ok(t) = n.utf8_text(src) {
                let u = unquote(t);
                if !u.is_empty() {
                    return Some(u);
                }
            }
        }
        let mut c = n.walk();
        for child in n.children(&mut c) {
            stack.push(child);
        }
    }
    None
}

/// Every import SPECIFIER the file writes, as written in the source: a Python
/// dotted module, a TS module specifier, a Ruby require argument, a PHP `use`
/// path or include target. Resolution to a file happens later, in
/// `analyze_targets`, because it needs to know every file in the scan.
pub(crate) fn extract_import_specs(root: Node, lang: Lang, src: &[u8]) -> Vec<String> {
    let mut specs: Vec<String> = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        match lang {
            Lang::Python => py_import_specs(node, kind, src, &mut specs),
            Lang::Ts => ts_import_specs(node, kind, src, &mut specs),
            Lang::Php => php_import_specs(node, kind, src, &mut specs),
            Lang::Rust => rust_import_specs(node, kind, src, &mut specs),
            Lang::Ruby => ruby_import_specs(node, kind, src, &mut specs),
            Lang::C | Lang::Cpp => c_import_specs(node, kind, src, &mut specs),
            Lang::Go => go_import_specs(node, kind, src, &mut specs),
        }
        let mut c = node.walk();
        for child in node.children(&mut c) {
            stack.push(child);
        }
    }
    // Deduplicate: referencing the same module thirty times is ONE dependency,
    // not thirty. Without this, PHP's inline-FQN idiom would inflate dep_count
    // (the dashboard badge) enormously while the edge set stayed correct.
    specs.sort();
    specs.dedup();
    specs
}

/// Python import specifiers for one AST node (split out of extract_import_specs).
pub(crate) fn py_import_specs(node: Node, kind: &str, src: &[u8], specs: &mut Vec<String>) {
    if kind == "import_from_statement" {
        // `from X import y` -> X (may be relative: `.`, `..pkg`)
        if let Some(m) = node.child_by_field_name("module_name") {
            if let Ok(t) = m.utf8_text(src) {
                specs.push(t.trim().to_string());
            }
        } else if let Ok(t) = node.utf8_text(src) {
            // bare `from . import x` — module_name absent in some grammars
            if let Some(rest) = t.trim().strip_prefix("from ") {
                let dots: String =
                    rest.chars().take_while(|c| *c == '.').collect();
                if !dots.is_empty() {
                    specs.push(dots);
                }
            }
        }
    }
    if kind == "import_statement" {
        // `import a.b, c` -> each dotted_name
        let mut c = node.walk();
        for child in node.children(&mut c) {
            match child.kind() {
                "dotted_name" => {
                    if let Ok(t) = child.utf8_text(src) {
                        specs.push(t.trim().to_string());
                    }
                }
                "aliased_import" => {
                    if let Some(n) = child.child_by_field_name("name") {
                        if let Ok(t) = n.utf8_text(src) {
                            specs.push(t.trim().to_string());
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// TypeScript/JS import specifiers for one AST node.
pub(crate) fn ts_import_specs(node: Node, kind: &str, src: &[u8], specs: &mut Vec<String>) {
    if kind == "import_statement" {
        if let Some(s) = node.child_by_field_name("source") {
            if let Ok(t) = s.utf8_text(src) {
                specs.push(unquote(t));
            }
        } else if let Some(s) = first_string_literal(node, src) {
            specs.push(s);
        }
    }
    if kind == "call_expression" {
        let function = node
            .child_by_field_name("function")
            .and_then(|function| function.utf8_text(src).ok())
            .unwrap_or("");
        if matches!(function, "import" | "require") {
            if let Some(specifier) = first_string_literal(node, src) {
                specs.push(specifier);
            }
        }
    }
}

/// PHP import specifiers for one AST node (use-clauses, require/include, and the
/// dominant inline fully-qualified reference idiom).
pub(crate) fn php_import_specs(node: Node, kind: &str, src: &[u8], specs: &mut Vec<String>) {
    // `use Tina4\Frond;` and `use Tina4\{A, B};` nest the path one level
    // down, inside a namespace_use_clause / -group-clause - matching only
    // the outer declaration's DIRECT children found nothing at all, which
    // is why PHP produced zero edges across 138 files.
    if matches!(kind, "namespace_use_clause" | "namespace_use_group_clause") {
        let mut c = node.walk();
        for child in node.children(&mut c) {
            if child.kind().contains("qualified_name") || child.kind() == "name" {
                if let Ok(t) = child.utf8_text(src) {
                    let t = t.trim();
                    if !t.is_empty() {
                        specs.push(t.to_string());
                    }
                    break; // the first name is the path; the rest is `as Alias`
                }
            }
        }
    }
    if matches!(kind, "require_once_expression" | "require_expression" | "include_expression" | "include_once_expression") {
        if let Some(s) = first_string_literal(node, src) {
            specs.push(s);
        }
    }
    // PHP's DOMINANT idiom is not `use` at all - it is an inline
    // fully-qualified reference, `\Tina4\Database::create(...)`, resolved
    // by the autoloader. In the real framework that is 243 references
    // against 72 `use` statements, so counting only `use` understated
    // PHP coupling by roughly 3-4x. A namespaced reference IS a
    // dependency; require a backslash so bare function calls are ignored.
    if kind.contains("qualified_name") {
        if let Ok(t) = node.utf8_text(src) {
            let t = t.trim();
            if t.contains('\\') && t.len() > 1 {
                specs.push(t.to_string());
            }
        }
    }
}

/// Rust import specifiers for one AST node (use-declarations and bodyless mod items).
pub(crate) fn rust_import_specs(node: Node, kind: &str, src: &[u8], specs: &mut Vec<String>) {
    // `use crate::console::icon_ok;` -> "crate::console::icon_ok". The
    // whole path is kept as written and narrowed to a file in
    // `resolve_import`, which is the only place that knows the file set.
    if kind == "use_declaration" {
        if let Some(arg) = node.child_by_field_name("argument") {
            if let Ok(t) = arg.utf8_text(src) {
                // `use std::{fs, io}` -> keep the `std::` stem only; a
                // brace group is always external here (an intra-crate
                // group would still resolve through its stem).
                let head = t.split('{').next().unwrap_or(t).trim().trim_end_matches("::");
                if !head.is_empty() {
                    specs.push(head.to_string());
                }
            }
        }
    }
    // `mod agent;` with NO body is a declaration that agent.rs (or
    // agent/mod.rs) is part of this crate - the strongest internal edge
    // Rust has, and the one that wires main.rs to every other file in
    // this CLI. `mod x { .. }` with a body is an inline module and no
    // edge at all, so the bodyless form is what qualifies.
    if kind == "mod_item" && node.child_by_field_name("body").is_none() {
        if let Some(n) = node.child_by_field_name("name") {
            if let Ok(t) = n.utf8_text(src) {
                specs.push(format!("mod:{}", t.trim()));
            }
        }
    }
}

/// C / C++ import specifiers: `#include "x.h"` only.
///
/// `#include <vector>` is a `system_lib_string`, not a `string_literal`, and is
/// skipped here rather than at resolution: it names the toolchain's or a
/// third-party search path, never a file in this tree, so it is not coupling and
/// does not belong in `dep_count`'s "imports as written" either - a C++ file
/// pulling in ten standard headers is not ten times more coupled.
pub(crate) fn c_import_specs(node: Node, kind: &str, src: &[u8], specs: &mut Vec<String>) {
    if kind != "preproc_include" {
        return;
    }
    if let Some(path) = node.child_by_field_name("path") {
        if path.kind() == "string_literal" {
            if let Ok(t) = path.utf8_text(src) {
                let inner = unquote(t);
                if !inner.is_empty() {
                    specs.push(inner);
                }
            }
        }
    }
}

/// Go import specifiers: the path of every `import_spec`, as written, whether
/// it is grouped, aliased (`str "strings"`), blank (`_ "embed"`) or dot-imported.
/// Standard-library paths are kept here, like C's quoted includes are: whether
/// one is internal is decided at resolution, against go.mod.
pub(crate) fn go_import_specs(node: Node, kind: &str, src: &[u8], specs: &mut Vec<String>) {
    if kind != "import_spec" {
        return;
    }
    if let Some(t) = node.child_by_field_name("path").and_then(|p| p.utf8_text(src).ok()) {
        let inner = unquote(t);
        if !inner.is_empty() {
            specs.push(inner);
        }
    }
}

/// Ruby import specifiers for one AST node (require/require_relative/load/autoload).
pub(crate) fn ruby_import_specs(node: Node, kind: &str, src: &[u8], specs: &mut Vec<String>) {
    if kind == "call" {
        if let Some(m) = node
            .child_by_field_name("method")
            .and_then(|n| n.utf8_text(src).ok())
        {
            if matches!(m, "require" | "require_relative" | "load" | "autoload") {
                if let Some(args) = node.child_by_field_name("arguments") {
                    if let Some(s) = first_string_literal(args, src) {
                        // `autoload :Sym, "path"` -> the path is the literal
                        specs.push(s);
                    }
                }
            }
        }
    }
}

/// Normalise a candidate path: drop `./`, collapse `a/../b`, unify separators.
pub(crate) fn normalise_path(raw: &str) -> String {
    let unified = raw.replace('\\', "/");
    let mut out: Vec<&str> = Vec::new();
    for seg in unified.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            s => out.push(s),
        }
    }
    out.join("/")
}

/// The directory part of a relative file path ("a/b/c.py" -> "a/b").
pub(crate) fn parent_dir(rel: &str) -> String {
    match rel.rfind('/') {
        Some(i) => rel[..i].to_string(),
        None => String::new(),
    }
}

/// Resolve one import specifier to a file INSIDE the scanned set, or None when
/// it points outside it (stdlib, a third-party package, a generated asset).
///
/// Only internal edges become coupling, so an unresolvable specifier is not an
/// error - it is simply an external dependency and is excluded by design.
pub(crate) fn resolve_import(
    spec: &str,
    from_rel: &str,
    lang: Lang,
    paths: &HashSet<String>,
    root_pkg: Option<&str>,
) -> Option<String> {
    let dir = parent_dir(from_rel);
    let candidates = match lang {
        Lang::Python => py_resolve_candidates(spec, &dir, root_pkg),
        Lang::Ts => ts_resolve_candidates(spec, &dir),
        Lang::Ruby => ruby_resolve_candidates(spec, &dir, root_pkg),
        Lang::Rust => rust_resolve_candidates(spec, from_rel),
        Lang::Php => php_resolve_candidates(spec, &dir, root_pkg),
        Lang::C | Lang::Cpp => c_resolve_candidates(spec, &dir),
        // A Go import names a package (a directory), not a file, so it can
        // resolve to several files at once; see `resolve_import_targets`.
        Lang::Go => go_package_files(spec, from_rel, paths, root_pkg),
    };

    candidates
        .into_iter()
        .find(|c| !c.is_empty() && c != from_rel && paths.contains(c))
}

/// Every file an import specifier reaches inside the scanned set.
///
/// One file for every language but Go. A Go import names a PACKAGE, which is a
/// directory of files that all see each other, so the honest edge set is one
/// edge to each non-test `.go` file in that directory: a change to any of them
/// can break the importer, and each of them is depended on by it. Picking one
/// "representative" file instead would pile the whole package's afferent
/// coupling onto an arbitrary file and leave its siblings reading as unused.
/// Go resolves against `go_mods` (see `go_modules`); every other language
/// against `root_pkg`.
pub(crate) fn resolve_import_targets(
    spec: &str,
    from_rel: &str,
    lang: Lang,
    paths: &HashSet<String>,
    root_pkg: Option<&str>,
    go_mods: &[GoModule],
) -> Vec<String> {
    if lang == Lang::Go {
        return go_resolve_targets(spec, from_rel, paths, go_mods);
    }
    resolve_import(spec, from_rel, lang, paths, root_pkg).into_iter().collect()
}

/// Efferent coupling of `from_rel`: how many internal things it depends on.
/// A file for every language but Go, whose unit is the package: the
/// dependency graph keeps one edge per file of an imported package (so each
/// file's afferent count is honest), but splitting a package into more files
/// must not make its importers look more coupled. Consul's Go files averaged
/// 53 outgoing edges for that reason alone.
pub(crate) fn efferent_units(from_rel: &str, targets: &[String]) -> usize {
    if !from_rel.ends_with(".go") {
        return targets.len();
    }
    targets.iter().map(|t| parent_dir(t)).collect::<HashSet<String>>().len()
}

/// The scan-root directory a Go import path names, or None when it is outside
/// this module. `module_root` is the import path of the scan root itself: the
/// go.mod `module` line, plus the scan root's offset under go.mod's directory
/// (see `go_scan_import_root`). Without a go.mod nothing resolves, which is
/// right: with no module path there is no way to tell `example.com/x/db` from a
/// dependency. The standard library (`fmt`, `net/http`) never starts with the
/// module path, so it is external without a list of its packages.
pub(crate) fn go_package_dir(spec: &str, module_root: &str) -> Option<String> {
    // The standard library's own module (`module std`) has no prefix: inside
    // GOROOT/src, `net/http` IS the directory net/http.
    if module_root.is_empty() {
        return Some(spec.to_string());
    }
    if spec == module_root {
        return Some(String::new());
    }
    spec.strip_prefix(module_root)?.strip_prefix('/').map(str::to_string)
}

/// One Go module the scan can resolve into: the import path that maps onto
/// `dir`, a directory relative to the scan root ("" for the scan root itself).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GoModule {
    pub(crate) prefix: String,
    pub(crate) dir: String,
}

/// Every Go module the scan covers, longest import path first. The module
/// around the scan root (see `go_scan_import_root`), plus each go.mod inside
/// the scanned tree: a `go.work` workspace or a repository of several modules
/// (etcd keeps 14) imports across them by module path, and with only the
/// outer go.mod read almost none of those imports resolve. Longest prefix
/// first is Go's own rule: `example.com/app/server` belongs to the nested
/// module of that name, not to a `server` package of `example.com/app`.
pub(crate) fn go_modules(scan_root: &str, paths: &HashSet<String>) -> Vec<GoModule> {
    let mut modules: Vec<GoModule> = Vec::new();
    if let Some(prefix) = go_scan_import_root(scan_root) {
        modules.push(GoModule { prefix, dir: String::new() });
    }
    let root = Path::new(scan_root);
    if root.is_dir() {
        // Directories holding Go files and their ancestors up to the scan root:
        // a go.mod can only matter where it has Go source below it.
        let mut dirs: HashSet<String> = HashSet::new();
        for p in paths.iter().filter(|p| p.ends_with(".go")) {
            let mut d = parent_dir(p);
            while !d.is_empty() && dirs.insert(d.clone()) {
                d = parent_dir(&d);
            }
        }
        let mut dirs: Vec<String> = dirs.into_iter().collect();
        dirs.sort();
        for d in dirs {
            let Ok(text) = fs::read_to_string(root.join(&d).join("go.mod")) else { continue };
            if let Some(module) = go_mod_module_path(&text) {
                let prefix = if module == "std" { String::new() } else { module };
                modules.push(GoModule { prefix, dir: d });
            }
        }
    }
    modules.sort_by(|a, b| b.prefix.len().cmp(&a.prefix.len()));
    modules
}

/// Non-test `.go` files of the package `spec` names, sorted. The importing
/// file's own module answers first, the way the go command builds a module's
/// own packages from itself; then the remaining modules, longest import path
/// first. A module only answers when the package has files in it: consul keeps
/// a test-fixture module that declares `github.com/hashicorp/consul/agent/structs`,
/// and the root module's 50,000 imports of the real package must not land on
/// that stub. The importing file itself is never its own target.
pub(crate) fn go_resolve_targets(
    spec: &str,
    from_rel: &str,
    paths: &HashSet<String>,
    modules: &[GoModule],
) -> Vec<String> {
    let own = modules
        .iter()
        .filter(|m| m.dir.is_empty() || from_rel.starts_with(&format!("{}/", m.dir)))
        .max_by_key(|m| m.dir.len());
    own.into_iter()
        .chain(modules.iter())
        .find_map(|m| {
            let sub = go_package_dir(spec, &m.prefix)?;
            let dir = match (m.dir.is_empty(), sub.is_empty()) {
                (true, _) => sub,
                (false, true) => m.dir.clone(),
                (false, false) => format!("{}/{sub}", m.dir),
            };
            let files = go_dir_files(&dir, from_rel, paths);
            (!files.is_empty()).then_some(files)
        })
        .unwrap_or_default()
}

/// Non-test `.go` files directly in `dir`, sorted, without `from_rel`.
fn go_dir_files(dir: &str, from_rel: &str, paths: &HashSet<String>) -> Vec<String> {
    let mut files: Vec<String> = paths
        .iter()
        .filter(|p| p.ends_with(".go") && !p.ends_with("_test.go") && p.as_str() != from_rel)
        .filter(|p| parent_dir(p) == dir)
        .cloned()
        .collect();
    files.sort();
    files
}

/// `go_resolve_targets` against the single module around the scan root.
pub(crate) fn go_package_files(
    spec: &str,
    from_rel: &str,
    paths: &HashSet<String>,
    module_root: Option<&str>,
) -> Vec<String> {
    let modules: Vec<GoModule> =
        module_root.map(|prefix| GoModule { prefix: prefix.to_string(), dir: String::new() }).into_iter().collect();
    go_resolve_targets(spec, from_rel, paths, &modules)
}

/// The import path of the scan root: the `module` line of the nearest go.mod
/// at or above it, joined with the scan root's path below that go.mod. Scanning
/// `internal/` of `module example.com/app` gives `example.com/app/internal`, so
/// `example.com/app/internal/db` resolves to the scanned directory `db`. Under
/// `module std` the path below go.mod is the import path on its own.
pub(crate) fn go_scan_import_root(scan_root: &str) -> Option<String> {
    let root = Path::new(scan_root);
    let dir = if root.is_file() { root.parent()?.to_path_buf() } else { root.to_path_buf() };
    let dir = fs::canonicalize(&dir).ok()?;
    let module_dir = dir.ancestors().find(|d| d.join("go.mod").is_file())?;
    let module = go_mod_module_path(&fs::read_to_string(module_dir.join("go.mod")).unwrap_or_default())?;
    // `module_dir` is an ancestor of `dir`, so the prefix always strips.
    let below = dir.strip_prefix(module_dir).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    Some(match (module == "std", below.is_empty()) {
        (true, _) => below,
        (false, true) => module,
        (false, false) => format!("{module}/{below}"),
    })
}

/// The module path from go.mod's `module` directive. Quoting and a trailing
/// `//` comment are both legal there.
pub(crate) fn go_mod_module_path(go_mod: &str) -> Option<String> {
    go_mod.lines().find_map(go_module_directive)
}

fn go_module_directive(line: &str) -> Option<String> {
    let rest = line.trim().strip_prefix("module")?;
    let path = rest.split("//").next().unwrap_or("").trim().trim_matches('"').trim_matches('`');
    (!path.is_empty() && rest.starts_with([' ', '\t'])).then(|| path.to_string())
}

/// Python: relative dots climb package levels; absolute names map onto the
/// scan tree, with the scan root's basename as an implicit package prefix.
pub(crate) fn py_resolve_candidates(spec: &str, dir: &str, root_pkg: Option<&str>) -> Vec<String> {
    let mut candidates: Vec<String> = Vec::new();
    let mut push = |c: String| candidates.push(normalise_path(&c));
    // Leading dots = relative import; each dot climbs one package level.
    let dots = spec.chars().take_while(|c| *c == '.').count();
    let tail = spec.trim_start_matches('.').replace('.', "/");
    if dots > 0 {
        let mut base = dir.to_string();
        for _ in 1..dots {
            base = parent_dir(&base);
        }
        let joined = if tail.is_empty() {
            base.clone()
        } else if base.is_empty() {
            tail.clone()
        } else {
            format!("{base}/{tail}")
        };
        push(format!("{joined}.py"));
        push(format!("{joined}/__init__.py"));
    } else {
        push(format!("{tail}.py"));
        push(format!("{tail}/__init__.py"));
        // Absolute intra-package import: `tina4_python.debug` while the
        // scan root IS tina4_python, so the package prefix is implicit.
        if let Some(pkg) = root_pkg {
            if let Some(rest) = tail.strip_prefix(&format!("{pkg}/")) {
                push(format!("{rest}.py"));
                push(format!("{rest}/__init__.py"));
            }
        }
    }
    candidates
}

/// TypeScript / JS: only a relative specifier can be internal; probe the usual
/// extensions and index files, and treat a ".js" import as the ".ts" source.
pub(crate) fn ts_resolve_candidates(spec: &str, dir: &str) -> Vec<String> {
    // Only a relative specifier can be internal; bare ones are packages.
    if !(spec.starts_with('.') || spec.starts_with('/')) {
        return Vec::new();
    }
    let mut candidates: Vec<String> = Vec::new();
    let mut push = |c: String| candidates.push(normalise_path(&c));
    let joined = if dir.is_empty() {
        spec.to_string()
    } else {
        format!("{dir}/{spec}")
    };
    let base = normalise_path(&joined);
    // TS source may import a ".js" path that is really the ".ts" file.
    let stem = base
        .strip_suffix(".js")
        .or_else(|| base.strip_suffix(".mjs"))
        .unwrap_or(&base)
        .to_string();
    for ext in ["ts", "tsx", "js", "mjs", "jsx"] {
        push(format!("{stem}.{ext}"));
        push(format!("{stem}/index.{ext}"));
    }
    push(base.clone());
    candidates
}

/// Ruby: require_relative is dir-relative; require is load-path-relative.
pub(crate) fn ruby_resolve_candidates(spec: &str, dir: &str, root_pkg: Option<&str>) -> Vec<String> {
    let mut candidates: Vec<String> = Vec::new();
    let mut push = |c: String| candidates.push(normalise_path(&c));
    let cleaned = spec.trim_end_matches(".rb");
    // require_relative is dir-relative; require is load-path-relative.
    let joined = if dir.is_empty() {
        cleaned.to_string()
    } else {
        format!("{dir}/{cleaned}")
    };
    push(format!("{joined}.rb"));
    push(format!("{cleaned}.rb"));
    push(format!("lib/{cleaned}.rb"));
    if let Some(pkg) = root_pkg {
        if let Some(rest) = cleaned.strip_prefix(&format!("{pkg}/")) {
            push(format!("{rest}.rb"));
        }
    }
    candidates
}

/// Rust resolution, single-crate layout (what this CLI is).
///
/// Two specifier shapes reach here. `mod:agent` is a bodyless `mod`
/// declaration and names a sibling file directly. Everything else is a
/// `use` path, where only the leading segment says whether it can be
/// internal at all: `crate` / `self` / `super` can, a bare first segment
/// (`std`, `clap`, `serde`) is an external crate and must resolve to None
/// or every third-party import would be miscounted as internal coupling.
///
/// A `use` path mixes module segments with the ITEM it imports
/// (`crate::console::icon_ok` = module `console`, item `icon_ok`), and
/// nothing in the path says where the split is. So each prefix is offered
/// longest-first and the file set decides.
pub(crate) fn rust_resolve_candidates(spec: &str, from_rel: &str) -> Vec<String> {
    let module = rust_module_dir(from_rel);
    let mut candidates: Vec<String> = Vec::new();
    let mut push = |c: String| candidates.push(normalise_path(&c));
    if let Some(m) = spec.strip_prefix("mod:") {
        // `mod x;` names a child of THIS module: from main.rs or mod.rs that is
        // a sibling file, from foo.rs it is foo/x.rs.
        let base = join_rel(&module, m);
        push(format!("{base}.rs"));
        push(format!("{base}/mod.rs"));
        return candidates;
    }
    let segs: Vec<&str> = spec.split("::").filter(|s| !s.is_empty() && *s != "*").collect();
    let Some(base) = rust_path_base(&segs, &module) else { return candidates };
    let rest = &segs[segs.iter().take_while(|s| matches!(**s, "crate" | "self" | "super")).count()..];
    // Longest prefix first: `console::icon_ok` tries console/icon_ok before
    // console, so a real nested module always wins over a same-named item in
    // its parent. With nothing left (`use super::*`) the module itself is meant.
    for take in (0..=rest.len()).rev() {
        let full = join_rel(&base, &rest[..take].join("/"));
        if full.is_empty() {
            continue;
        }
        push(format!("{full}.rs"));
        push(format!("{full}/mod.rs"));
    }
    candidates
}

/// The directory that stands for a file's module. In Rust `self` is the FILE's
/// module, not its folder: `metrics/halstead.rs` is `metrics::halstead`, so its
/// `super` is `metrics`. Only `mod.rs`, `main.rs` and `lib.rs` are their folder.
fn rust_module_dir(from_rel: &str) -> String {
    let dir = parent_dir(from_rel);
    let dir = if dir == "." { String::new() } else { dir };
    let stem = Path::new(from_rel).file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if matches!(stem, "mod" | "main" | "lib") {
        dir
    } else {
        join_rel(&dir, stem)
    }
}

/// Where a `use` path starts: `crate` at the crate root (the scan root),
/// `self` at this module, each `super` one module up. A bare first segment
/// (`std`, `clap`) is an external crate and resolves to nothing by design.
fn rust_path_base(segs: &[&str], module: &str) -> Option<String> {
    match segs.first().copied()? {
        "crate" => Some(String::new()),
        "self" => Some(module.to_string()),
        "super" => {
            let mut climbed = module.to_string();
            for _ in segs.iter().take_while(|s| **s == "super") {
                climbed = parent_dir(&climbed);
                if climbed == "." {
                    climbed = String::new();
                }
            }
            Some(climbed)
        }
        _ => None,
    }
}

fn join_rel(base: &str, rest: &str) -> String {
    match (base.is_empty(), rest.is_empty()) {
        (true, _) => rest.to_string(),
        (false, true) => base.to_string(),
        (false, false) => format!("{base}/{rest}"),
    }
}

/// C / C++: a quoted include is searched the way a compiler searches it with no
/// build system to ask - the including file's own directory first, then the
/// include roots. Without a compile database the roots are the scan root and a
/// conventional `include/` under it (Firebird's `#include "firebird.h"` lives in
/// `src/include/`). Only files inside the scan count, as for every language: a
/// header outside it is not an internal edge.
pub(crate) fn c_resolve_candidates(spec: &str, dir: &str) -> Vec<String> {
    let mut candidates: Vec<String> = Vec::new();
    let mut push = |c: String| candidates.push(normalise_path(&c));
    if !dir.is_empty() {
        push(format!("{dir}/{spec}"));
    }
    push(spec.to_string());
    push(format!("include/{spec}"));
    candidates
}

/// PHP: a `use` path is a PSR-4 namespace mapped onto directories; also
/// handles require/include literals, possibly dir-relative.
pub(crate) fn php_resolve_candidates(spec: &str, dir: &str, root_pkg: Option<&str>) -> Vec<String> {
    let mut candidates: Vec<String> = Vec::new();
    let mut push = |c: String| candidates.push(normalise_path(&c));
    // A `use` path is a namespace; PSR-4 maps it onto directories.
    let as_path = spec.trim_start_matches('\\').replace('\\', "/");
    push(format!("{as_path}.php"));
    if let Some(pkg) = root_pkg {
        if let Some(rest) = as_path.strip_prefix(&format!("{pkg}/")) {
            push(format!("{rest}.php"));
        }
    }
    // Drop the vendor-style first segment (Tina4\Frond -> Frond.php).
    if let Some((_, rest)) = as_path.split_once('/') {
        push(format!("{rest}.php"));
    }
    // require/include of a literal path, possibly dir-relative.
    if !dir.is_empty() {
        push(format!("{dir}/{as_path}"));
    }
    push(as_path.clone());
    candidates
}
