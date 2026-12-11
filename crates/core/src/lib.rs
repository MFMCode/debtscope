//! Dominio puro de debtscope.
//!
//! Este crate no hace entrada/salida ni conoce el sistema operativo, `git`,
//! `tree-sitter` ni la red. Sus dependencias se limitan a las permitidas por la
//! prueba `rnf_05_core_depends_only_on_allowed_crates`.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod analyze;
pub mod authors;
pub mod churn;
pub mod complexity;
pub mod counts;
pub mod coupling;
pub mod deps;
pub mod exclude;
pub mod fetch;
pub mod history;
pub mod history_report;
pub mod hotspot;
pub mod hygiene;
pub mod language;
pub mod marker;
pub mod report;
pub mod secrets;
pub mod time;
pub mod window;
pub use analyze::{TextAnalysis, analyze_text};
pub use authors::{AuthorTotals, FileAuthors, Ownership, compute_ownership, is_bot};
pub use churn::{
    DEFAULT_HALF_LIFE_DAYS, DEFAULT_MAX_FILES_PER_COMMIT, FileChurn, HalfLife, ParamsError,
    Resolved, ResolvedChange, ResolvedCommit, churn_by_file, resolve_commits,
};
pub use complexity::{
    ApproxReason, FileComplexity, FileStructure, FunctionComplexity, MODULE_NAME, Structure,
    TOP_PER_FILE, Unit, UnitKind,
};
pub use counts::LineCounts;
pub use coupling::{
    CoupledPair, Coupling, CouplingParams, DEFAULT_MIN_DEGREE, DEFAULT_MIN_SHARED,
    MAX_PAIRS_LISTED, compute_coupling, coupling_degree,
};
pub use deps::{
    DepError, DepErrorReason, DepKind, DepSource, DepSummary, Dependency, DependencyReport,
    Duplicate, Ecosystem, EcosystemSummary, Lockfile, Manifest, Pin, compare_versions,
    find_duplicates,
};
pub use exclude::{
    GENERATED_HEADER_LINES, is_example_path, is_excluded_path, is_generated_text, is_test_path,
    is_vendored_path,
};
pub use fetch::fetch_commits;
pub use history::{
    Author, Commit, FileChange, HistoryError, HistoryQuery, HistorySource, InMemoryHistory,
    TrackedFiles,
};
pub use history_report::{
    AuthorsSummary, CommitStats, FileHistory, History, HistoryOptions, HistoryReport,
    MAX_AUTHORS_LISTED, QuadrantCounts, UnavailableReason, WindowInfo, build_history,
};
pub use hotspot::{
    Complexity, DEFAULT_THRESHOLD, HotspotScore, Quadrant, percentile_ranks, score_files,
};
pub use hygiene::{
    CheckStatus, HygieneCheck, HygieneInput, HygieneReport, MAX_LISTED_PATHS,
    evaluate as evaluate_hygiene,
};
pub use language::{
    BlockComment, LANGUAGES, LanguageKind, LanguageSpec, StringDelimiter, detect_language,
    language_kind,
};
pub use marker::{Marker, MarkerKind};
pub use report::{
    ComplexitySummary, DirectoryStats, FileMetrics, FileOutcome, LanguageStats, MarkerHit, Report,
    ReportError, Reporter, SCHEMA_VERSION, SkipReason, SkippedFile, Summary, TOP_FUNCTIONS,
    ToolInfo, TopFunction, build_report,
};
pub use secrets::{
    Confidence, MAX_MASK_PREFIX, Masked, SecretFinding, SecretReport, SecretSummary,
};
pub use window::{
    DEFAULT_MAX_COMMITS, DEFAULT_MIN_COMMITS, TWELVE_MONTHS_SECONDS, Window, WindowParams,
    WindowReason, WindowRequest, select_window,
};
