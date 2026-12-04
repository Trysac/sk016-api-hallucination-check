//! Core data models, error types, rule identifiers, and configuration structures.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;

/// Maximum allowed size in bytes for a single source or manifest file (2 MiB).
pub const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;

/// Maximum directory traversal depth when scanning project or dependency trees.
pub const MAX_DIR_DEPTH: usize = 32;

/// Maximum number of indexed symbols retained in memory.
pub const MAX_INDEX_ENTRIES: usize = 50_000;

/// Supported source languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Language {
    /// Go source files (`.go`).
    Go,
    /// Rust source files (`.rs`).
    Rust,
    /// Java source files (`.java`).
    Java,
    /// Automatically detect language per file extension.
    Auto,
}

impl Language {
    /// Parses a `--lang` flag value.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Usage`] if the language name is not one of `go`, `rust`, `java`, or `auto`.
    pub fn parse(raw: &str) -> Result<Self, Error> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "go" => Ok(Self::Go),
            "rust" | "rs" => Ok(Self::Rust),
            "java" => Ok(Self::Java),
            "auto" => Ok(Self::Auto),
            other => Err(Error::usage(&format!("unsupported language: {other}"))),
        }
    }

    /// Infers the concrete language from a file extension.
    #[must_use]
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext {
            "go" => Some(Self::Go),
            "rs" => Some(Self::Rust),
            "java" => Some(Self::Java),
            _ => None,
        }
    }

    /// Returns the canonical lowercase identifier for the language.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Go => "go",
            Self::Rust => "rust",
            Self::Java => "java",
            Self::Auto => "auto",
        }
    }
}

/// Supported output formats for `check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    /// Machine-readable JSON output.
    Json,
    /// Human-readable Markdown report.
    Markdown,
}

impl OutputFormat {
    /// Parses a `--format` flag value.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Usage`] if the format is not `json` or `md`.
    pub fn parse(raw: &str) -> Result<Self, Error> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "json" => Ok(Self::Json),
            "md" | "markdown" => Ok(Self::Markdown),
            other => Err(Error::usage(&format!("unsupported format: {other}"))),
        }
    }
}

/// Rule identifiers emitted by `api-hallucination-check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleId {
    /// `SK016-R01`: Non-existent symbol when sources for the namespace/type are available.
    R01NonExistentSymbol,
    /// `SK016-R02`: Argument count mismatch against the indexed signature.
    R02ArgCountMismatch,
    /// `SK016-R03`: Method exists on another type or close alternative on the target type.
    R03MethodOnOtherType,
    /// `SK016-R04`: Symbol is private or crate-internal (`pub(crate)`) and called from outside.
    R04PrivateSymbol,
    /// `SK016-R05`: Symbol is marked deprecated (`#[deprecated]`, `@Deprecated`, `Deprecated:`).
    R05DeprecatedSymbol,
    /// `SK016-R06`: Imported module, package, or crate is not declared in the project manifest.
    R06UndeclaredDependency,
    /// `SK016-R07`: Informative notice when dependency sources are unavailable to resolve a call.
    R07UnresolvedMissingSources,
}

impl RuleId {
    /// Stable string identifier for the rule.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::R01NonExistentSymbol => "SK016-R01",
            Self::R02ArgCountMismatch => "SK016-R02",
            Self::R03MethodOnOtherType => "SK016-R03",
            Self::R04PrivateSymbol => "SK016-R04",
            Self::R05DeprecatedSymbol => "SK016-R05",
            Self::R06UndeclaredDependency => "SK016-R06",
            Self::R07UnresolvedMissingSources => "SK016-R07",
        }
    }

    /// Severity associated with the rule.
    #[must_use]
    pub const fn severity(self) -> Severity {
        match self {
            Self::R01NonExistentSymbol
            | Self::R02ArgCountMismatch
            | Self::R03MethodOnOtherType
            | Self::R04PrivateSymbol
            | Self::R06UndeclaredDependency => Severity::Error,
            Self::R05DeprecatedSymbol => Severity::Warning,
            Self::R07UnresolvedMissingSources => Severity::Info,
        }
    }

    /// Status classification for reports.
    #[must_use]
    pub const fn status(self) -> ReferenceStatus {
        match self {
            Self::R07UnresolvedMissingSources => ReferenceStatus::Unresolved,
            Self::R05DeprecatedSymbol => ReferenceStatus::Ok,
            Self::R01NonExistentSymbol
            | Self::R02ArgCountMismatch
            | Self::R03MethodOnOtherType
            | Self::R04PrivateSymbol
            | Self::R06UndeclaredDependency => ReferenceStatus::Error,
        }
    }
}

impl fmt::Display for RuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Severity of a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Informative finding (does not fail the check).
    Info,
    /// Warning finding (does not fail the check).
    Warning,
    /// Error finding (causes exit code `1`).
    Error,
}

impl Severity {
    /// Lowercase label used in serialized output.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

/// Reference verification state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReferenceStatus {
    /// Symbol exists and signature matches.
    Ok,
    /// Verification failed due to a rule violation.
    Error,
    /// Source code for the target dependency was not provided.
    Unresolved,
}

impl ReferenceStatus {
    /// Lowercase status string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Error => "error",
            Self::Unresolved => "unresolved",
        }
    }
}

/// Visibility of an indexed symbol definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Visibility {
    /// Publicly exported symbol (`pub`, capitalized Go identifier, Java `public`).
    Public,
    /// Crate- or package-restricted symbol (`pub(crate)`, `pub(super)`, package-private).
    CrateOrPackage,
    /// Private symbol.
    Private,
}

impl Visibility {
    /// Canonical string representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::CrateOrPackage => "crate",
            Self::Private => "private",
        }
    }

    /// Parses a visibility string from a serialized index.
    #[must_use]
    pub fn from_tag(tag: &str) -> Self {
        match tag {
            "public" => Self::Public,
            "crate" => Self::CrateOrPackage,
            _ => Self::Private,
        }
    }
}

/// Definition of a function or method discovered during indexing.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SymbolDef {
    /// Language of the symbol.
    pub language: Language,
    /// Package, module, crate, or receiver type name (for example `strings`, `Vec`, `List`).
    pub namespace: String,
    /// Function or method name (for example `Reverse`, `push`, `size`).
    pub name: String,
    /// Number of explicit parameters (excluding `self`/`&self`/`&mut self` receiver).
    pub arity: usize,
    /// Visibility of the symbol.
    pub visibility: Visibility,
    /// Whether the symbol is marked deprecated.
    pub deprecated: bool,
    /// Whether the symbol comes from external `--deps` rather than the target project.
    pub from_deps: bool,
    /// Defining file path (normalized with forward slashes).
    pub file: String,
    /// 1-based line number of the definition.
    pub line: usize,
}

/// Deterministic symbol index across project and dependency files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SymbolIndex {
    /// Indexed symbol definitions keyed by `(namespace, name)`.
    pub symbols: BTreeMap<(String, String), Vec<SymbolDef>>,
    /// Namespaces whose source definitions are present in the index.
    pub known_namespaces: BTreeSet<String>,
    /// Whether any `--deps` paths were provided.
    pub has_deps_sources: bool,
}

impl SymbolIndex {
    /// Inserts a symbol definition while respecting [`MAX_INDEX_ENTRIES`].
    pub fn insert(&mut self, def: SymbolDef) {
        let total: usize = self.symbols.values().map(Vec::len).sum();
        if total >= MAX_INDEX_ENTRIES {
            return;
        }
        self.known_namespaces.insert(def.namespace.clone());
        let key = (def.namespace.clone(), def.name.clone());
        let bucket = self.symbols.entry(key).or_default();
        if !bucket.contains(&def) {
            bucket.push(def);
            bucket.sort();
        }
    }

    /// Merges another index into this one.
    pub fn merge(&mut self, other: Self) {
        self.has_deps_sources = self.has_deps_sources || other.has_deps_sources;
        for ns in other.known_namespaces {
            self.known_namespaces.insert(ns);
        }
        for (_k, defs) in other.symbols {
            for def in defs {
                self.insert(def);
            }
        }
    }
}

/// Declared dependencies parsed from `go.mod`, `Cargo.toml`, and `pom.xml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeclaredDeps {
    /// Whether a Go manifest (`go.mod`) was discovered.
    pub has_go_mod: bool,
    /// Declared Go module paths or final package segments.
    pub go_packages: BTreeSet<String>,
    /// Whether a Rust manifest (`Cargo.toml`) was discovered.
    pub has_cargo_toml: bool,
    /// Declared Rust crate names (normalized with underscores).
    pub rust_crates: BTreeSet<String>,
    /// Whether a Java Maven manifest (`pom.xml`) was discovered.
    pub has_pom_xml: bool,
    /// Declared Java groupId/artifactId tokens.
    pub java_packages: BTreeSet<String>,
}

/// A single diagnostic finding produced by the analyzer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    /// Source file path (normalized with forward slashes).
    pub file: String,
    /// 1-based line number.
    pub line: usize,
    /// Triggered rule identifier.
    pub rule: RuleId,
    /// Severity level.
    pub severity: Severity,
    /// Reference verification status.
    pub status: ReferenceStatus,
    /// Referenced symbol (`namespace.name` or `namespace::name`).
    pub symbol: String,
    /// Human-readable explanation.
    pub message: String,
    /// Optional replacement suggestion.
    pub suggestion: Option<String>,
    /// Optional Levenshtein edit distance to the suggested symbol.
    pub distance: Option<usize>,
}

/// Configuration for a `check` invocation.
#[derive(Debug, Clone)]
pub struct CheckConfig {
    /// Target files or directories to verify.
    pub paths: Vec<PathBuf>,
    /// Dependency source directories or pre-built index files.
    pub deps: Vec<PathBuf>,
    /// Language filter (`auto`, `go`, `rust`, `java`).
    pub lang: Language,
    /// Output serialization format.
    pub format: OutputFormat,
}

/// Complete result of running `check`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckReport {
    /// Ordered list of findings.
    pub findings: Vec<Finding>,
    /// Number of verified references that matched without issues.
    pub ok_count: usize,
}

impl CheckReport {
    /// Returns `true` if any finding has [`Severity::Error`].
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.findings.iter().any(|f| f.severity == Severity::Error)
    }

    /// Computes the process exit code (`0` when clean/info/warning only, `1` on error findings).
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        u8::from(self.has_errors())
    }
}

/// Crate error type with stable machine-readable codes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Command-line usage or validation error (exit code `2`).
    Usage(String),
    /// Input file exceeds [`MAX_FILE_BYTES`].
    InputTooLarge {
        /// Path of the offending file.
        path: String,
        /// Maximum accepted size in bytes.
        limit: usize,
    },
    /// Directory tree exceeds [`MAX_DIR_DEPTH`].
    DepthLimitExceeded {
        /// Path of the directory that is too deep.
        path: String,
        /// Maximum accepted depth.
        limit: usize,
    },
    /// Filesystem I/O failure.
    Io(String),
}

impl Error {
    /// Creates a usage error with a bounded message.
    #[must_use]
    pub fn usage(msg: &str) -> Self {
        Self::Usage(truncate_msg(msg))
    }

    /// Creates an I/O error with a bounded message.
    #[must_use]
    pub fn io(msg: &str) -> Self {
        Self::Io(truncate_msg(msg))
    }

    /// Stable machine-readable error code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Usage(_) => "ERR_USAGE",
            Self::InputTooLarge { .. } => "ERR_INPUT_TOO_LARGE",
            Self::DepthLimitExceeded { .. } => "ERR_DEPTH_LIMIT",
            Self::Io(_) => "ERR_IO",
        }
    }
}

fn truncate_msg(msg: &str) -> String {
    const MAX_LEN: usize = 180;
    if msg.len() <= MAX_LEN {
        msg.to_string()
    } else {
        let mut end = MAX_LEN;
        while !msg.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}...", &msg[..end])
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(msg) => write!(f, "usage error ({}): {msg}", self.code()),
            Self::InputTooLarge { path, limit } => write!(
                f,
                "input too large ({}): {} exceeds {limit} bytes",
                self.code(),
                truncate_msg(path)
            ),
            Self::DepthLimitExceeded { path, limit } => write!(
                f,
                "depth limit exceeded ({}): {} exceeds depth {limit}",
                self.code(),
                truncate_msg(path)
            ),
            Self::Io(msg) => write!(f, "i/o error ({}): {msg}", self.code()),
        }
    }
}

impl std::error::Error for Error {}
