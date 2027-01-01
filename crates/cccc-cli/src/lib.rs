//! The unified `cccc` CLI.
//!
//! One binary measures Cognitive Complexity and Cyclomatic Complexity across
//! every bundled language. A file is routed to the right front-end by its
//! extension (see [`lang`]), so a single run can analyze a mixed-language tree.
//! Recurring options can be baked into a `cccc.toml` config file (see
//! [`config`]); CLI flags always take precedence over it.
//!
//! Everything common to the languages lives here: argument parsing, config
//! resolution, file discovery, the results cache (see [`cache`]), parallel
//! analysis, the threshold/`--min`/`--violations`/`--top` logic, and output
//! rendering (JSON / table / simple). Each language supplies only how to
//! analyze one file and its default extensions, via the [`lang::LANGUAGES`]
//! registry.
//!
//! ## Exit codes
//!
//! [`run`] returns a process exit code with a consistent meaning:
//! - `0` — success (including an existing input path that simply contains no
//!   matching files: "nothing to analyze" is not an error).
//! - `1` — a `--max-cognitive`/`--max-cyclomatic` threshold was exceeded
//!   (the CI gate).
//! - `2` — unable to proceed: a given path does not exist, a config/`--lang`
//!   value was invalid, or the worker pool could not be created. (clap's own
//!   usage errors also exit `2`.)

mod cache;
mod cli;
pub mod config;
pub mod lang;
mod output;
mod walk;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use clap::parser::ValueSource;
use clap::{CommandFactory, FromArgMatches};
use rayon::prelude::*;

use cccc_core::report::{self, FileReport, FunctionReport, Metric, Report};
use cli::Cli;
use config::{Config, Format};

/// Below this many files, sequential analysis beats paying for a rayon pool.
const PARALLEL_THRESHOLD: usize = 16;

/// Analyze one file's source into a [`FileReport`]. Implemented per language by
/// the relevant adapter (e.g. `cccc_es::analyze_source`).
pub type AnalyzeFn = fn(&Path, &str) -> FileReport;

/// Stack size for every thread that analyzes files or handles reports: the one
/// [`run`] works on and each rayon worker. It covers what adapters are
/// guaranteed ([`cccc_core::guard::STACK_SIZE`]), so they run in place instead
/// of switching stacks per file, plus room for the reports they return: those
/// nest functions up to [`cccc_core::guard::MAX_NESTING_DEPTH`] deep, and
/// caching, rendering and dropping them all recurse per level — too much for
/// the 2 MiB rayon default or a 1 MiB Windows main thread. Reserved, not
/// committed: idle threads cost address space, not memory.
const STACK_SIZE: usize = cccc_core::guard::STACK_SIZE + (64 << 20);

/// Whether this build can spawn threads. WebAssembly (`wasm32-wasip1`) has
/// none: there everything runs on the one thread the runtime starts, whose
/// stack the linker sizes (see `.github/scripts/build-wasm.sh`).
pub(crate) const THREADS: bool = cfg!(not(target_family = "wasm"));

/// Run the CLI end to end and return a process exit code.
pub fn run() -> i32 {
    if !THREADS {
        return run_on_current_thread();
    }
    std::thread::Builder::new()
        .name("cccc".into())
        .stack_size(STACK_SIZE)
        .spawn(run_on_current_thread)
        .expect("failed to spawn the main cccc thread")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

fn run_on_current_thread() -> i32 {
    let command = Cli::command()
        .name("cccc")
        .bin_name("cccc")
        .version(env!("CARGO_PKG_VERSION"));
    let matches = command.get_matches();
    let cli = match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(e) => e.exit(),
    };

    // Load the config file (honoring --config/--no-config) before resolving any
    // option, so CLI flags can be layered on top of it.
    let config = match Config::resolve(cli.config.as_deref(), cli.no_config) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("cccc: {e}");
            return 2;
        }
    };

    // Resolve each option as: explicit CLI value > config file > built-in
    // default. `was_set` distinguishes a flag the user actually passed from one
    // sitting at its clap default (needed for the boolean flags).
    let was_set = |id: &str| matches.value_source(id) == Some(ValueSource::CommandLine);
    // `--table` / `table` predate `--format` and are kept (deprecated) as
    // aliases for `format = table`; nudge users towards the replacement.
    if cli.table {
        output::warn("cccc: warning: --table is deprecated; use --format table");
    }
    if config.table.is_some() {
        output::warn(
            "cccc: warning: `table` in the config file is deprecated; use `format = \"table\"`",
        );
    }
    // `--format` and `--table` are mutually exclusive on the command line
    // (clap). Either one beats the config file, where `format` in turn beats
    // the `table` shorthand.
    let format = if let Some(format) = cli.format {
        format
    } else if cli.table {
        Format::Table
    } else if let Some(format) = config.format {
        format
    } else if config.table.unwrap_or(false) {
        Format::Table
    } else {
        Format::Json
    };
    let table = format == Format::Table;
    let no_ignore = if was_set("no_ignore") {
        cli.no_ignore
    } else {
        config.no_ignore.unwrap_or(false)
    };
    let exclude_patterns = if was_set("exclude") {
        cli.exclude.clone()
    } else {
        config.exclude.clone().unwrap_or_default()
    };
    let pretty = if was_set("pretty") {
        cli.pretty
    } else {
        config.pretty.unwrap_or(false)
    };
    // The cache is on when the user says so (`--cache`, an explicit
    // `--cache-file`, or `cache = true` in the config) and `--no-cache` doesn't
    // veto it. The file defaults to `.cccc.cache` beside the config file, so a
    // project-enabled cache lands in the same place from any subdirectory.
    let cache_enabled = if cli.no_cache {
        false
    } else {
        cli.cache || cli.cache_file.is_some() || config.cache.unwrap_or(false)
    };
    let cache_path: Option<std::path::PathBuf> = cache_enabled.then(|| {
        cli.cache_file
            .clone()
            .or_else(|| config.cache_file.clone())
            .unwrap_or_else(|| {
                config
                    .source_dir
                    .as_deref()
                    .unwrap_or(Path::new(""))
                    .join(".cccc.cache")
            })
    });
    // Tooling introspection: report where the cache would live (nothing when
    // disabled) so wrappers like CI actions can wire persistence around it
    // without re-implementing config discovery.
    if cli.print_cache_file {
        if let Some(path) = &cache_path {
            println!("{}", path.display());
        }
        return 0;
    }

    let max_cognitive = cli.max_cognitive.or(config.max_cognitive);
    let max_cyclomatic = cli.max_cyclomatic.or(config.max_cyclomatic);
    let min = cli.min.or(config.min);
    let violations = if cli.no_violations {
        false
    } else {
        cli.violations || config.violations.unwrap_or(false)
    };
    // `--violations` is defined by the thresholds alone: without one it would
    // report nothing and look like a pass, and `--min` / `--top-*` would only
    // blur which functions it reports. A `min` from the config file is ignored
    // rather than rejected, so a project can keep one for its other runs.
    if violations {
        if max_cognitive.is_none() && max_cyclomatic.is_none() {
            eprintln!(
                "cccc: --violations needs --max-cognitive and/or --max-cyclomatic (or `max-cognitive` / `max-cyclomatic` in cccc.toml)"
            );
            return 2;
        }
        for flag in ["min", "top_cognitive", "top_cyclomatic"] {
            if was_set(flag) {
                let flag = flag.replace('_', "-");
                if cli.violations {
                    eprintln!("cccc: --{flag} cannot be used with --violations");
                } else {
                    eprintln!(
                        "cccc: --{flag} cannot be used with `violations = true` in the config file; pass --no-violations to turn it off"
                    );
                }
                return 2;
            }
        }
    }
    let min = if violations { None } else { min };
    let jobs_opt = cli.jobs.or(config.jobs);
    let lang_filter = cli.lang.clone().or_else(|| config.languages.clone());
    let exclude_lang_filter = cli
        .exclude_lang
        .clone()
        .or_else(|| config.exclude_languages.clone());
    // Resolve extensions from both the config `[ext]` table and the `--ext`
    // flag. `per_lang_ext` (keyed by canonical language name) replaces a
    // language's default extensions and routes them to it; `global_ext` is a
    // cross-language scan filter. CLI per-language entries override the config's.
    let (per_lang_ext, global_ext) = match resolve_ext(config.ext.clone(), cli.ext.as_deref()) {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("cccc: {e}");
            return 2;
        }
    };

    // A path that doesn't exist is almost always a typo, so fail loudly rather
    // than silently reporting "no files". (A path that exists but contains no
    // matching files is still treated as an empty, successful run below.)
    let mut any_missing = false;
    for path in cli.paths.iter().filter(|p| !p.exists()) {
        eprintln!("cccc: path does not exist: {}", path.display());
        any_missing = true;
    }
    if any_missing {
        return 2;
    }

    // Determine which languages are in play and build the extension→analyzer
    // dispatch used to route each file.
    let languages =
        match lang::resolve_languages(lang_filter.as_deref(), exclude_lang_filter.as_deref()) {
            Ok(langs) => langs,
            Err(e) => {
                eprintln!("cccc: {e}");
                return 2;
            }
        };
    let dispatch = lang::build_dispatch(&languages, &per_lang_ext);

    // Which extensions to collect: a global `--ext` filter if one was given,
    // otherwise the union of the active languages' (possibly overridden)
    // extensions. Either way each file is dispatched by its own extension.
    let exts: Vec<String> = if global_ext.is_empty() {
        dispatch.keys().cloned().collect()
    } else {
        for ext in &global_ext {
            if !dispatch.contains_key(ext) {
                output::warn(&format!(
                    "cccc: warning: no active language analyzes .{ext} files; they will be skipped"
                ));
            }
        }
        global_ext
    };

    // Compile the exclude globs up front so a bad pattern fails loudly (exit 2)
    // rather than silently skipping nothing.
    let exclude = match walk::build_exclude_set(&exclude_patterns) {
        Ok(set) => set,
        Err(e) => {
            eprintln!("cccc: invalid --exclude pattern: {e}");
            return 2;
        }
    };

    // `--jobs` caps the worker count; without it we fall back to the number of
    // logical CPUs (1 if that can't be determined). Resolved before discovery
    // because the directory walk fans out across the same worker count.
    // A build without threads always runs with one job.
    let jobs = if !THREADS {
        1
    } else {
        jobs_opt.map(|j| j as usize).unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
        })
    };

    // Let cache validation ask git which files are clean and what their blob
    // SHAs are, so it can skip reading files whose mtime moved but whose
    // content didn't — the CI fast path: a fresh checkout resets every mtime
    // but writes a stat-clean index. Consulted (and under CI, started) only
    // when needed — see [`cache::LazyGitIndex`] — and only prepared at all
    // when there is an existing cache to validate against.
    let git_index = cache_path.as_ref().filter(|p| p.exists()).map(|_| {
        let root = match cli.paths.first() {
            Some(p) if p.is_dir() => p.clone(),
            Some(p) => p
                .parent()
                .filter(|d| !d.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf(),
            None => std::path::PathBuf::from("."),
        };
        cache::LazyGitIndex::new(root)
    });

    let files = walk::collect_files(&cli.paths, &exts, no_ignore, exclude.as_ref(), jobs);
    if files.is_empty() {
        eprintln!("cccc: no matching files found");
        return 0;
    }

    // For a handful of files, spinning up a rayon pool costs more than it
    // saves, so run sequentially. Above the threshold one pool drives every
    // parallel phase (cache validation, analysis, cache write-back), keeping
    // `--jobs` an honest bound on worker count.
    let pool = if jobs <= 1 || files.len() <= PARALLEL_THRESHOLD {
        None
    } else {
        match rayon::ThreadPoolBuilder::new()
            .num_threads(jobs)
            .stack_size(STACK_SIZE)
            .build()
        {
            Ok(pool) => Some(pool),
            Err(e) => {
                eprintln!("cccc: failed to start thread pool: {e}");
                return 2;
            }
        }
    };

    // Split the files into cache hits (report ready) and misses (to analyze).
    // Without a usable cache everything is a miss.
    let cache = cache_path.as_deref().and_then(cache::load);
    let mut sig_refreshed = false;
    let (cached_entries, to_analyze): (
        Vec<(FileReport, Option<cache::Sig>)>,
        Vec<&std::path::PathBuf>,
    ) = match &cache {
        Some(c) => {
            let git = git_index.as_ref();
            let checked: Vec<Result<cache::Hit, &std::path::PathBuf>> = match &pool {
                Some(pool) => pool.install(|| {
                    files
                        .par_iter()
                        .map(|p| check_cached(c, &dispatch, p, git))
                        .collect()
                }),
                None => files
                    .iter()
                    .map(|p| check_cached(c, &dispatch, p, git))
                    .collect(),
            };
            let mut hits = Vec::new();
            let mut misses = Vec::new();
            for entry in checked {
                match entry {
                    Ok(hit) => {
                        sig_refreshed |= hit.refreshed;
                        hits.push((hit.report, Some(hit.sig)));
                    }
                    Err(p) => misses.push(p),
                }
            }
            (hits, misses)
        }
        None => (Vec::new(), files.iter().collect()),
    };

    // Analyze the misses, signing each off the bytes just read when a cache is
    // in play (no cache, no hashing cost).
    let want_sig = cache_path.is_some();
    let mut entries: Vec<(FileReport, Option<cache::Sig>)> = match &pool {
        Some(pool) => pool.install(|| {
            to_analyze
                .par_iter()
                .filter_map(|p| read_and_analyze(&dispatch, p, want_sig))
                .collect()
        }),
        None => to_analyze
            .iter()
            .filter_map(|p| read_and_analyze(&dispatch, p, want_sig))
            .collect(),
    };
    entries.extend(cached_entries);

    // Refresh the cache — unless it is already exactly what we would write:
    // every file was a stat hit AND the cache holds nothing else. The second
    // check matters when files were deleted (or newly excluded) since the last
    // run — all-hits alone would skip the write and leave their stale entries
    // behind. A hit that passed by content hash also forces the write: its
    // stored mtime is stale, and persisting the refreshed one is what lets the
    // next run stat-hit instead of hashing again.
    let cache_is_current = cache.as_ref().is_some_and(|c| {
        to_analyze.is_empty() && !sig_refreshed && c.entry_count() == entries.len()
    });
    if let Some(cache_file) = cache_path.as_deref()
        && !cache_is_current
    {
        let store = |parallel| {
            cache::store(cache_file, &entries, parallel, &|p| {
                lang_for(&dispatch, p).map(|l| l.name)
            })
        };
        match &pool {
            Some(pool) => pool.install(|| store(true)),
            None => store(false),
        }
    }

    let mut reports: Vec<FileReport> = entries.into_iter().map(|(r, _)| r).collect();
    reports.sort_by(|a, b| a.path.cmp(&b.path));

    // Determine exit status before any `--min` filtering, so display options do
    // not change pass/fail behaviour.
    let fail = (max_cognitive.is_some() || max_cyclomatic.is_some())
        && reports
            .iter()
            .any(|r| exceeds(&r.functions, max_cognitive, max_cyclomatic));

    // Compute the summary over the full population, before `--min`/`--top` change
    // what is displayed, so the distribution always reflects all code.
    let summary = report::compute_summary(&reports);

    // Parse errors mean the scores may be computed from a partial parse. JSON
    // consumers see this in `summary`; for the human-readable views, warn on
    // stderr — with the affected paths — so it isn't lost in a long table.
    if format != Format::Json && summary.parse_error_count > 0 {
        output::warn(&format!(
            "cccc: warning: {} parse error(s) in {} file(s); results for those files may be incomplete:",
            summary.parse_error_count, summary.parse_error_file_count
        ));
        for r in reports.iter().filter(|r| !r.parse_errors.is_empty()) {
            output::warn(&format!("cccc:   {} ({})", r.path, r.parse_errors.len()));
        }
    }

    // `--top-*` is a distinct, flat ranking view that replaces the per-file
    // output. The two top flags are mutually exclusive (enforced by clap).
    let top_request = match (cli.top_cognitive, cli.top_cyclomatic) {
        (Some(n), _) => Some((Metric::Cognitive, n)),
        (_, Some(n)) => Some((Metric::Cyclomatic, n)),
        (None, None) => None,
    };
    if let Some((metric, n)) = top_request {
        let top = report::build_top_report(&reports, summary, metric, n);
        match format {
            Format::Json => output::print_json(&top, pretty),
            Format::Table => output::print_top_table(&top),
            Format::Simple => output::print_top_simple(&top),
        }
        return i32::from(fail);
    }

    // Which functions are reported in their own right. `--violations` and
    // `--min` are mutually exclusive (checked above).
    let selected = |f: &FunctionReport| {
        if violations {
            over_limit(f, max_cognitive, max_cyclomatic)
        } else {
            min.is_none_or(|m| f.cognitive >= m || f.cyclomatic >= m)
        }
    };
    if violations || min.is_some() {
        for r in &mut reports {
            r.functions = filter_tree(std::mem::take(&mut r.functions), &selected);
        }
    }
    // `--violations` asks for the offenders only, so a file without one is
    // noise in every format. With `--min`, a file left with no functions is an
    // empty block in the table that only buries the hot spots, so drop it
    // there too; JSON keeps every file so its `files` array stays a complete
    // inventory. Parse errors are already listed on stderr above, so nothing
    // is lost for those files.
    if violations || (table && min.is_some()) {
        reports.retain(|r| !r.functions.is_empty());
    }

    if format == Format::Simple {
        // The tree keeps the ancestors of selected functions for context; a
        // flat list has no use for them, so print the selected ones only.
        let limits = violations.then_some((max_cognitive, max_cyclomatic));
        let (fns, files) = output::print_simple(&reports, &selected, limits);
        if violations && fns > 0 {
            eprintln!(
                "cccc: {fns} function{} over the limits in {files} file{}",
                if fns == 1 { "" } else { "s" },
                if files == 1 { "" } else { "s" }
            );
        }
        return i32::from(fail);
    }

    let report = Report {
        files: reports,
        summary,
    };

    if table {
        output::print_table(&report);
    } else {
        output::print_json(&report, pretty);
    }

    i32::from(fail)
}

/// Resolved extension settings: per-language overrides keyed by canonical
/// language name, plus the global cross-language scan filter.
type ExtSettings = (BTreeMap<String, Vec<String>>, Vec<String>);

/// Merge the config `[ext]` table and the `--ext` flag into [`ExtSettings`].
///
/// Config entries are applied first, then CLI entries, so a `--ext lang=…`
/// overrides the config's entry for the same language. Each `--ext` value is
/// either `LANG=ext,ext` (a per-language override) or `ext,ext` (added to the
/// global filter). An unknown language name (in either source) is an error.
fn resolve_ext(
    config_ext: Option<BTreeMap<String, Vec<String>>>,
    cli_ext: Option<&[String]>,
) -> Result<ExtSettings, String> {
    let mut per_lang: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if let Some(cfg) = config_ext {
        for (key, list) in cfg {
            let canon = lang::require_canonical(key.trim(), "[ext] config")?;
            per_lang.insert(canon.to_string(), list);
        }
    }
    let mut global: Vec<String> = Vec::new();
    for raw in cli_ext.unwrap_or(&[]) {
        match raw.split_once('=') {
            Some((name, exts)) => {
                let canon = lang::require_canonical(name.trim(), "--ext")?;
                per_lang.insert(canon.to_string(), split_exts(exts));
            }
            None => global.extend(split_exts(raw).into_iter().map(|e| e.to_ascii_lowercase())),
        }
    }
    Ok((per_lang, global))
}

/// Split a comma-separated extension list, trimming blanks and empties.
fn split_exts(s: &str) -> Vec<String> {
    s.split(',')
        .map(|e| e.trim().to_string())
        .filter(|e| !e.is_empty())
        .collect()
}

/// Read a file and analyze it with the language matching its extension,
/// reporting (but not failing on) read errors. A file whose extension no active
/// language claims is skipped silently (it was only collected via `--ext`).
///
/// With `want_sig`, also produce the file's cache signature, hashed from the
/// bytes already in memory. The mtime is stat'ed *before* the read: if the
/// file changes in between, the stored mtime undershoots the analyzed content,
/// and the next run's hash check catches it — the unsafe direction (a fresher
/// mtime masking older content) can't happen.
fn read_and_analyze(
    dispatch: &HashMap<String, &'static lang::Language>,
    path: &Path,
    want_sig: bool,
) -> Option<(FileReport, Option<cache::Sig>)> {
    let language = lang_for(dispatch, path)?;
    let mtime = if want_sig {
        cache::mtime_ns(path)
    } else {
        None
    };
    match std::fs::read_to_string(path) {
        Ok(src) => {
            let sig = mtime.map(|m| cache::sig_for(src.as_bytes(), m));
            Some(((language.analyze)(path, &src), sig))
        }
        Err(e) => {
            eprintln!("cccc: cannot read {}: {e}", path.display());
            None
        }
    }
}

/// The active language claiming `path`'s extension, if any does.
fn lang_for(
    dispatch: &HashMap<String, &'static lang::Language>,
    path: &Path,
) -> Option<&'static lang::Language> {
    path.extension()
        .and_then(|e| e.to_str())
        .and_then(|e| dispatch.get(&e.to_ascii_lowercase()))
        .copied()
}

/// The cache hit for `path` — or `path` itself, as a miss to analyze.
fn check_cached<'a>(
    cache: &cache::Cache,
    dispatch: &HashMap<String, &'static lang::Language>,
    path: &'a std::path::PathBuf,
    git: Option<&cache::LazyGitIndex>,
) -> Result<cache::Hit, &'a std::path::PathBuf> {
    match lang_for(dispatch, path).and_then(|l| cache.lookup(path, l.name, git)) {
        Some(hit) => Ok(hit),
        None => Err(path),
    }
}

/// True if any function (at any depth) exceeds either threshold.
fn exceeds(fns: &[FunctionReport], max_cog: Option<u32>, max_cyc: Option<u32>) -> bool {
    fns.iter()
        .any(|f| over_limit(f, max_cog, max_cyc) || exceeds(&f.children, max_cog, max_cyc))
}

/// True if `f` itself (not counting its children) exceeds either threshold.
fn over_limit(f: &FunctionReport, max_cog: Option<u32>, max_cyc: Option<u32>) -> bool {
    max_cog.is_some_and(|m| f.cognitive > m) || max_cyc.is_some_and(|m| f.cyclomatic > m)
}

/// Keep functions that satisfy `keep`, or that have a kept descendant (so the
/// tree still shows where a nested function lives).
fn filter_tree(
    fns: Vec<FunctionReport>,
    keep: &impl Fn(&FunctionReport) -> bool,
) -> Vec<FunctionReport> {
    fns.into_iter()
        .filter_map(|mut f| {
            f.children = filter_tree(std::mem::take(&mut f.children), keep);
            (keep(&f) || !f.children.is_empty()).then_some(f)
        })
        .collect()
}
