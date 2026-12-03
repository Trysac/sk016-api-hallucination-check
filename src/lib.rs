// The README is the crate documentation, so its usage example runs as a doc test.
#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

pub mod analyzer;
pub mod cli;
pub mod indexer;
pub mod model;

pub use analyzer::{ analyze_paths, levenshtein };
pub use cli::run_cli;
pub use indexer::{ build_index, load_index, save_index };
pub use model::{
    CheckConfig, CheckReport, DeclaredDeps, Error, Finding, Language, OutputFormat, ReferenceStatus,
    RuleId, Severity, SymbolDef, SymbolIndex, Visibility,
};
