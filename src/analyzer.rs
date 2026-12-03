//! Reference extraction, Levenshtein distance suggestion, and rule verification.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::indexer::{
    build_index, collect_files, discover_manifests, normalize_path, read_bounded_file,
};
use crate::model::{
    CheckConfig, CheckReport, DeclaredDeps, Error, Finding, Language, ReferenceStatus, RuleId,
    SymbolDef, SymbolIndex, Visibility,
};

/// Computes the Levenshtein edit distance between `left` and `right`.
#[must_use]
pub fn levenshtein(left: &str, right: &str) -> usize {
    let left_chars: Vec<char> = left.chars().collect();
    let right_chars: Vec<char> = right.chars().collect();
    let m = left_chars.len();
    let n = right_chars.len();
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0; n + 1];
    for (i, &lc) in left_chars.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &rc) in right_chars.iter().enumerate() {
            let cost = usize::from(lc != rc);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        prev.clone_from_slice(&curr);
    }
    prev[n]
}

/// Analyzes the configured project paths against local project and `--deps` sources.
///
/// # Errors
///
/// Returns [`Error`] if any path does not exist, exceeds size or depth limits, or fails I/O.
pub fn analyze_paths(config: &CheckConfig) -> Result<CheckReport, Error> {
    if config.paths.is_empty() {
        return Err(Error::usage("at least one target path is required"));
    }

    let mut index = SymbolIndex::default();
    for target in &config.paths {
        let proj_idx = build_index(target, config.lang, false)?;
        index.merge(proj_idx);
    }
    for dep_path in &config.deps {
        let dep_idx = build_index(dep_path, config.lang, true)?;
        index.merge(dep_idx);
    }
    index.has_deps_sources = !config.deps.is_empty();

    let manifests = discover_manifests(&config.paths)?;
    let mut all_files: Vec<PathBuf> = Vec::new();
    for target in &config.paths {
        let mut files = collect_files(target)?;
        all_files.append(&mut files);
    }
    all_files.sort();
    all_files.dedup();

    let mut findings = Vec::new();
    let mut ok_count = 0usize;

    for file in all_files {
        let Some(ext) = file.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let Some(file_lang) = Language::from_extension(ext) else {
            continue;
        };
        if config.lang != Language::Auto && config.lang != file_lang {
            continue;
        }
        let content = read_bounded_file(&file)?;
        let norm_file = normalize_path(&file);
        verify_file(
            &content,
            &norm_file,
            file_lang,
            &index,
            &manifests,
            &mut findings,
            &mut ok_count,
        );
    }

    findings.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.rule.cmp(&b.rule))
            .then_with(|| a.symbol.cmp(&b.symbol))
    });
    findings.dedup();

    Ok(CheckReport {
        findings,
        ok_count,
    })
}

#[derive(Debug, Clone)]
struct CallSite {
    line: usize,
    namespace: String,
    separator: &'static str,
    name: String,
    arity: usize,
}

fn verify_file(
    content: &str,
    file: &str,
    lang: Language,
    index: &SymbolIndex,
    manifests: &DeclaredDeps,
    findings: &mut Vec<Finding>,
    ok_count: &mut usize,
) {
    check_imports(content, file, lang, manifests, findings);
    let var_types = infer_variable_types(content, lang);
    let calls = extract_call_sites(content, lang, &var_types);
    for call in calls {
        verify_call_site(&call, file, lang, index, findings, ok_count);
    }
}

fn check_imports(
    content: &str,
    file: &str,
    lang: Language,
    manifests: &DeclaredDeps,
    findings: &mut Vec<Finding>,
) {
    for (idx, raw_line) in content.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        match lang {
            Language::Rust => {
                if let Some(rest) = trimmed.strip_prefix("use ") {
                    let path = rest.trim_end_matches(';').trim();
                    let root = path.split("::").next().unwrap_or("").trim();
                    if !root.is_empty()
                        && !matches!(root, "std" | "core" | "alloc" | "crate" | "self" | "super")
                        && manifests.has_cargo_toml
                        && !manifests.rust_crates.contains(root)
                    {
                        findings.push(Finding {
                            file: file.to_string(),
                            line: line_no,
                            rule: RuleId::R06UndeclaredDependency,
                            severity: RuleId::R06UndeclaredDependency.severity(),
                            status: ReferenceStatus::Error,
                            symbol: path.to_string(),
                            message: format!(
                                "crate `{root}` in `use {path}` is not declared in Cargo.toml"
                            ),
                            suggestion: Some(format!(
                                "add `{root}` under [dependencies] in Cargo.toml"
                            )),
                            distance: None,
                        });
                    }
                }
            }
            Language::Go => {
                if trimmed.starts_with("import ") || trimmed.starts_with('"') {
                    if let Some(pkg) = extract_quoted(trimmed) {
                        let is_external = pkg.contains('.');
                        if is_external
                            && manifests.has_go_mod
                            && !manifests.go_packages.iter().any(|m| pkg.starts_with(m))
                        {
                            findings.push(Finding {
                                file: file.to_string(),
                                line: line_no,
                                rule: RuleId::R06UndeclaredDependency,
                                severity: RuleId::R06UndeclaredDependency.severity(),
                                status: ReferenceStatus::Error,
                                symbol: pkg.to_string(),
                                message: format!(
                                    "import `{pkg}` is not declared in go.mod"
                                ),
                                suggestion: Some(format!(
                                    "add `require {pkg}` to go.mod"
                                )),
                                distance: None,
                            });
                        }
                    }
                }
            }
            Language::Java => {
                if let Some(rest) = trimmed.strip_prefix("import ") {
                    let pkg = rest.trim_end_matches(';').trim();
                    if !pkg.starts_with("java.")
                        && !pkg.starts_with("javax.")
                        && manifests.has_pom_xml
                        && !manifests
                            .java_packages
                            .iter()
                            .any(|dep| pkg.contains(dep.as_str()))
                    {
                        findings.push(Finding {
                            file: file.to_string(),
                            line: line_no,
                            rule: RuleId::R06UndeclaredDependency,
                            severity: RuleId::R06UndeclaredDependency.severity(),
                            status: ReferenceStatus::Error,
                            symbol: pkg.to_string(),
                            message: format!(
                                "import `{pkg}` is not declared in pom.xml"
                            ),
                            suggestion: Some(format!(
                                "declare the dependency providing `{pkg}` in pom.xml"
                            )),
                            distance: None,
                        });
                    }
                }
            }
            Language::Auto => {}
        }
    }
}

fn extract_quoted(line: &str) -> Option<&str> {
    let start = line.find('"')? + 1;
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn infer_variable_types(content: &str, lang: Language) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        match lang {
            Language::Java => {
                infer_java_vars(trimmed, &mut map);
            }
            Language::Rust => {
                infer_rust_vars(trimmed, &mut map);
            }
            Language::Go => {
                infer_go_vars(trimmed, &mut map);
            }
            Language::Auto => {}
        }
    }
    map
}

fn infer_java_vars(trimmed: &str, map: &mut BTreeMap<String, String>) {
    // Matches e.g. `List<String> list = ...` or `List list` in parameter lists
    for segment in trimmed.split([',', '(', ')', ';']) {
        let seg = segment.trim();
        let words: Vec<&str> = seg.split_whitespace().collect();
        if words.len() >= 2 {
            let raw_ty = words[0];
            let base_ty = raw_ty.split('<').next().unwrap_or(raw_ty).trim();
            let var_name = words[1].trim_end_matches('=').trim();
            if is_type_name(base_ty) && is_ident(var_name) {
                map.insert(var_name.to_string(), base_ty.to_string());
            }
        }
    }
}

fn infer_rust_vars(trimmed: &str, map: &mut BTreeMap<String, String>) {
    if let Some(rest) = trimmed.strip_prefix("let ") {
        let rest = rest.strip_prefix("mut ").unwrap_or(rest);
        if let Some((lhs, rhs)) = rest.split_once('=') {
            if let Some((var, ty)) = lhs.split_once(':') {
                let base_ty = ty
                    .trim()
                    .trim_start_matches('&')
                    .split('<')
                    .next()
                    .unwrap_or("")
                    .trim();
                if is_type_name(base_ty) && is_ident(var.trim()) {
                    map.insert(var.trim().to_string(), base_ty.to_string());
                }
            } else if let Some((ty, _)) = rhs.trim().split_once("::") {
                let clean_ty = ty.trim();
                if is_type_name(clean_ty) && is_ident(lhs.trim()) {
                    map.insert(lhs.trim().to_string(), clean_ty.to_string());
                }
            }
        }
    }
}

fn infer_go_vars(trimmed: &str, map: &mut BTreeMap<String, String>) {
    if let Some((lhs, rhs)) = trimmed.split_once(":=") {
        let var = lhs.trim();
        let rhs_clean = rhs.trim().trim_start_matches('&');
        let ty: String = rhs_clean
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if is_type_name(&ty) && is_ident(var) {
            map.insert(var.to_string(), ty);
        }
    }
}

fn is_type_name(s: &str) -> bool {
    let Some(first) = s.chars().next() else {
        return false;
    };
    first.is_ascii_uppercase() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_ident(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn extract_call_sites(
    content: &str,
    lang: Language,
    var_types: &BTreeMap<String, String>,
) -> Vec<CallSite> {
    let mut sites = Vec::new();
    for (idx, raw_line) in content.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("//")
            || trimmed.starts_with("/*")
            || trimmed.starts_with('*')
            || trimmed.starts_with("package ")
            || trimmed.starts_with("import ")
            || trimmed.starts_with("use ")
            || trimmed.starts_with("fn ")
            || trimmed.starts_with("pub fn ")
            || trimmed.starts_with("pub(crate) fn ")
            || trimmed.starts_with("func ")
        {
            continue;
        }
        extract_line_calls(trimmed, line_no, lang, var_types, &mut sites);
    }
    sites
}

fn extract_line_calls(
    line: &str,
    line_no: usize,
    lang: Language,
    var_types: &BTreeMap<String, String>,
    sites: &mut Vec<CallSite>,
) {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'(' && i > 0 {
            let before = &line[..i];
            if let Some((raw_ns, sep, name)) = parse_qualified_callee(before, lang) {
                if !is_keyword(&name) && !is_keyword(&raw_ns) {
                    if let Some((arity, next_pos)) = parse_call_args(&line[i + 1..]) {
                        let resolved_ns = var_types
                            .get(&raw_ns)
                            .cloned()
                            .unwrap_or(raw_ns);
                        sites.push(CallSite {
                            line: line_no,
                            namespace: resolved_ns,
                            separator: sep,
                            name,
                            arity,
                        });
                        i += 1 + next_pos;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
}

fn parse_qualified_callee(before: &str, lang: Language) -> Option<(String, &'static str, String)> {
    let trimmed = before.trim_end();
    let name_len = trimmed
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .count();
    if name_len == 0 {
        return None;
    }
    let split_name = trimmed.len() - name_len;
    let name = trimmed[split_name..].to_string();
    let prefix = &trimmed[..split_name];

    if lang == Language::Rust && let Some(before_colons) = prefix.strip_suffix("::") {
        let ns = extract_trailing_ident(before_colons)?;
        return Some((ns, "::", name));
    }
    if let Some(before_dot) = prefix.strip_suffix('.') {
        let ns = extract_trailing_ident(before_dot)?;
        return Some((ns, ".", name));
    }
    None
}

fn extract_trailing_ident(s: &str) -> Option<String> {
    let ident: String = s
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if ident.is_empty() { None } else { Some(ident) }
}

fn parse_call_args(after_open: &str) -> Option<(usize, usize)> {
    let mut depth = 1usize;
    let mut in_quotes = false;
    let mut commas = 0usize;
    let mut has_tokens = false;

    for (idx, ch) in after_open.char_indices() {
        if ch == '"' {
            in_quotes = !in_quotes;
            has_tokens = true;
            continue;
        }
        if in_quotes {
            continue;
        }
        match ch {
            '(' | '[' | '{' => {
                depth += 1;
                has_tokens = true;
            }
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    let arity = if has_tokens { commas + 1 } else { 0 };
                    return Some((arity, idx + 1));
                }
            }
            ',' if depth == 1 => {
                commas += 1;
            }
            c if !c.is_whitespace() => {
                has_tokens = true;
            }
            _ => {}
        }
    }
    None
}

fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "if" | "for" | "while" | "switch" | "match" | "return" | "func" | "fn" | "new" | "System"
    )
}

fn verify_call_site(
    call: &CallSite,
    file: &str,
    _lang: Language,
    index: &SymbolIndex,
    findings: &mut Vec<Finding>,
    ok_count: &mut usize,
) {
    let full_symbol = format!("{}{}{}", call.namespace, call.separator, call.name);
    let key = (call.namespace.clone(), call.name.clone());

    if let Some(defs) = index.symbols.get(&key) {
        let chosen = &defs[0];

        // Rule R04: private or crate-scoped symbol accessed from outside its defining file/crate
        if (chosen.visibility == Visibility::Private
            || (chosen.visibility == Visibility::CrateOrPackage && chosen.from_deps))
            && chosen.file != file
        {
            findings.push(Finding {
                file: file.to_string(),
                line: call.line,
                rule: RuleId::R04PrivateSymbol,
                severity: RuleId::R04PrivateSymbol.severity(),
                status: ReferenceStatus::Error,
                symbol: full_symbol,
                message: format!(
                    "symbol `{}` has {} visibility in `{}` and cannot be called from outside",
                    call.name,
                    chosen.visibility.as_str(),
                    chosen.file
                ),
                suggestion: Some(format!(
                    "use a public API of `{}` or export `{}`",
                    call.namespace, call.name
                )),
                distance: None,
            });
            return;
        }

        // Rule R02: argument count mismatch
        if !defs.iter().any(|d| d.arity == call.arity) {
            findings.push(Finding {
                file: file.to_string(),
                line: call.line,
                rule: RuleId::R02ArgCountMismatch,
                severity: RuleId::R02ArgCountMismatch.severity(),
                status: ReferenceStatus::Error,
                symbol: full_symbol.clone(),
                message: format!(
                    "call to `{full_symbol}` passes {} argument(s), but signature expects {}",
                    call.arity, chosen.arity
                ),
                suggestion: Some(format!(
                    "pass {} argument(s) to `{full_symbol}`",
                    chosen.arity
                )),
                distance: None,
            });
            return;
        }

        // Rule R05: deprecated symbol
        if defs.iter().any(|d| d.deprecated) {
            findings.push(Finding {
                file: file.to_string(),
                line: call.line,
                rule: RuleId::R05DeprecatedSymbol,
                severity: RuleId::R05DeprecatedSymbol.severity(),
                status: ReferenceStatus::Ok,
                symbol: full_symbol.clone(),
                message: format!("symbol `{full_symbol}` is marked deprecated"),
                suggestion: Some(format!(
                    "replace `{full_symbol}` with its non-deprecated alternative"
                )),
                distance: None,
            });
            return;
        }

        *ok_count += 1;
        return;
    }

    // Symbol not found directly on `call.namespace`.
    let ns_known = index.known_namespaces.contains(&call.namespace);
    if !ns_known {
        // R07: Namespace sources are unavailable — never claim the API is hallucinated.
        findings.push(Finding {
            file: file.to_string(),
            line: call.line,
            rule: RuleId::R07UnresolvedMissingSources,
            severity: RuleId::R07UnresolvedMissingSources.severity(),
            status: ReferenceStatus::Unresolved,
            symbol: full_symbol,
            message: format!(
                "cannot verify `{}` because sources for `{}` were not provided via --deps",
                call.name, call.namespace
            ),
            suggestion: Some(format!(
                "pass the local dependency source directory for `{}` with --deps",
                call.namespace
            )),
            distance: None,
        });
        return;
    }

    // Check if the exact method name exists on another indexed type (R03).
    if let Some((other_type, alt_on_self)) = find_method_on_other_type(call, index) {
        let (suggestion, distance) = if let Some((best_self, dist)) = alt_on_self {
            (
                format!(
                    "method `{}` belongs to `{other_type}`; on `{}` use `{}{sep}{best_self}`",
                    call.name,
                    call.namespace,
                    call.namespace,
                    sep = call.separator
                ),
                Some(dist),
            )
        } else {
            (
                format!(
                    "method `{}` is defined on `{other_type}`, not `{}`",
                    call.name, call.namespace
                ),
                Some(levenshtein(&call.namespace, &other_type)),
            )
        };
        findings.push(Finding {
            file: file.to_string(),
            line: call.line,
            rule: RuleId::R03MethodOnOtherType,
            severity: RuleId::R03MethodOnOtherType.severity(),
            status: ReferenceStatus::Error,
            symbol: full_symbol,
            message: format!(
                "method `{}` does not exist on `{}` (found on `{other_type}`)",
                call.name, call.namespace
            ),
            suggestion: Some(suggestion),
            distance,
        });
        return;
    }

    // Otherwise emit R01 (non-existent symbol in a known namespace) with Levenshtein suggestion.
    let closest = find_closest_in_namespace(&call.namespace, &call.name, index);
    let (suggestion, distance) = match closest {
        Some((cand, dist)) => (
            Some(format!("did you mean `{}{}{cand}`?", call.namespace, call.separator)),
            Some(dist),
        ),
        None => (
            Some(format!(
                "check available symbols in `{}`",
                call.namespace
            )),
            None,
        ),
    };
    findings.push(Finding {
        file: file.to_string(),
        line: call.line,
        rule: RuleId::R01NonExistentSymbol,
        severity: RuleId::R01NonExistentSymbol.severity(),
        status: ReferenceStatus::Error,
        symbol: full_symbol,
        message: format!(
            "symbol `{}` does not exist in `{}`",
            call.name, call.namespace
        ),
        suggestion,
        distance,
    });
}

fn find_method_on_other_type(
    call: &CallSite,
    index: &SymbolIndex,
) -> Option<(String, Option<(String, usize)>)> {
    let mut other_ns: Option<String> = None;
    for ((ns, name), _defs) in &index.symbols {
        if name == &call.name && ns != &call.namespace {
            other_ns = Some(ns.clone());
            break;
        }
    }
    let other = other_ns?;
    let alt_on_self = find_closest_in_namespace(&call.namespace, &call.name, index);
    Some((other, alt_on_self))
}

fn find_closest_in_namespace(
    namespace: &str,
    target_name: &str,
    index: &SymbolIndex,
) -> Option<(String, usize)> {
    let mut best: Option<(String, usize)> = None;
    for ((ns, name), defs) in &index.symbols {
        if ns != namespace {
            continue;
        }
        if defs.iter().all(|d: &SymbolDef| d.visibility == Visibility::Private) {
            continue;
        }
        let dist = levenshtein(target_name, name);
        match &best {
            Some((best_name, best_dist)) => {
                if dist < *best_dist || (dist == *best_dist && name < best_name) {
                    best = Some((name.clone(), dist));
                }
            }
            None => {
                best = Some((name.clone(), dist));
            }
        }
    }
    best
}
