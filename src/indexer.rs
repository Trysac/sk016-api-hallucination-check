//! Source code and manifest indexer for Go, Rust, and Java.

use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{
    DeclaredDeps, Error, Language, MAX_DIR_DEPTH, MAX_FILE_BYTES, SymbolDef, SymbolIndex,
    Visibility,
};

/// Normalizes a path for deterministic cross-platform reporting.
#[must_use]
pub fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Collects all files under `root` in deterministic lexicographical order.
///
/// # Errors
///
/// Returns [`Error::Io`] if `root` does not exist or cannot be read, or
/// [`Error::DepthLimitExceeded`] when recursion exceeds [`MAX_DIR_DEPTH`].
pub fn collect_files(root: &Path) -> Result<Vec<PathBuf>, Error> {
    if !root.exists() {
        return Err(Error::io(&format!(
            "path does not exist: {}",
            normalize_path(root)
        )));
    }
    let mut out = Vec::new();
    collect_files_inner(root, 0, &mut out)?;
    out.sort();
    Ok(out)
}

fn collect_files_inner(path: &Path, depth: usize, out: &mut Vec<PathBuf>) -> Result<(), Error> {
    if depth > MAX_DIR_DEPTH {
        return Err(Error::DepthLimitExceeded {
            path: normalize_path(path),
            limit: MAX_DIR_DEPTH,
        });
    }
    let meta = fs::metadata(path).map_err(|e| Error::io(&e.to_string()))?;
    if meta.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    if meta.is_dir() {
        let mut entries = Vec::new();
        for entry in fs::read_dir(path).map_err(|e| Error::io(&e.to_string()))? {
            let entry = entry.map_err(|e| Error::io(&e.to_string()))?;
            entries.push(entry.path());
        }
        entries.sort();
        for child in entries {
            collect_files_inner(&child, depth + 1, out)?;
        }
    }
    Ok(())
}

/// Reads a text file after enforcing [`MAX_FILE_BYTES`].
///
/// # Errors
///
/// Returns [`Error::InputTooLarge`] if the file is larger than [`MAX_FILE_BYTES`],
/// or [`Error::Io`] if reading fails.
pub fn read_bounded_file(path: &Path) -> Result<String, Error> {
    let meta = fs::metadata(path).map_err(|e| Error::io(&e.to_string()))?;
    let len = usize::try_from(meta.len()).unwrap_or(usize::MAX);
    if len > MAX_FILE_BYTES {
        return Err(Error::InputTooLarge {
            path: normalize_path(path),
            limit: MAX_FILE_BYTES,
        });
    }
    fs::read_to_string(path).map_err(|e| Error::io(&e.to_string()))
}

/// Builds a [`SymbolIndex`] from the given directory or file path.
///
/// # Errors
///
/// Propagates file I/O, size limit, or depth limit errors.
pub fn build_index(root: &Path, lang: Language, from_deps: bool) -> Result<SymbolIndex, Error> {
    if root.is_file() && root.extension().and_then(|e| e.to_str()) == Some("json") {
        return load_index(root);
    }
    let files = collect_files(root)?;
    let mut index = SymbolIndex {
        has_deps_sources: from_deps,
        ..SymbolIndex::default()
    };
    for file in files {
        let Some(ext) = file.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let Some(file_lang) = Language::from_extension(ext) else {
            continue;
        };
        if lang != Language::Auto && lang != file_lang {
            continue;
        }
        let content = read_bounded_file(&file)?;
        let norm_file = normalize_path(&file);
        match file_lang {
            Language::Go => index_go_source(&content, &norm_file, from_deps, &mut index),
            Language::Rust => {
                index_rust_source(&content, &file, &norm_file, from_deps, &mut index);
            }
            Language::Java => index_java_source(&content, &norm_file, from_deps, &mut index),
            Language::Auto => {}
        }
    }
    Ok(index)
}

/// Saves a [`SymbolIndex`] to a deterministic JSON file.
///
/// # Errors
///
/// Returns [`Error::Io`] if the file cannot be written.
pub fn save_index(index: &SymbolIndex, out_path: &Path) -> Result<(), Error> {
    let mut lines = Vec::new();
    lines.push("{".to_string());
    lines.push(format!(
        "  \"has_deps_sources\": {},",
        index.has_deps_sources
    ));
    let ns_list: Vec<String> = index
        .known_namespaces
        .iter()
        .map(|s| format!("\"{}\"", escape_json(s)))
        .collect();
    lines.push(format!("  \"known_namespaces\": [{}],", ns_list.join(", ")));
    lines.push("  \"symbols\": [".to_string());
    let mut all_defs: Vec<&SymbolDef> = index.symbols.values().flatten().collect();
    all_defs.sort();
    for (idx, def) in all_defs.iter().enumerate() {
        let comma = if idx + 1 == all_defs.len() { "" } else { "," };
        lines.push(format!(
            "    {{\"language\":\"{}\",\"namespace\":\"{}\",\"name\":\"{}\",\"arity\":{},\"visibility\":\"{}\",\"deprecated\":{},\"from_deps\":{},\"file\":\"{}\",\"line\":{}}}{comma}",
            def.language.as_str(),
            escape_json(&def.namespace),
            escape_json(&def.name),
            def.arity,
            def.visibility.as_str(),
            def.deprecated,
            def.from_deps,
            escape_json(&def.file),
            def.line
        ));
    }
    lines.push("  ]".to_string());
    lines.push("}\n".to_string());
    fs::write(out_path, lines.join("\n")).map_err(|e| Error::io(&e.to_string()))
}

/// Loads a [`SymbolIndex`] previously written by [`save_index`].
///
/// # Errors
///
/// Returns [`Error::Io`] or [`Error::Usage`] if the file cannot be read or parsed.
pub fn load_index(path: &Path) -> Result<SymbolIndex, Error> {
    let content = read_bounded_file(path)?;
    let mut index = SymbolIndex {
        has_deps_sources: content.contains("\"has_deps_sources\": true"),
        ..SymbolIndex::default()
    };
    for line in content.lines() {
        let trimmed = line.trim().trim_end_matches(',');
        if trimmed.starts_with("{\"language\":") {
            let lang_str = extract_json_str(trimmed, "language").unwrap_or("auto");
            let language = Language::parse(lang_str).unwrap_or(Language::Go);
            let namespace = extract_json_str(trimmed, "namespace")
                .unwrap_or("")
                .to_string();
            let name = extract_json_str(trimmed, "name").unwrap_or("").to_string();
            let arity = extract_json_num(trimmed, "arity").unwrap_or(0);
            let vis_str = extract_json_str(trimmed, "visibility").unwrap_or("public");
            let visibility = Visibility::from_tag(vis_str);
            let deprecated = extract_json_bool(trimmed, "deprecated");
            let from_deps = extract_json_bool(trimmed, "from_deps");
            let file = extract_json_str(trimmed, "file").unwrap_or("").to_string();
            let line_no = extract_json_num(trimmed, "line").unwrap_or(1);
            if !namespace.is_empty() && !name.is_empty() {
                index.insert(SymbolDef {
                    language,
                    namespace,
                    name,
                    arity,
                    visibility,
                    deprecated,
                    from_deps,
                    file,
                    line: line_no,
                });
            }
        }
    }
    Ok(index)
}

fn extract_json_str<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\":\"");
    let start = line.find(&pat)? + pat.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn extract_json_num(line: &str, key: &str) -> Option<usize> {
    let pat = format!("\"{key}\":");
    let start = line.find(&pat)? + pat.len();
    let rest = &line[start..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn extract_json_bool(line: &str, key: &str) -> bool {
    let pat = format!("\"{key}\":true");
    line.contains(&pat)
}

/// Escapes special characters for JSON string literals.
#[must_use]
pub fn escape_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// Scans manifests (`go.mod`, `Cargo.toml`, `pom.xml`) in the target paths or their parent folders.
///
/// # Errors
///
/// Propagates file size or I/O errors.
pub fn discover_manifests(paths: &[PathBuf]) -> Result<DeclaredDeps, Error> {
    let mut deps = DeclaredDeps::default();
    let mut candidate_dirs = Vec::new();
    for p in paths {
        if p.is_dir() {
            candidate_dirs.push(p.clone());
        } else if let Some(parent) = p.parent() {
            candidate_dirs.push(parent.to_path_buf());
            if let Some(gp) = parent.parent() {
                candidate_dirs.push(gp.to_path_buf());
            }
        }
    }
    candidate_dirs.sort();
    candidate_dirs.dedup();

    for dir in candidate_dirs {
        let go_mod = dir.join("go.mod");
        if go_mod.is_file() {
            let text = read_bounded_file(&go_mod)?;
            parse_go_mod(&text, &mut deps);
        }
        let cargo_toml = dir.join("Cargo.toml");
        if cargo_toml.is_file() {
            let text = read_bounded_file(&cargo_toml)?;
            parse_cargo_toml(&text, &mut deps);
        }
        let pom_xml = dir.join("pom.xml");
        if pom_xml.is_file() {
            let text = read_bounded_file(&pom_xml)?;
            parse_pom_xml(&text, &mut deps);
        }
    }
    Ok(deps)
}

fn parse_go_mod(text: &str, deps: &mut DeclaredDeps) {
    deps.has_go_mod = true;
    for raw_line in text.lines() {
        let line = raw_line.split("//").next().unwrap_or("").trim();
        if line.is_empty()
            || line.starts_with("module ")
            || line.starts_with("go ")
            || line == "require ("
            || line == ")"
        {
            continue;
        }
        let cleaned = line.strip_prefix("require ").unwrap_or(line).trim();
        if let Some(module_path) = cleaned.split_whitespace().next() {
            let m = module_path.trim_matches('"');
            if !m.is_empty() {
                deps.go_packages.insert(m.to_string());
                if let Some(last) = m.rsplit('/').next() {
                    deps.go_packages.insert(last.to_string());
                }
            }
        }
    }
}

fn parse_cargo_toml(text: &str, deps: &mut DeclaredDeps) {
    deps.has_cargo_toml = true;
    let mut in_deps = false;
    for raw_line in text.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = &line[1..line.len() - 1].trim();
            in_deps = section.ends_with("dependencies");
            continue;
        }
        if in_deps && let Some((name, _rest)) = line.split_once('=') {
            let crate_name = name.trim().trim_matches('"').replace('-', "_");
            if !crate_name.is_empty() {
                deps.rust_crates.insert(crate_name);
            }
        }
    }
}

fn parse_pom_xml(text: &str, deps: &mut DeclaredDeps) {
    deps.has_pom_xml = true;
    for tag in ["groupId", "artifactId"] {
        let open = format!("<{tag}>");
        let close = format!("</{tag}>");
        let mut rest = text;
        while let Some(start) = rest.find(&open) {
            let after = &rest[start + open.len()..];
            if let Some(end) = after.find(&close) {
                let val = after[..end].trim();
                if !val.is_empty() {
                    deps.java_packages.insert(val.to_string());
                    for part in val.split(['.', '-']) {
                        if !part.is_empty() {
                            deps.java_packages.insert(part.to_string());
                        }
                    }
                }
                rest = &after[end + close.len()..];
            } else {
                break;
            }
        }
    }
}

fn index_go_source(content: &str, file: &str, from_deps: bool, index: &mut SymbolIndex) {
    let mut pkg_name = String::from("main");
    let mut pending_deprecated = false;
    for (idx, raw_line) in content.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.starts_with("//") {
            if trimmed.contains("Deprecated:") || trimmed.contains("@Deprecated") {
                pending_deprecated = true;
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("package ") {
            if let Some(name) = rest.split_whitespace().next() {
                pkg_name = name.to_string();
                index.known_namespaces.insert(pkg_name.clone());
            }
            pending_deprecated = false;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("func ") {
            parse_go_func(
                rest,
                &pkg_name,
                file,
                line_no,
                pending_deprecated,
                from_deps,
                index,
            );
            pending_deprecated = false;
        } else if !trimmed.is_empty() {
            pending_deprecated = false;
        }
    }
}

fn parse_go_func(
    rest: &str,
    pkg_name: &str,
    file: &str,
    line_no: usize,
    deprecated: bool,
    from_deps: bool,
    index: &mut SymbolIndex,
) {
    let rest = rest.trim();
    let (namespace, after_recv) = if let Some(after_paren) = rest.strip_prefix('(') {
        if let Some(close_idx) = after_paren.find(')') {
            let recv_inside = after_paren[..close_idx].trim();
            let recv_type = recv_inside
                .split_whitespace()
                .last()
                .unwrap_or("")
                .trim_start_matches('*');
            let ns = if recv_type.is_empty() {
                pkg_name.to_string()
            } else {
                recv_type.to_string()
            };
            (ns, after_paren[close_idx + 1..].trim())
        } else {
            return;
        }
    } else {
        (pkg_name.to_string(), rest)
    };

    let Some(open_paren) = after_recv.find('(') else {
        return;
    };
    let name = after_recv[..open_paren].trim();
    if name.is_empty() {
        return;
    }
    let after_open = &after_recv[open_paren + 1..];
    let Some(close_paren) = after_open.find(')') else {
        return;
    };
    let params_str = after_open[..close_paren].trim();
    let arity = count_go_params(params_str);
    let first_ch = name.chars().next().unwrap_or('a');
    let visibility = if first_ch.is_ascii_uppercase() {
        Visibility::Public
    } else {
        Visibility::Private
    };
    index.insert(SymbolDef {
        language: Language::Go,
        namespace,
        name: name.to_string(),
        arity,
        visibility,
        deprecated,
        from_deps,
        file: file.to_string(),
        line: line_no,
    });
}

fn count_go_params(params: &str) -> usize {
    if params.trim().is_empty() {
        return 0;
    }
    params.split(',').filter(|s| !s.trim().is_empty()).count()
}

fn index_rust_source(
    content: &str,
    path: &Path,
    file: &str,
    from_deps: bool,
    index: &mut SymbolIndex,
) {
    let default_ns = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("crate")
        .to_string();
    let mut current_ns = default_ns.clone();
    let mut pending_deprecated = false;

    for (idx, raw_line) in content.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.starts_with("//") {
            if trimmed.contains("Deprecated:") {
                pending_deprecated = true;
            }
            continue;
        }
        if trimmed.starts_with("#[deprecated") {
            pending_deprecated = true;
            continue;
        }
        if let Some(ns) = parse_rust_namespace_header(trimmed) {
            current_ns = ns;
            index.known_namespaces.insert(current_ns.clone());
        }
        if let Some((vis, fn_after)) = extract_rust_fn(trimmed) {
            parse_rust_fn_sig(
                fn_after,
                vis,
                &current_ns,
                file,
                line_no,
                pending_deprecated,
                from_deps,
                index,
            );
            pending_deprecated = false;
        } else if !trimmed.starts_with("#[") && !trimmed.is_empty() {
            pending_deprecated = false;
        }
    }
}

fn parse_rust_namespace_header(trimmed: &str) -> Option<String> {
    if let Some(rest) = trimmed
        .strip_prefix("pub mod ")
        .or_else(|| trimmed.strip_prefix("mod "))
    {
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() {
            return Some(name);
        }
    }
    if let Some(rest) = trimmed.strip_prefix("impl") {
        let after_generics = if let Some(gt) = rest.find('>') {
            &rest[gt + 1..]
        } else {
            rest
        };
        let target = if let Some((_trait_part, for_part)) = after_generics.split_once(" for ") {
            for_part
        } else {
            after_generics
        };
        let ty: String = target
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !ty.is_empty() {
            return Some(ty);
        }
    }
    None
}

fn extract_rust_fn(trimmed: &str) -> Option<(Visibility, &str)> {
    if let Some(rest) = trimmed.strip_prefix("pub(crate) fn ") {
        return Some((Visibility::CrateOrPackage, rest));
    }
    if let Some(rest) = trimmed.strip_prefix("pub(super) fn ") {
        return Some((Visibility::CrateOrPackage, rest));
    }
    if let Some(rest) = trimmed.strip_prefix("pub fn ") {
        return Some((Visibility::Public, rest));
    }
    if let Some(rest) = trimmed.strip_prefix("fn ") {
        return Some((Visibility::Private, rest));
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn parse_rust_fn_sig(
    fn_after: &str,
    visibility: Visibility,
    namespace: &str,
    file: &str,
    line_no: usize,
    deprecated: bool,
    from_deps: bool,
    index: &mut SymbolIndex,
) {
    let name: String = fn_after
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() {
        return;
    }
    let Some(open_paren) = fn_after.find('(') else {
        return;
    };
    let after_open = &fn_after[open_paren + 1..];
    let Some(close_paren) = after_open.find(')') else {
        return;
    };
    let params_str = after_open[..close_paren].trim();
    let arity = count_rust_params(params_str);
    index.insert(SymbolDef {
        language: Language::Rust,
        namespace: namespace.to_string(),
        name,
        arity,
        visibility,
        deprecated,
        from_deps,
        file: file.to_string(),
        line: line_no,
    });
}

fn count_rust_params(params: &str) -> usize {
    if params.is_empty() {
        return 0;
    }
    params
        .split(',')
        .map(str::trim)
        .filter(|p| {
            !p.is_empty()
                && *p != "self"
                && *p != "&self"
                && *p != "&mut self"
                && !p.starts_with("mut self")
        })
        .count()
}

fn index_java_source(content: &str, file: &str, from_deps: bool, index: &mut SymbolIndex) {
    let mut current_class = String::from("Object");
    let mut pending_deprecated = false;

    for (idx, raw_line) in content.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.starts_with("//") || trimmed.starts_with('*') || trimmed.starts_with("/*") {
            if trimmed.contains("@Deprecated") || trimmed.contains("Deprecated:") {
                pending_deprecated = true;
            }
            continue;
        }
        if trimmed.starts_with("@Deprecated") {
            pending_deprecated = true;
            continue;
        }
        if let Some(cls) = parse_java_type_decl(trimmed) {
            current_class = cls;
            index.known_namespaces.insert(current_class.clone());
            pending_deprecated = false;
            continue;
        }
        if let Some((vis, name, arity)) = parse_java_method_decl(trimmed, &current_class) {
            index.insert(SymbolDef {
                language: Language::Java,
                namespace: current_class.clone(),
                name,
                arity,
                visibility: vis,
                deprecated: pending_deprecated,
                from_deps,
                file: file.to_string(),
                line: line_no,
            });
            pending_deprecated = false;
        } else if !trimmed.starts_with('@') && !trimmed.is_empty() {
            pending_deprecated = false;
        }
    }
}

fn parse_java_type_decl(trimmed: &str) -> Option<String> {
    for kw in ["class ", "interface ", "enum "] {
        if let Some(pos) = trimmed.find(kw) {
            let after = &trimmed[pos + kw.len()..];
            let name: String = after
                .trim()
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                return Some(name);
            }
        }
    }
    None
}

fn parse_java_method_decl(
    trimmed: &str,
    current_class: &str,
) -> Option<(Visibility, String, usize)> {
    if trimmed.starts_with("if ")
        || trimmed.starts_with("for ")
        || trimmed.starts_with("while ")
        || trimmed.starts_with("switch ")
        || trimmed.starts_with("return ")
        || trimmed.contains('=')
    {
        return None;
    }
    let open_paren = trimmed.find('(')?;
    let close_paren = trimmed[open_paren + 1..].find(')')? + open_paren + 1;
    let before_paren = trimmed[..open_paren].trim();
    let tokens: Vec<&str> = before_paren.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    let name = (*tokens.last()?).to_string();
    if name == current_class || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let visibility = if tokens.contains(&"public") {
        Visibility::Public
    } else if tokens.contains(&"private") {
        Visibility::Private
    } else {
        Visibility::CrateOrPackage
    };
    let params_str = trimmed[open_paren + 1..close_paren].trim();
    let arity = if params_str.is_empty() {
        0
    } else {
        params_str
            .split(',')
            .filter(|p| !p.trim().is_empty())
            .count()
    };
    Some((visibility, name, arity))
}
