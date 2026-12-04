//! Integration, fixture, and property tests for `api-hallucination-check`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use proptest::prelude::*;

use api_hallucination_check::{
    CheckConfig, Error, Language, OutputFormat, ReferenceStatus, RuleId, Severity, analyze_paths,
    build_index, levenshtein, load_index, run_cli, save_index,
};

static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

struct TempWorkspace {
    root: PathBuf,
}

impl TempWorkspace {
    fn new(label: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let mut root = std::env::temp_dir();
        root.push(format!(
            "sk016_test_{}_{}_{}",
            std::process::id(),
            id,
            label
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create temp workspace");
        Self { root }
    }

    fn copy_fixture(&self, fixture_rel: &str) -> PathBuf {
        let src = Path::new("tests/fixtures").join(fixture_rel);
        let dst = self.root.join(fixture_rel);
        copy_and_restore(&src, &dst);
        dst
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn copy_and_restore(src: &Path, dst: &Path) {
    if src.is_dir() {
        fs::create_dir_all(dst).expect("create dst dir");
        for entry in fs::read_dir(src).expect("read fixture dir") {
            let entry = entry.expect("dir entry");
            let file_name = entry.file_name().to_string_lossy().to_string();
            let restored_name = if let Some(stripped) = file_name.strip_suffix(".dir") {
                stripped.to_string()
            } else if is_manifest_txt(&file_name) {
                file_name.trim_end_matches(".txt").to_string()
            } else {
                file_name
            };
            copy_and_restore(&entry.path(), &dst.join(restored_name));
        }
    } else {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::copy(src, dst).expect("copy fixture file");
    }
}

fn is_manifest_txt(name: &str) -> bool {
    matches!(
        name,
        "Cargo.toml.txt"
            | "go.mod.txt"
            | "go.sum.txt"
            | "pom.xml.txt"
            | "package.json.txt"
            | "pyproject.toml.txt"
            | "build.gradle.txt"
            | "settings.gradle.kts.txt"
            | "tsconfig.json.txt"
            | "Gemfile.txt"
            | "composer.json.txt"
            | "setup.py.txt"
            | "CMakeLists.txt.txt"
            | "mix.exs.txt"
            | "pubspec.yaml.txt"
            | "build.sbt.txt"
            | "Directory.Build.props.txt"
            | ".gitignore.txt"
    )
}

#[test]
fn r01_go_strings_reversee_and_negative_case() {
    let ws = TempWorkspace::new("r01_go");
    let deps = ws.copy_fixture("deps/go_stdlib");
    let pos = ws.copy_fixture("r01_positive_go");
    let neg = ws.copy_fixture("r01_negative_go");

    let report = analyze_paths(&CheckConfig {
        paths: vec![pos],
        deps: vec![deps.clone()],
        lang: Language::Go,
        format: OutputFormat::Json,
    })
    .expect("r01 go positive");

    assert_eq!(report.exit_code(), 1);
    assert_eq!(report.findings.len(), 1);
    let f = &report.findings[0];
    assert_eq!(f.rule, RuleId::R01NonExistentSymbol);
    assert_eq!(f.symbol, "strings.Reversee");
    assert!(
        f.suggestion
            .as_deref()
            .unwrap_or("")
            .contains("strings.Reverse")
    );
    assert_eq!(f.distance, Some(1));

    let clean = analyze_paths(&CheckConfig {
        paths: vec![neg],
        deps: vec![deps],
        lang: Language::Go,
        format: OutputFormat::Json,
    })
    .expect("r01 go negative");
    assert_eq!(clean.findings.len(), 0);
    assert_eq!(clean.exit_code(), 0);
}

#[test]
fn r01_rust_vec_push_all_and_stdlib_zero_false_positives() {
    let ws = TempWorkspace::new("r01_rust");
    let deps = ws.copy_fixture("deps/rust_stdlib");
    let pos = ws.copy_fixture("r01_positive_rust");
    let stdlib_ok = ws.copy_fixture("stdlib_clean");

    let report = analyze_paths(&CheckConfig {
        paths: vec![pos],
        deps: vec![deps.clone()],
        lang: Language::Rust,
        format: OutputFormat::Markdown,
    })
    .expect("r01 rust positive");
    assert_eq!(report.exit_code(), 1);
    assert!(
        report
            .findings
            .iter()
            .any(|f| { f.rule == RuleId::R01NonExistentSymbol && f.symbol == "Vec::push_all" })
    );

    let clean = analyze_paths(&CheckConfig {
        paths: vec![stdlib_ok],
        deps: vec![deps],
        lang: Language::Auto,
        format: OutputFormat::Json,
    })
    .expect("stdlib clean");
    assert!(clean.findings.is_empty(), "findings: {:?}", clean.findings);
    assert_eq!(clean.exit_code(), 0);
}

#[test]
fn r02_arg_count_mismatch_positive_and_negative() {
    let ws = TempWorkspace::new("r02");
    let deps = ws.copy_fixture("deps/go_stdlib");
    let pos = ws.copy_fixture("r02_positive");
    let neg = ws.copy_fixture("r02_negative");

    let report = analyze_paths(&CheckConfig {
        paths: vec![pos],
        deps: vec![deps.clone()],
        lang: Language::Go,
        format: OutputFormat::Json,
    })
    .expect("r02 positive");
    assert_eq!(report.exit_code(), 1);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule, RuleId::R02ArgCountMismatch);

    let clean = analyze_paths(&CheckConfig {
        paths: vec![neg],
        deps: vec![deps],
        lang: Language::Go,
        format: OutputFormat::Json,
    })
    .expect("r02 negative");
    assert_eq!(clean.findings.len(), 0);
}

#[test]
fn r03_java_list_length_positive_and_negative() {
    let ws = TempWorkspace::new("r03");
    let deps = ws.copy_fixture("deps/java_stdlib");
    let pos = ws.copy_fixture("r03_positive_java");
    let neg = ws.copy_fixture("r03_negative_java");

    let report = analyze_paths(&CheckConfig {
        paths: vec![pos],
        deps: vec![deps.clone()],
        lang: Language::Java,
        format: OutputFormat::Json,
    })
    .expect("r03 positive");
    assert_eq!(report.exit_code(), 1);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule, RuleId::R03MethodOnOtherType);
    assert_eq!(report.findings[0].symbol, "List.length");

    let clean = analyze_paths(&CheckConfig {
        paths: vec![neg],
        deps: vec![deps],
        lang: Language::Java,
        format: OutputFormat::Json,
    })
    .expect("r03 negative");
    assert_eq!(clean.findings.len(), 0);
}

#[test]
fn r04_pub_crate_used_from_outside_positive_and_negative() {
    let ws = TempWorkspace::new("r04");
    let deps = ws.copy_fixture("deps/rust_stdlib");
    let pos = ws.copy_fixture("r04_positive_rust");
    let neg = ws.copy_fixture("r04_negative_rust");

    let report = analyze_paths(&CheckConfig {
        paths: vec![pos],
        deps: vec![deps.clone()],
        lang: Language::Rust,
        format: OutputFormat::Json,
    })
    .expect("r04 positive");
    assert_eq!(report.exit_code(), 1);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule, RuleId::R04PrivateSymbol);

    let clean = analyze_paths(&CheckConfig {
        paths: vec![neg],
        deps: vec![deps],
        lang: Language::Rust,
        format: OutputFormat::Json,
    })
    .expect("r04 negative");
    assert_eq!(clean.findings.len(), 0);
}

#[test]
fn r05_deprecated_symbol_positive_and_negative() {
    let ws = TempWorkspace::new("r05");
    let deps = ws.copy_fixture("deps/rust_stdlib");
    let pos = ws.copy_fixture("r05_positive_rust");
    let neg = ws.copy_fixture("r05_negative_rust");

    let report = analyze_paths(&CheckConfig {
        paths: vec![pos],
        deps: vec![deps.clone()],
        lang: Language::Rust,
        format: OutputFormat::Json,
    })
    .expect("r05 positive");
    assert_eq!(report.exit_code(), 0);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule, RuleId::R05DeprecatedSymbol);
    assert_eq!(report.findings[0].severity, Severity::Warning);

    let clean = analyze_paths(&CheckConfig {
        paths: vec![neg],
        deps: vec![deps],
        lang: Language::Rust,
        format: OutputFormat::Json,
    })
    .expect("r05 negative");
    assert_eq!(clean.findings.len(), 0);
}

#[test]
fn r06_undeclared_dependency_positive_and_negative() {
    let ws = TempWorkspace::new("r06");
    let deps = ws.copy_fixture("deps/rust_stdlib");
    let pos = ws.copy_fixture("r06_positive_rust");
    let neg = ws.copy_fixture("r06_negative_rust");

    let report = analyze_paths(&CheckConfig {
        paths: vec![pos],
        deps: vec![deps.clone()],
        lang: Language::Rust,
        format: OutputFormat::Json,
    })
    .expect("r06 positive");
    assert_eq!(report.exit_code(), 1);
    assert!(
        report
            .findings
            .iter()
            .any(|f| { f.rule == RuleId::R06UndeclaredDependency && f.symbol == "serde_yaml::X" })
    );

    let clean = analyze_paths(&CheckConfig {
        paths: vec![neg],
        deps: vec![deps],
        lang: Language::Rust,
        format: OutputFormat::Json,
    })
    .expect("r06 negative");
    assert!(
        !clean
            .findings
            .iter()
            .any(|f| f.rule == RuleId::R06UndeclaredDependency)
    );
}

#[test]
fn r07_without_deps_emits_unresolved_and_exits_zero() {
    let ws = TempWorkspace::new("r07");
    let pos = ws.copy_fixture("r01_positive_go");
    let deps = ws.copy_fixture("deps/go_stdlib");
    let neg = ws.copy_fixture("r01_negative_go");

    let report = analyze_paths(&CheckConfig {
        paths: vec![pos],
        deps: vec![],
        lang: Language::Go,
        format: OutputFormat::Json,
    })
    .expect("r07 without deps");
    assert_eq!(report.exit_code(), 0);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].rule, RuleId::R07UnresolvedMissingSources);
    assert_eq!(report.findings[0].status, ReferenceStatus::Unresolved);

    let resolved = analyze_paths(&CheckConfig {
        paths: vec![neg],
        deps: vec![deps],
        lang: Language::Go,
        format: OutputFormat::Json,
    })
    .expect("r07 negative with deps");
    assert_eq!(resolved.findings.len(), 0);
}

#[test]
fn cli_byte_identical_across_two_runs_and_exit_codes() {
    let ws = TempWorkspace::new("cli_determinism");
    let deps = ws.copy_fixture("deps/go_stdlib");
    let pos = ws.copy_fixture("r01_positive_go");

    for fmt in ["json", "md"] {
        let args = vec![
            "apicheck".to_string(),
            "check".to_string(),
            pos.to_string_lossy().to_string(),
            "--lang".to_string(),
            "go".to_string(),
            "--deps".to_string(),
            deps.to_string_lossy().to_string(),
            "--format".to_string(),
            fmt.to_string(),
        ];
        let mut out1 = Vec::new();
        let mut err1 = Vec::new();
        let code1 = run_cli(&args, &mut out1, &mut err1);

        let mut out2 = Vec::new();
        let mut err2 = Vec::new();
        let code2 = run_cli(&args, &mut out2, &mut err2);

        assert_eq!(code1, 1);
        assert_eq!(code2, 1);
        assert_eq!(out1, out2, "output must be byte-identical for format {fmt}");
        assert_eq!(err1.len(), 0);
    }

    // Index subcommand round-trip
    let index_file = ws.root.join("index.json");
    let idx_args = vec![
        "index".to_string(),
        deps.to_string_lossy().to_string(),
        "--lang".to_string(),
        "go".to_string(),
        "--out".to_string(),
        index_file.to_string_lossy().to_string(),
    ];
    let mut idx_out = Vec::new();
    let mut idx_err = Vec::new();
    assert_eq!(run_cli(&idx_args, &mut idx_out, &mut idx_err), 0);
    let loaded = load_index(&index_file).expect("load saved index");
    assert!(loaded.known_namespaces.contains("strings"));

    // Check using the pre-built index.json as --deps
    let check_with_idx = vec![
        "check".to_string(),
        pos.to_string_lossy().to_string(),
        "--deps".to_string(),
        index_file.to_string_lossy().to_string(),
        "--format".to_string(),
        "json".to_string(),
    ];
    let mut c_out = Vec::new();
    let mut c_err = Vec::new();
    assert_eq!(run_cli(&check_with_idx, &mut c_out, &mut c_err), 1);

    // Usage error -> exit code 2
    let bad_args = vec!["check".to_string(), "--unknown-flag".to_string()];
    let mut b_out = Vec::new();
    let mut b_err = Vec::new();
    assert_eq!(run_cli(&bad_args, &mut b_out, &mut b_err), 2);
    assert_ne!(b_err.len(), 0);

    // Help command -> exit code 0
    let help_args = vec!["--help".to_string()];
    assert_eq!(run_cli(&help_args, &mut b_out, &mut b_err), 0);
}

#[test]
fn error_codes_and_manifest_variants() {
    let err = Error::usage("bad flag");
    assert_eq!(err.code(), "ERR_USAGE");
    assert!(err.to_string().contains("ERR_USAGE"));

    let ws = TempWorkspace::new("manifests_all");
    let go_r06 = ws.copy_fixture("r06_positive_go");
    let java_r06 = ws.copy_fixture("r06_positive_java");

    let rep_go = analyze_paths(&CheckConfig {
        paths: vec![go_r06],
        deps: vec![],
        lang: Language::Go,
        format: OutputFormat::Markdown,
    })
    .expect("go r06");
    assert!(
        rep_go
            .findings
            .iter()
            .any(|f| f.rule == RuleId::R06UndeclaredDependency)
    );

    let rep_java = analyze_paths(&CheckConfig {
        paths: vec![java_r06],
        deps: vec![],
        lang: Language::Java,
        format: OutputFormat::Markdown,
    })
    .expect("java r06");
    assert!(
        rep_java
            .findings
            .iter()
            .any(|f| f.rule == RuleId::R06UndeclaredDependency)
    );

    let built = build_index(&ws.root, Language::Auto, false).expect("build workspace index");
    let out_idx = ws.root.join("ws_idx.json");
    save_index(&built, &out_idx).expect("save ws index");
    assert!(out_idx.exists());
}

proptest! {
    #[test]
    fn levenshtein_is_symmetric_and_zero_on_identical(a in "[a-zA-Z_]{0,16}", b in "[a-zA-Z_]{0,16}") {
        prop_assert_eq!(levenshtein(&a, &a), 0);
        prop_assert_eq!(levenshtein(&a, &b), levenshtein(&b, &a));
    }
}
