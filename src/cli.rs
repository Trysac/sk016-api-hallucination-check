//! Command-line parser and deterministic JSON / Markdown formatters.

use std::fmt::Write as _;
use std::io::Write;
use std::path::PathBuf;

use crate::analyzer::analyze_paths;
use crate::indexer::{build_index, escape_json, save_index};
use crate::model::{CheckConfig, CheckReport, Error, Language, OutputFormat};

/// Executes the CLI against `args`, writing output to `stdout` and errors to `stderr`.
///
/// Returns exit code `0` when no error findings exist, `1` when error findings are reported,
/// and `2` on usage or input errors.
pub fn run_cli<W1: Write, W2: Write>(args: &[String], stdout: &mut W1, stderr: &mut W2) -> u8 {
    match execute_cli(args, stdout) {
        Ok(code) => code,
        Err(err) => {
            let _ = writeln!(stderr, "{err}");
            2
        }
    }
}

fn execute_cli<W: Write>(args: &[String], stdout: &mut W) -> Result<u8, Error> {
    let slice = if args.first().map(String::as_str) == Some("apicheck") {
        &args[1..]
    } else {
        args
    };

    let Some(subcmd) = slice.first().map(String::as_str) else {
        return Err(Error::usage("missing command; expected `check` or `index`"));
    };

    match subcmd {
        "check" => run_check_cmd(&slice[1..], stdout),
        "index" => run_index_cmd(&slice[1..], stdout),
        "--help" | "-h" | "help" => {
            write_help(stdout)?;
            Ok(0)
        }
        other => Err(Error::usage(&format!(
            "unknown subcommand `{other}`; expected `check` or `index`"
        ))),
    }
}

fn write_help<W: Write>(stdout: &mut W) -> Result<(), Error> {
    writeln!(
        stdout,
        "Usage:\n  apicheck check <paths...> [--lang go|rust|java|auto] [--deps <dir>...] [--format json|md]\n  apicheck index <dir> [--lang go|rust|java|auto] --out <index.json>"
    )
    .map_err(|e| Error::io(&e.to_string()))
}

fn run_check_cmd<W: Write>(args: &[String], stdout: &mut W) -> Result<u8, Error> {
    let mut paths = Vec::new();
    let mut deps = Vec::new();
    let mut lang = Language::Auto;
    let mut format = OutputFormat::Markdown;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--lang" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| Error::usage("missing value for --lang"))?;
                lang = Language::parse(val)?;
                i += 1;
            }
            "--format" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| Error::usage("missing value for --format"))?;
                format = OutputFormat::parse(val)?;
                i += 1;
            }
            "--deps" => {
                i += 1;
                if i >= args.len() || args[i].starts_with("--") {
                    return Err(Error::usage("missing path after --deps"));
                }
                while i < args.len() && !args[i].starts_with("--") {
                    deps.push(PathBuf::from(&args[i]));
                    i += 1;
                }
            }
            flag if flag.starts_with('-') => {
                return Err(Error::usage(&format!("unknown flag: {flag}")));
            }
            positional => {
                paths.push(PathBuf::from(positional));
                i += 1;
            }
        }
    }

    let config = CheckConfig {
        paths,
        deps,
        lang,
        format,
    };
    let report = analyze_paths(&config)?;
    let rendered = match config.format {
        OutputFormat::Json => format_report_json(&report),
        OutputFormat::Markdown => format_report_markdown(&report),
    };
    write!(stdout, "{rendered}").map_err(|e| Error::io(&e.to_string()))?;
    Ok(report.exit_code())
}

fn run_index_cmd<W: Write>(args: &[String], stdout: &mut W) -> Result<u8, Error> {
    let mut dir: Option<PathBuf> = None;
    let mut lang = Language::Auto;
    let mut out: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--lang" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| Error::usage("missing value for --lang"))?;
                lang = Language::parse(val)?;
                i += 1;
            }
            "--out" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| Error::usage("missing value for --out"))?;
                out = Some(PathBuf::from(val));
                i += 1;
            }
            flag if flag.starts_with('-') => {
                return Err(Error::usage(&format!("unknown flag: {flag}")));
            }
            positional => {
                if dir.is_some() {
                    return Err(Error::usage(
                        "only one directory argument is allowed for `index`",
                    ));
                }
                dir = Some(PathBuf::from(positional));
                i += 1;
            }
        }
    }

    let target_dir = dir.ok_or_else(|| Error::usage("missing directory for `index`"))?;
    let out_path = out.ok_or_else(|| Error::usage("missing --out <index.json> for `index`"))?;

    let index = build_index(&target_dir, lang, true)?;
    save_index(&index, &out_path)?;
    writeln!(
        stdout,
        "indexed {} namespace(s) into {}",
        index.known_namespaces.len(),
        out_path.to_string_lossy().replace('\\', "/")
    )
    .map_err(|e| Error::io(&e.to_string()))?;
    Ok(0)
}

/// Formats a [`CheckReport`] as deterministic JSON.
#[must_use]
pub fn format_report_json(report: &CheckReport) -> String {
    let mut lines = Vec::new();
    lines.push("{".to_string());
    lines.push(format!("  \"ok_count\": {},", report.ok_count));
    lines.push(format!("  \"finding_count\": {},", report.findings.len()));
    lines.push("  \"findings\": [".to_string());
    for (idx, f) in report.findings.iter().enumerate() {
        let comma = if idx + 1 == report.findings.len() {
            ""
        } else {
            ","
        };
        let suggestion_json = match &f.suggestion {
            Some(s) => format!("\"{}\"", escape_json(s)),
            None => "null".to_string(),
        };
        let distance_json = match f.distance {
            Some(d) => d.to_string(),
            None => "null".to_string(),
        };
        lines.push(format!(
            "    {{\"file\":\"{}\",\"line\":{},\"rule\":\"{}\",\"severity\":\"{}\",\"status\":\"{}\",\"symbol\":\"{}\",\"message\":\"{}\",\"suggestion\":{},\"distance\":{}}}{comma}",
            escape_json(&f.file),
            f.line,
            f.rule.as_str(),
            f.severity.as_str(),
            f.status.as_str(),
            escape_json(&f.symbol),
            escape_json(&f.message),
            suggestion_json,
            distance_json,
        ));
    }
    lines.push("  ]".to_string());
    lines.push("}\n".to_string());
    lines.join("\n")
}

/// Formats a [`CheckReport`] as a deterministic Markdown report.
#[must_use]
pub fn format_report_markdown(report: &CheckReport) -> String {
    let mut out = String::new();
    out.push_str("# API Hallucination Check Report\n\n");
    let _ = write!(
        out,
        "- Verified OK references: {}\n- Total findings: {}\n\n",
        report.ok_count,
        report.findings.len()
    );
    if report.findings.is_empty() {
        out.push_str("No findings.\n");
        return out;
    }
    out.push_str("| File | Line | Rule | Severity | Status | Symbol | Message | Suggestion |\n");
    out.push_str("| --- | --- | --- | --- | --- | --- | --- | --- |\n");
    for f in &report.findings {
        let suggestion = f.suggestion.as_deref().unwrap_or("-");
        let _ = writeln!(
            out,
            "| `{}` | {} | `{}` | {} | {} | `{}` | {} | {} |",
            f.file,
            f.line,
            f.rule.as_str(),
            f.severity.as_str(),
            f.status.as_str(),
            f.symbol,
            f.message,
            suggestion
        );
    }
    out
}
