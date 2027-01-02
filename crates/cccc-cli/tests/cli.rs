//! End-to-end tests for the unified `cccc` binary: generic CLI behaviour shared
//! by every language (exercised through the ECMAScript fixture), plus the
//! multi-language dispatch, `--lang` filtering, and `cccc.toml` config features.

use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt;

fn json(args: &[&str]) -> serde_json::Value {
    let out = Command::cargo_bin("cccc")
        .unwrap()
        .args(args)
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    serde_json::from_str(&stdout).expect("valid JSON")
}

// ----- generic CLI behaviour (via the ECMAScript fixture) --------------------

#[test]
fn version_reports_binary_name() {
    Command::cargo_bin("cccc")
        .unwrap()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicates::str::starts_with("cccc "));
}

#[test]
fn help_ends_with_examples_and_exit_codes() {
    for flag in ["-h", "--help"] {
        let out = Command::cargo_bin("cccc").unwrap().arg(flag).assert();
        let help = String::from_utf8(out.success().get_output().stdout.clone()).unwrap();
        let (_, end) = help.split_once("\nExamples:\n").unwrap();
        assert!(end.contains("\nExit codes:\n"));

        // The examples run as they are, on a function of cognitive complexity 21.
        let examples: Vec<_> = end.lines().filter(|l| l.starts_with("    cccc ")).collect();
        assert_eq!(examples.len(), 2);
        for (example, code) in examples.iter().zip([0, 1]) {
            let args = example.trim().strip_prefix("cccc ").unwrap();
            let dir = std::env::temp_dir().join("cccc_help_examples_cli_test");
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("src")).unwrap();
            let nested = format!("{}{}", "if (x) { ".repeat(6), "}".repeat(6));
            let code_over_15 = format!("function f(x) {{ {nested} }}\n");
            std::fs::write(dir.join("src").join("a.js"), code_over_15).unwrap();
            Command::cargo_bin("cccc")
                .unwrap()
                .current_dir(&dir)
                .args(args.split(' '))
                .assert()
                .code(code);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

#[test]
fn nonexistent_path_is_an_error() {
    Command::cargo_bin("cccc")
        .unwrap()
        .arg("/no/such/path-xyz")
        .assert()
        .failure()
        .code(2);
}

#[test]
fn existing_dir_with_no_matches_is_ok() {
    let dir = std::env::temp_dir().join("cccc_empty_match_test");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("readme.md"), "# not analyzed").unwrap();
    Command::cargo_bin("cccc")
        .unwrap()
        .arg(&dir)
        .assert()
        .success();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn outputs_json_by_default() {
    let v = json(&["tests/fixtures/sample.ts"]);
    let file = &v["files"][0];
    assert_eq!(file["path"], "tests/fixtures/sample.ts");
    let funcs = file["functions"].as_array().unwrap();
    let sop = funcs.iter().find(|f| f["name"] == "sumOfPrimes").unwrap();
    assert_eq!(sop["cognitive"], 7);
    assert_eq!(sop["cyclomatic"], 4);
}

#[test]
fn jobs_option_produces_same_output() {
    let single = Command::cargo_bin("cccc")
        .unwrap()
        .args(["--jobs", "1", "tests/fixtures/sample.ts"])
        .assert()
        .success();
    let many = Command::cargo_bin("cccc")
        .unwrap()
        .args(["-j", "4", "tests/fixtures/sample.ts"])
        .assert()
        .success();
    assert_eq!(
        single.get_output().stdout,
        many.get_output().stdout,
        "output must not depend on --jobs"
    );
}

#[test]
fn jobs_zero_is_rejected() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--jobs", "0", "tests/fixtures/sample.ts"])
        .assert()
        .failure();
}

#[test]
fn includes_project_summary() {
    let v = json(&["tests/fixtures/sample.ts"]);
    let s = &v["summary"];
    assert_eq!(s["file_count"], 1);
    // sample.ts has sumOfPrimes, getWords, classify.
    assert_eq!(s["function_count"], 3);
    assert_eq!(s["cognitive"]["sum"], 10);
    assert_eq!(s["cognitive"]["max"], 7);
    assert!(s["cognitive"]["median"].is_number());
    assert!(s["cyclomatic"]["p95"].is_number());
}

#[test]
fn top_cognitive_returns_flat_ranking() {
    let v = json(&["--top-cognitive", "2", "tests/fixtures/sample.ts"]);
    assert!(v.get("files").is_none(), "top mode must not emit files");
    assert_eq!(v["metric"], "cognitive");
    let top = v["top"].as_array().unwrap();
    assert_eq!(top.len(), 2);
    assert_eq!(top[0]["name"], "sumOfPrimes");
    assert_eq!(top[0]["cognitive"], 7);
    assert_eq!(top[0]["path"], "tests/fixtures/sample.ts");
    assert_eq!(top[1]["name"], "classify");
    assert_eq!(v["summary"]["function_count"], 3);
}

#[test]
fn top_cyclomatic_orders_by_cyclomatic() {
    let v = json(&["--top-cyclomatic", "1", "tests/fixtures/sample.ts"]);
    assert_eq!(v["metric"], "cyclomatic");
    assert_eq!(v["top"][0]["name"], "sumOfPrimes");
    assert_eq!(v["top"][0]["cyclomatic"], 4);
}

#[test]
fn top_flags_are_mutually_exclusive() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args([
            "--top-cognitive",
            "1",
            "--top-cyclomatic",
            "1",
            "tests/fixtures/sample.ts",
        ])
        .assert()
        .failure();
}

#[test]
fn exclude_glob_drops_matching_files() {
    let dir = std::env::temp_dir().join("cccc_exclude_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/app.ts"), "function a() { return 1; }").unwrap();
    std::fs::write(dir.join("src/app.test.ts"), "function b() { return 2; }").unwrap();

    let out = Command::cargo_bin("cccc")
        .unwrap()
        .args(["--exclude", "*.test.ts"])
        .arg(&dir)
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "the *.test.ts file must be excluded");
    assert!(files[0]["path"].as_str().unwrap().ends_with("app.ts"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exclude_glob_prunes_a_directory_subtree() {
    let dir = std::env::temp_dir().join("cccc_exclude_dir_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("dist/nested")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/app.ts"), "function a() { return 1; }").unwrap();
    std::fs::write(dir.join("dist/bundle.ts"), "function b() { return 2; }").unwrap();
    std::fs::write(dir.join("dist/nested/x.ts"), "function c() { return 3; }").unwrap();

    let out = Command::cargo_bin("cccc")
        .unwrap()
        .args(["--exclude", "dist/**"])
        .arg(&dir)
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "everything under dist/ must be excluded");
    assert!(files[0]["path"].as_str().unwrap().ends_with("app.ts"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn report_files_are_sorted_by_path_despite_parallel_walk() {
    let dir = std::env::temp_dir().join("cccc_sorted_output_test");
    let _ = std::fs::remove_dir_all(&dir);
    // Enough files spread over subdirectories that an unsorted parallel walk
    // would almost surely surface out of order.
    for sub in ["a", "b", "c", "d", "e"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
        for name in ["m.ts", "n.ts", "o.ts", "p.ts"] {
            std::fs::write(dir.join(sub).join(name), "function f() { return 1; }").unwrap();
        }
    }

    let out = Command::cargo_bin("cccc")
        .unwrap()
        .arg(&dir)
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    let paths: Vec<&str> = v["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths.len(), 20);
    let mut sorted = paths.clone();
    sorted.sort_unstable();
    assert_eq!(paths, sorted, "files must be ordered by path");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exclude_applies_to_explicit_file_argument() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--exclude", "*.ts", "tests/fixtures/sample.ts"])
        .assert()
        .success()
        .stderr(predicates::str::contains("no matching files"));
}

#[test]
fn invalid_exclude_pattern_is_an_error() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--exclude", "a[b", "tests/fixtures/sample.ts"])
        .assert()
        .failure()
        .code(2);
}

#[test]
fn max_cognitive_threshold_fails() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--max-cognitive", "5", "tests/fixtures/sample.ts"])
        .assert()
        .failure()
        .code(1);
}

#[test]
fn max_cognitive_threshold_passes_when_under() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--max-cognitive", "100", "tests/fixtures/sample.ts"])
        .assert()
        .success();
}

#[test]
fn table_output_renders() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--format", "table", "tests/fixtures/sample.ts"])
        .assert()
        .success()
        .stdout(predicates::str::contains("sumOfPrimes"))
        .stdout(predicates::str::contains("file total"))
        .stdout(predicates::str::contains("summary"));
}

/// Two files: `hot.ts` has a function with cognitive 3, `cold.ts` only trivial ones.
fn write_hot_and_cold(dir_name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(dir_name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("hot.ts"),
        "function hot(a, b) {\n  if (a) {\n    if (b) {\n      return 1;\n    }\n  }\n  return 0;\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("cold.ts"), "function cold() {\n  return 0;\n}\n").unwrap();
    dir
}

#[test]
fn table_min_skips_files_with_no_remaining_functions() {
    let dir = write_hot_and_cold("cccc_table_min_skip_test");
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--format", "table", "--min", "3"])
        .arg(&dir)
        .assert()
        .success()
        .stdout(predicates::str::contains("hot.ts"))
        .stdout(predicates::str::contains("cold.ts").not())
        .stdout(predicates::str::contains("(no functions)").not())
        // The summary still counts every analyzed file.
        .stdout(predicates::str::contains("summary (2 files"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn table_without_min_still_lists_every_file() {
    let dir = write_hot_and_cold("cccc_table_no_min_test");
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--format", "table"])
        .arg(&dir)
        .assert()
        .success()
        .stdout(predicates::str::contains("hot.ts"))
        .stdout(predicates::str::contains("cold.ts"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn json_min_keeps_files_with_no_remaining_functions() {
    let dir = write_hot_and_cold("cccc_json_min_keep_test");
    let v = json(&["--min", "3", dir.to_str().unwrap()]);
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    let cold = files
        .iter()
        .find(|f| f["path"].as_str().unwrap().ends_with("cold.ts"))
        .unwrap();
    assert!(cold["functions"].as_array().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

// ----- parse-error reporting --------------------------------------------------

/// Create `broken.py` (one valid function, one syntax error) in a fresh temp
/// dir. Python goes through tree-sitter, which recovers from the error, so the
/// valid function is still measured and the error is reported alongside.
fn write_broken_py(dir_name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(dir_name);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("broken.py");
    std::fs::write(
        &path,
        "def ok(a):\n    if a:\n        return 1\n    return 0\n\ndef broken(:\n    pass\n",
    )
    .unwrap();
    (dir, path)
}

#[test]
fn json_summary_counts_parse_errors() {
    let (dir, path) = write_broken_py("cccc_parse_error_json_test");
    let v = json(&[path.to_str().unwrap()]);
    let s = &v["summary"];
    assert!(s["parse_error_count"].as_u64().unwrap() >= 1);
    assert_eq!(s["parse_error_file_count"], 1);
    let error_files = s["parse_error_files"].as_array().unwrap();
    assert_eq!(error_files.len(), 1);
    assert!(error_files[0].as_str().unwrap().ends_with("broken.py"));
    let file = &v["files"][0];
    assert!(!file["parse_errors"].as_array().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn json_summary_reports_zero_parse_errors_for_clean_input() {
    let v = json(&["tests/fixtures/sample.ts"]);
    assert_eq!(v["summary"]["parse_error_count"], 0);
    assert_eq!(v["summary"]["parse_error_file_count"], 0);
    assert!(v["summary"].get("parse_error_files").is_none());
}

#[test]
fn table_mode_warns_about_parse_errors_on_stderr() {
    let (dir, path) = write_broken_py("cccc_parse_error_table_test");
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--format", "table", path.to_str().unwrap()])
        .assert()
        .success()
        .stderr(predicates::str::contains("cccc: warning:"))
        .stderr(predicates::str::contains("parse error"))
        .stderr(predicates::str::contains("broken.py"))
        .stdout(predicates::str::contains("parse errors:"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn json_mode_reports_parse_errors_in_output_not_stderr() {
    let (dir, path) = write_broken_py("cccc_parse_error_json_stderr_test");
    Command::cargo_bin("cccc")
        .unwrap()
        .arg(path.to_str().unwrap())
        .assert()
        .success()
        .stderr(predicates::str::is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

// ----- multi-language dispatch & --lang -------------------------------------

/// Kotlin's entry in a comma-separated `--lang`/`--exclude-lang` list: it is only
/// compiled in with the (default) `kotlin` feature, and naming an unknown
/// language is an error.
const KOTLIN: &str = if cfg!(feature = "kotlin") {
    ",kotlin"
} else {
    ""
};

/// Raku's entry in such a list: it is only compiled in with the (default)
/// `raku` feature.
const RAKU: &str = if cfg!(feature = "raku") { ",raku" } else { "" };

#[test]
fn analyzes_all_languages_in_one_run() {
    // The fixtures dir holds one file per language; a single run dispatches each
    // by extension and reports them all together.
    let v = json(&["tests/fixtures"]);
    let expected_files =
        21 + usize::from(cfg!(feature = "kotlin")) + usize::from(cfg!(feature = "raku"));
    assert_eq!(v["summary"]["file_count"], expected_files);
    let paths: Vec<String> = v["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect();
    let mut samples = vec![
        "sample.ts",
        "sample.rs",
        "sample.go",
        "sample.php",
        "sample.rb",
        "sample.scm",
        "sample.lisp",
        "sample.el",
        "sample.clj",
        "sample.py",
        "sample.zig",
        "sample.c",
        "sample.cpp",
        "sample.pl",
        "sample.swift",
        "sample.java",
        "sample.dart",
        "sample.scala",
        "sample.cs",
        "sample.vb",
        "sample.sh",
    ];
    if cfg!(feature = "kotlin") {
        samples.push("sample.kt");
    }
    if cfg!(feature = "raku") {
        samples.push("sample.raku");
    }
    for ext in samples {
        assert!(paths.iter().any(|p| p.ends_with(ext)), "missing {ext}");
    }
}

#[test]
fn lang_filter_restricts_to_selected_languages() {
    let v = json(&["--lang", "go", "tests/fixtures"]);
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "only the Go file should be analyzed");
    assert!(files[0]["path"].as_str().unwrap().ends_with("sample.go"));
}

#[test]
fn lang_filter_accepts_aliases_and_multiple() {
    let v = json(&["--lang", "rs,typescript", "tests/fixtures"]);
    assert_eq!(v["summary"]["file_count"], 2);
}

#[test]
fn unknown_lang_is_an_error() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--lang", "cobol", "tests/fixtures"])
        .assert()
        .failure()
        .code(2)
        .stderr(predicates::str::contains("unknown language"));
}

#[test]
fn exclude_lang_drops_a_language() {
    // Excluding every language except ES and Rust leaves the .ts and .rs fixtures.
    let excluded = format!(
        "go,php,ruby,scheme,commonlisp,emacslisp,clojure{KOTLIN},python,perl,zig,c,cpp,swift,java,dart,scala,csharp,vbnet,shell{RAKU}"
    );
    let v = json(&["--exclude-lang", &excluded, "tests/fixtures"]);
    let mut exts: Vec<String> = v["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            f["path"]
                .as_str()
                .unwrap()
                .rsplit('.')
                .next()
                .unwrap()
                .to_string()
        })
        .collect();
    exts.sort();
    assert_eq!(exts, vec!["rs", "ts"]);
}

#[test]
fn exclude_lang_combines_with_lang() {
    // Start from {es, go, rust}, then drop go → {es, rust}.
    let v = json(&[
        "--lang",
        "es,go,rust",
        "--exclude-lang",
        "go",
        "tests/fixtures",
    ]);
    assert_eq!(v["summary"]["file_count"], 2);
    let has_go = v["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"].as_str().unwrap().ends_with(".go"));
    assert!(!has_go, "Go must be excluded");
}

#[test]
fn excluding_every_language_is_an_error() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args([
            "--exclude-lang",
            &format!(
                "es,rust,go,php,ruby,scheme,commonlisp,emacslisp,clojure{KOTLIN},python,perl,zig,c,cpp,swift,java,dart,scala,csharp,vbnet,shell{RAKU}"
            ),
            "tests/fixtures",
        ])
        .assert()
        .failure()
        .code(2)
        .stderr(predicates::str::contains("no languages selected"));
}

#[test]
fn unknown_exclude_lang_is_an_error() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--exclude-lang", "cobol", "tests/fixtures"])
        .assert()
        .failure()
        .code(2)
        .stderr(predicates::str::contains("unknown language"));
}

// ----- cccc.toml config ------------------------------------------------------

/// Create a temp project dir containing `cccc.toml` and a high-complexity
/// `sample.ts` (sumOfPrimes, cognitive 6).
fn config_project(name: &str, toml: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("cccc.toml"), toml).unwrap();
    std::fs::write(
        dir.join("sample.ts"),
        "function sumOfPrimes(max) {\n  for (let i = 2; i <= max; ++i) {\n    for (let j = 2; j < i; ++j) {\n      if (i % j === 0) { return i; }\n    }\n  }\n  return 0;\n}\n",
    )
    .unwrap();
    dir
}

#[test]
fn config_is_discovered_by_walking_up_from_cwd() {
    let dir = config_project("cccc_cfg_discover", "max-cognitive = 5\n");
    // Running from inside the project picks up cccc.toml; the threshold fails.
    Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .arg("sample.ts")
        .assert()
        .failure()
        .code(1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_flag_overrides_config() {
    let dir = config_project("cccc_cfg_override", "max-cognitive = 5\n");
    // The CLI flag wins over the config's stricter threshold.
    Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .args(["--max-cognitive", "100", "sample.ts"])
        .assert()
        .success();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_config_ignores_discovered_file() {
    let dir = config_project("cccc_cfg_no_config", "max-cognitive = 5\n");
    Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .args(["--no-config", "sample.ts"])
        .assert()
        .success();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn explicit_config_path_is_loaded() {
    let dir = config_project("cccc_cfg_explicit", "max-cognitive = 5\n");
    let cfg = dir.join("cccc.toml");
    // Run from elsewhere (the crate dir) but point --config at the file: it
    // applies, so the strict threshold fails.
    Command::cargo_bin("cccc")
        .unwrap()
        .arg("--config")
        .arg(&cfg)
        .arg(dir.join("sample.ts"))
        .assert()
        .failure()
        .code(1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_explicit_config_is_an_error() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--config", "/no/such/cccc.toml", "tests/fixtures/sample.ts"])
        .assert()
        .failure()
        .code(2);
}

#[test]
fn invalid_config_is_an_error() {
    let dir = config_project("cccc_cfg_invalid", "totally = not valid =\n");
    Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .arg("sample.ts")
        .assert()
        .failure()
        .code(2);
    let _ = std::fs::remove_dir_all(&dir);
}

// ----- per-language [ext] config --------------------------------------------

#[test]
fn per_language_ext_override_restricts_extensions() {
    // Restricting ES to `.ts` means a sibling `.js` file is no longer analyzed.
    let dir = std::env::temp_dir().join("cccc_cfg_ext_restrict");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("cccc.toml"), "[ext]\nes = [\"ts\"]\n").unwrap();
    std::fs::write(dir.join("a.ts"), "function a() { return 1; }").unwrap();
    std::fs::write(dir.join("b.js"), "function b() { return 2; }").unwrap();

    let out = Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .arg(".")
        .assert()
        .success();
    let v: serde_json::Value =
        serde_json::from_slice(&out.get_output().stdout).expect("valid JSON");
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "only the .ts file should be analyzed");
    assert!(files[0]["path"].as_str().unwrap().ends_with("a.ts"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn per_language_ext_override_routes_custom_extension() {
    // A custom extension assigned to ES is parsed by the ES front-end.
    let dir = std::env::temp_dir().join("cccc_cfg_ext_custom");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("cccc.toml"), "[ext]\nes = [\"ts\", \"myts\"]\n").unwrap();
    std::fs::write(dir.join("c.myts"), "const f = (a, b) => (a && b ? 1 : 0);").unwrap();

    let out = Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .arg(".")
        .assert()
        .success();
    let v: serde_json::Value =
        serde_json::from_slice(&out.get_output().stdout).expect("valid JSON");
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "the .myts file should be routed to ES");
    assert!(files[0]["path"].as_str().unwrap().ends_with("c.myts"));
    // `a && b ? .. : ..` scores cognitive 2 (ternary + &&) — proof ES parsed it.
    assert_eq!(files[0]["cognitive"], 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unknown_language_in_ext_config_is_an_error() {
    let dir = std::env::temp_dir().join("cccc_cfg_ext_unknown");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("cccc.toml"), "[ext]\ncobol = [\"cbl\"]\n").unwrap();
    std::fs::write(dir.join("a.ts"), "function a() { return 1; }").unwrap();

    Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .arg(".")
        .assert()
        .failure()
        .code(2)
        .stderr(predicates::str::contains("unknown language"));
    let _ = std::fs::remove_dir_all(&dir);
}

// ----- per-language --ext CLI flag ------------------------------------------

/// A temp dir with `a.ts`, `a.tsx`, and `b.js` (all analyzable as ECMAScript).
fn es_ext_project(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.ts"), "function a() { return 1; }").unwrap();
    std::fs::write(dir.join("a.tsx"), "function b() { return 2; }").unwrap();
    std::fs::write(dir.join("b.js"), "function c() { return 3; }").unwrap();
    dir
}

fn analyzed_names(v: &serde_json::Value) -> Vec<String> {
    v["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            std::path::Path::new(f["path"].as_str().unwrap())
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[test]
fn cli_per_language_ext_restricts_extensions() {
    let dir = es_ext_project("cccc_cli_ext_restrict");
    let out = Command::cargo_bin("cccc")
        .unwrap()
        .args(["--ext", "es=ts"])
        .arg(&dir)
        .assert()
        .success();
    let v: serde_json::Value =
        serde_json::from_slice(&out.get_output().stdout).expect("valid JSON");
    assert_eq!(analyzed_names(&v), vec!["a.ts"], "only .ts analyzed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_per_language_ext_accepts_alias_and_list() {
    let dir = es_ext_project("cccc_cli_ext_alias");
    let out = Command::cargo_bin("cccc")
        .unwrap()
        .args(["--ext", "typescript=ts,tsx"])
        .arg(&dir)
        .assert()
        .success();
    let v: serde_json::Value =
        serde_json::from_slice(&out.get_output().stdout).expect("valid JSON");
    let mut names = analyzed_names(&v);
    names.sort();
    assert_eq!(names, vec!["a.ts", "a.tsx"], ".js excluded, .ts/.tsx kept");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_global_ext_still_filters_across_languages() {
    // The bare (no `=`) form is the original global filter.
    let v = json(&["--ext", "ts", "tests/fixtures"]);
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert!(files[0]["path"].as_str().unwrap().ends_with("sample.ts"));
}

#[test]
fn cli_ext_overrides_config_ext() {
    // Config says es = [ts, tsx]; the CLI narrows es to ts only — CLI wins.
    let dir = es_ext_project("cccc_cli_ext_over_config");
    std::fs::write(dir.join("cccc.toml"), "[ext]\nes = [\"ts\", \"tsx\"]\n").unwrap();
    let out = Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .args(["--ext", "es=ts", "."])
        .assert()
        .success();
    let v: serde_json::Value =
        serde_json::from_slice(&out.get_output().stdout).expect("valid JSON");
    assert_eq!(
        analyzed_names(&v),
        vec!["a.ts"],
        "CLI override wins over config"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_unknown_language_in_ext_is_an_error() {
    Command::cargo_bin("cccc")
        .unwrap()
        .args(["--ext", "cobol=cbl", "tests/fixtures/sample.ts"])
        .assert()
        .failure()
        .code(2)
        .stderr(predicates::str::contains("unknown language"));
}

// ----- results cache ---------------------------------------------------------

#[test]
fn cache_reuses_unchanged_files_and_reanalyzes_edits() {
    let dir = std::env::temp_dir().join("cccc_cache_cli_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("sample.ts");
    std::fs::copy("tests/fixtures/sample.ts", &src).unwrap();
    let cache = dir.join("cache.bin");

    let run = || {
        let out = Command::cargo_bin("cccc")
            .unwrap()
            .args(["--no-config", "--cache-file"])
            .arg(&cache)
            .arg(&dir)
            .assert()
            .success();
        String::from_utf8(out.get_output().stdout.clone()).unwrap()
    };

    let cold = run();
    assert!(cache.is_file(), "cache file is created");
    let warm = run();
    assert_eq!(cold, warm, "an all-hit run must not change the output");

    // Editing the file must invalidate its entry.
    let orig = std::fs::read_to_string(&src).unwrap();
    std::fs::write(
        &src,
        format!("{orig}\nfunction extraFn(x: number) {{ return x ? 1 : 2; }}\n"),
    )
    .unwrap();
    let edited = run();
    assert!(edited.contains("extraFn"), "changed file is re-analyzed");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cache_prunes_deleted_files() {
    let dir = std::env::temp_dir().join("cccc_cache_delete_cli_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("keep.ts"), "function keep() { return 1; }").unwrap();
    std::fs::write(dir.join("gone.ts"), "function gone() { return 2; }").unwrap();
    let cache = dir.join("cache.bin");

    let run = || {
        let out = Command::cargo_bin("cccc")
            .unwrap()
            .args(["--no-config", "--cache-file"])
            .arg(&cache)
            .arg(&dir)
            .assert()
            .success();
        let v: serde_json::Value =
            serde_json::from_slice(&out.get_output().stdout).expect("valid JSON");
        analyzed_names(&v)
    };

    let mut cold = run();
    cold.sort();
    assert_eq!(cold, vec!["gone.ts", "keep.ts"]);

    // Delete one file; nothing else changes, so every surviving file is a
    // cache hit — the deleted file must vanish from the output anyway.
    std::fs::remove_file(dir.join("gone.ts")).unwrap();
    assert_eq!(run(), vec!["keep.ts"], "deleted file must not resurface");

    // And its stale entry must be pruned from the cache file, not left behind
    // by the "all hits, skip the write" fast path. (Cached paths are stored as
    // plain strings, so a byte search is a valid containment check.)
    let bytes = std::fs::read(&cache).unwrap();
    let needle = b"gone.ts";
    let contains = bytes.windows(needle.len()).any(|w| w == needle);
    assert!(!contains, "cache must no longer reference the deleted file");

    let _ = std::fs::remove_dir_all(&dir);
}

/// One cache file serves runs from every directory of a project, where the same
/// relative path names different files.
#[test]
fn cache_tells_same_named_files_apart_across_directories() {
    let dir = std::env::temp_dir().join("cccc_cache_cwd_cli_test");
    let _ = std::fs::remove_dir_all(&dir);
    let mtime = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    // Same size and mtime, so only the path can tell the two files apart.
    for (sub, body) in [("a", "if (x) { }"), ("b", "/* none */")] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
        let src = dir.join(sub).join("x.js");
        std::fs::write(&src, format!("function f(x) {{ {body} }}\n")).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&src)
            .unwrap()
            .set_modified(mtime)
            .unwrap();
    }
    std::fs::write(
        dir.join("cccc.toml"),
        "cache = true\nformat = \"simple\"\nlanguages = [\"es\"]\n",
    )
    .unwrap();

    let run = |cwd: &str, path: &str| {
        let out = Command::cargo_bin("cccc")
            .unwrap()
            .current_dir(dir.join(cwd))
            .arg(path)
            .assert()
            .success();
        String::from_utf8(out.get_output().stdout.clone()).unwrap()
    };

    let simple = "f (function) cognitive 1, cyclomatic 2\n";
    assert_eq!(run("a", "x.js"), format!("x.js:1: {simple}"));
    assert_eq!(
        run("b", "x.js"),
        "x.js:1: f (function) cognitive 0, cyclomatic 1\n",
        "b/x.js must not get the score of a/x.js"
    );

    assert_eq!(run("", "a/x.js"), format!("a/x.js:1: {simple}"));
    assert_eq!(run("b", "../a/x.js"), format!("../a/x.js:1: {simple}"));

    // An absolute path names the same file everywhere, so it still hits (an
    // all-hit run does not rewrite the cache).
    let file = dir.join("a").join("x.js");
    let file = file.to_str().unwrap();
    run("a", file);
    let written = std::fs::read(dir.join(".cccc.cache")).unwrap();
    assert_eq!(run("b", file), format!("{file}:1: {simple}"));
    assert_eq!(std::fs::read(dir.join(".cccc.cache")).unwrap(), written);

    // The entries of another directory do not stay behind in the file.
    let size = || std::fs::metadata(dir.join(".cccc.cache")).unwrap().len();
    let absolute_only = size();
    Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(dir.join("a"))
        .args(["../b/x.js", file])
        .assert()
        .success();
    assert!(size() > absolute_only);
    run("b", file);
    assert_eq!(size(), absolute_only);

    let _ = std::fs::remove_dir_all(&dir);
}

/// A CI checkout may land in another directory each time.
#[test]
fn cache_survives_moving_the_project() {
    let dir = std::env::temp_dir().join("cccc_cache_move_cli_test");
    let _ = std::fs::remove_dir_all(&dir);
    for cache in ["cache.bin", ".cache/c.bin", "../cache.bin"] {
        let (old, new) = (dir.join("1/proj"), dir.join("2/proj"));
        for d in ["1/proj/src", "1/proj/.cache", "2"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        std::fs::copy("tests/fixtures/sample.ts", old.join("src/sample.ts")).unwrap();
        let run = |cwd: &std::path::Path| {
            Command::cargo_bin("cccc")
                .unwrap()
                .current_dir(cwd.join("src"))
                .args(["--no-config", "--cache-file"])
                .arg(format!("../{cache}"))
                .arg("sample.ts")
                .assert()
                .success();
            std::fs::read(cwd.join(cache)).unwrap()
        };
        let written = run(&old);
        std::fs::remove_dir_all(dir.join("2")).unwrap();
        std::fs::rename(dir.join("1"), dir.join("2")).unwrap();
        // Other content of the same size and mtime: analyzing the file again
        // would change the cache, a hit leaves it as it is.
        let src = new.join("src/sample.ts");
        let mtime = std::fs::metadata(&src).unwrap().modified().unwrap();
        let len = std::fs::metadata(&src).unwrap().len() as usize;
        std::fs::write(&src, " ".repeat(len)).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&src)
            .unwrap()
            .set_modified(mtime)
            .unwrap();
        assert!(run(&new) == written, "{cache}: must hit after the move");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn cache_survives_mtime_only_changes() {
    let dir = std::env::temp_dir().join("cccc_cache_touch_cli_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("sample.ts");
    std::fs::copy("tests/fixtures/sample.ts", &src).unwrap();
    let cache = dir.join("cache.bin");

    let run = || {
        let out = Command::cargo_bin("cccc")
            .unwrap()
            .args(["--no-config", "--cache-file"])
            .arg(&cache)
            .arg(&dir)
            .assert()
            .success();
        String::from_utf8(out.get_output().stdout.clone()).unwrap()
    };
    // Same bytes, new mtime — what a fresh checkout does to every file in CI.
    let touch = |offset: u64| {
        std::fs::File::options()
            .write(true)
            .open(&src)
            .unwrap()
            .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(offset))
            .unwrap();
    };

    let cold = run();
    touch(10);
    assert_eq!(run(), cold, "an mtime-only change must still hit");

    // That hit went through the content hash; the run must persist the
    // refreshed mtime so the next run is back to stat-only validation…
    let rewritten = std::fs::read(&cache).unwrap();
    let stable = run();
    assert_eq!(stable, cold);
    // …and an untouched all-hit run must take the skip-the-write fast path.
    assert_eq!(
        std::fs::read(&cache).unwrap(),
        rewritten,
        "an all-stat-hit run must not rewrite the cache"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cache_git_index_skips_revalidation() {
    let dir = std::env::temp_dir().join("cccc_cache_git_cli_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // git resolves symlinks in --show-toplevel (macOS /tmp); agree with it.
    let dir = dir.canonicalize().unwrap();
    let src = dir.join("sample.ts");
    std::fs::copy("tests/fixtures/sample.ts", &src).unwrap();
    let git = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        );
    };
    git(&["init", "-q"]);
    git(&["add", "sample.ts"]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
        "commit",
        "-q",
        "-m",
        "x",
    ]);
    let cache = dir.join("cache.bin");

    let run = || {
        let out = Command::cargo_bin("cccc")
            .unwrap()
            .args(["--no-config", "--cache-file"])
            .arg(&cache)
            .arg(&dir)
            .assert()
            .success();
        String::from_utf8(out.get_output().stdout.clone()).unwrap()
    };

    let cold = run();
    // Same bytes, new mtime — a fresh checkout. With a clean git index the
    // entry is validated off the index's blob SHA (no re-read), the fresh
    // mtime is persisted, and the following run is back to pure stat hits.
    std::fs::File::options()
        .write(true)
        .open(&src)
        .unwrap()
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(10))
        .unwrap();
    assert_eq!(run(), cold, "a git-vouched file must still hit");
    let converged = std::fs::read(&cache).unwrap();
    assert_eq!(run(), cold);
    assert_eq!(
        std::fs::read(&cache).unwrap(),
        converged,
        "once the mtime is persisted, an all-stat-hit run must not rewrite"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// End-to-end pin of the git-index path: after an mtime-only change, the run
/// must produce the cold output even when the source file is unreadable.
/// Neither the content-hash fallback nor re-analysis can open the file, so a
/// successful, identical run proves the entry was validated off git's blob
/// SHA alone — i.e. cccc's own blob-SHA computation agrees with git's.
#[cfg(unix)]
#[test]
fn cache_git_index_validates_unreadable_file() {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join("cccc_cache_git_unreadable_cli_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // git resolves symlinks in --show-toplevel (macOS /tmp); agree with it.
    let dir = dir.canonicalize().unwrap();
    let src = dir.join("sample.ts");
    std::fs::copy("tests/fixtures/sample.ts", &src).unwrap();
    let git = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        );
    };
    git(&["init", "-q"]);
    // Making the file unreadable below bumps its ctime, and git compares
    // ctime at one-second granularity: a chmod landing in a later second
    // than the index refresh would make `git status` re-read the file, fail,
    // and report it dirty. Only mode changes are in play here, so ignore ctime.
    git(&["config", "core.trustctime", "false"]);
    git(&["add", "sample.ts"]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
        "commit",
        "-q",
        "-m",
        "x",
    ]);
    let cache = dir.join("cache.bin");

    let run = || {
        let out = Command::cargo_bin("cccc")
            .unwrap()
            .args(["--no-config", "--cache-file"])
            .arg(&cache)
            .arg(&dir)
            .assert()
            .success();
        String::from_utf8(out.get_output().stdout.clone()).unwrap()
    };

    let cold = run();
    // The CI shape: mtime moved (into the past — a future mtime trips git's
    // racy-clean re-read), content untouched, index stat-clean.
    std::fs::File::options()
        .write(true)
        .open(&src)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600))
        .unwrap();
    git(&["update-index", "--refresh"]);
    let perms = std::fs::metadata(&src).unwrap().permissions();
    std::fs::set_permissions(&src, std::fs::Permissions::from_mode(0o000)).unwrap();

    assert_eq!(
        run(),
        cold,
        "an unreadable, git-clean file must be served from the cache via the index"
    );

    std::fs::set_permissions(&src, perms).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn print_cache_file_reports_the_resolved_path() {
    let dir = std::env::temp_dir().join("cccc_print_cache_file_cli_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("cccc.toml"), "cache = true\n").unwrap();

    // Config-enabled cache: the default file next to the config.
    let out = Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .args(["--print-cache-file"])
        .assert()
        .success();
    let printed = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let printed = printed.trim_end();
    assert!(
        std::path::Path::new(printed).is_absolute() && printed.ends_with("/.cccc.cache"),
        "expected an absolute default path, got {printed:?}"
    );

    // An explicit --cache-file wins.
    let out = Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .args(["--print-cache-file", "--cache-file", "elsewhere.bin"])
        .assert()
        .success();
    let printed = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert_eq!(printed.trim_end(), "elsewhere.bin");

    // Disabled (--no-cache, or no config at all): prints nothing.
    for args in [
        vec!["--print-cache-file", "--no-cache"],
        vec!["--print-cache-file", "--no-config"],
    ] {
        Command::cargo_bin("cccc")
            .unwrap()
            .current_dir(&dir)
            .args(&args)
            .assert()
            .success()
            .stdout(predicates::str::is_empty());
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_cache_flag_disables_config_enabled_cache() {
    let dir = std::env::temp_dir().join("cccc_no_cache_cli_test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy("tests/fixtures/sample.ts", dir.join("sample.ts")).unwrap();
    std::fs::write(dir.join("cccc.toml"), "cache = true\n").unwrap();

    Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .args(["--no-cache", "."])
        .assert()
        .success();
    assert!(
        !dir.join(".cccc.cache").exists(),
        "--no-cache must not write a cache file"
    );

    Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .arg(".")
        .assert()
        .success();
    assert!(
        dir.join(".cccc.cache").is_file(),
        "config-enabled cache defaults to .cccc.cache beside the config"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// ----- JSON formatting -------------------------------------------------------

#[test]
fn default_json_is_compact_and_pretty_expands_it() {
    let compact_out = Command::cargo_bin("cccc")
        .unwrap()
        .arg("tests/fixtures/sample.ts")
        .assert()
        .success();
    let compact = String::from_utf8(compact_out.get_output().stdout.clone()).unwrap();
    assert_eq!(compact.trim_end().lines().count(), 1, "one line of JSON");

    let pretty_out = Command::cargo_bin("cccc")
        .unwrap()
        .args(["--pretty", "tests/fixtures/sample.ts"])
        .assert()
        .success();
    let pretty = String::from_utf8(pretty_out.get_output().stdout.clone()).unwrap();
    assert!(pretty.trim_end().lines().count() > 1, "indented JSON");

    let a: serde_json::Value = serde_json::from_str(&compact).expect("valid JSON");
    let b: serde_json::Value = serde_json::from_str(&pretty).expect("valid JSON");
    assert_eq!(a, b, "--pretty must not change the content");
}

// ----- --format / --violations ----------------------------------------------

/// A temp dir with `a.ts` (`outer`: cognitive 1 / cyclomatic 2, holding the
/// nested arrow `inner`: 3 / 3) and `b.ts` (`cold`: 0 / 1).
fn simple_project(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("a.ts"),
        "function outer(a) {\n  const inner = (b) => {\n    if (b) { if (a) { return 1; } }\n    return 0;\n  };\n  if (a) { return inner(a); }\n  return 0;\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("b.ts"), "function cold() {\n  return 0;\n}\n").unwrap();
    dir
}

fn run_in(dir: &std::path::Path, args: &[&str]) -> assert_cmd::assert::Assert {
    Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(dir)
        .arg("--no-config")
        .args(args)
        .assert()
}

fn stdout_of(a: &assert_cmd::assert::Assert) -> String {
    String::from_utf8(a.get_output().stdout.clone()).unwrap()
}

#[test]
fn simple_lists_every_function_on_one_line() {
    let dir = simple_project("cccc_simple_all");
    run_in(&dir, &["--format", "simple", "."]).success().stdout(
        "./a.ts:1: outer (function) cognitive 1, cyclomatic 2\n\
         ./a.ts:2: inner (arrow) cognitive 3, cyclomatic 3\n\
         ./b.ts:1: cold (function) cognitive 0, cyclomatic 1\n",
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn simple_with_min_prints_only_selected_functions() {
    let dir = simple_project("cccc_simple_min");
    // `outer` is kept in the tree as `inner`'s ancestor but is below --min.
    run_in(&dir, &["--format", "simple", "--min", "3", "."])
        .success()
        .stdout("./a.ts:2: inner (arrow) cognitive 3, cyclomatic 3\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn simple_with_top_prints_the_ranking() {
    let dir = simple_project("cccc_simple_top");
    run_in(&dir, &["--format", "simple", "--top-cognitive", "2", "."])
        .success()
        .stdout(
            "./a.ts:2: inner (arrow) cognitive 3, cyclomatic 3\n\
             ./a.ts:1: outer (function) cognitive 1, cyclomatic 2\n",
        );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn simple_violations_marks_exceeded_metrics() {
    let dir = simple_project("cccc_simple_violations");
    let out = run_in(
        &dir,
        &[
            "--format",
            "simple",
            "--violations",
            "--max-cognitive",
            "0",
            "--max-cyclomatic",
            "2",
            ".",
        ],
    )
    .failure()
    .code(1);
    // Nested functions are flattened in line order; within-limit ones are
    // absent; only the exceeded metric gets `(max N)` (strictly greater).
    assert_eq!(
        stdout_of(&out),
        "./a.ts:1: outer (function) cognitive 1 (max 0), cyclomatic 2\n\
         ./a.ts:2: inner (arrow) cognitive 3 (max 0), cyclomatic 3 (max 2)\n"
    );
    assert_eq!(
        String::from_utf8(out.get_output().stderr.clone()).unwrap(),
        "cccc: 2 functions over the limits in 1 file\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn simple_violations_is_silent_when_clean() {
    let dir = simple_project("cccc_simple_violations_clean");
    run_in(
        &dir,
        &[
            "--format",
            "simple",
            "--violations",
            "--max-cognitive",
            "3",
            ".",
        ],
    )
    .success()
    .stdout("")
    .stderr("");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn json_violations_keeps_offenders_and_drops_clean_files() {
    let dir = simple_project("cccc_json_violations");
    let out = run_in(&dir, &["--violations", "--max-cognitive", "2", "."])
        .failure()
        .code(1);
    let v: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "b.ts has no offender");
    // `outer` stays as the parent of the offending `inner`.
    let outer = &files[0]["functions"][0];
    assert_eq!(outer["name"], "outer");
    assert_eq!(outer["children"][0]["name"], "inner");
    // The summary still covers every function.
    assert_eq!(v["summary"]["function_count"], 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn json_violations_when_clean_is_an_empty_report() {
    let dir = simple_project("cccc_json_violations_clean");
    let out = run_in(&dir, &["--violations", "--max-cognitive", "3", "."]).success();
    let v: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
    assert!(v["files"].as_array().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn table_violations_omits_clean_files() {
    let dir = simple_project("cccc_table_violations");
    let out = run_in(
        &dir,
        &[
            "--format",
            "table",
            "--violations",
            "--max-cognitive",
            "2",
            ".",
        ],
    )
    .failure()
    .code(1);
    let stdout = stdout_of(&out);
    assert!(stdout.contains("inner [arrow]"));
    assert!(!stdout.contains("b.ts"));
    assert!(stdout.contains("summary (2 files"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn violations_requires_a_threshold() {
    let dir = simple_project("cccc_violations_no_limit");
    run_in(&dir, &["--violations", "."])
        .failure()
        .code(2)
        .stderr(predicates::str::contains("--max-cognitive"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn violations_rejects_min_and_top() {
    let dir = simple_project("cccc_violations_conflicts");
    for extra in [
        ["--min", "1"],
        ["--top-cognitive", "1"],
        ["--top-cyclomatic", "1"],
    ] {
        let mut args = vec!["--violations", "--max-cognitive", "0"];
        args.extend(extra);
        args.push(".");
        run_in(&dir, &args)
            .failure()
            .code(2)
            .stderr(predicates::str::contains(extra[0]));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_and_table_flags_conflict() {
    let dir = simple_project("cccc_format_table_conflict");
    run_in(&dir, &["--format", "json", "--table", "."])
        .failure()
        .code(2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_table_matches_table_flag() {
    let dir = simple_project("cccc_format_table_alias");
    let a = run_in(&dir, &["--format", "table", "."]).success();
    let b = run_in(&dir, &["--table", "."]).success();
    assert_eq!(a.get_output().stdout, b.get_output().stdout);
    // The deprecated alias still works but says what to use instead.
    assert_eq!(
        String::from_utf8(b.get_output().stderr.clone()).unwrap(),
        "cccc: warning: --table is deprecated; use --format table\n"
    );
    assert!(a.get_output().stderr.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_simple_violations_applies_and_ignores_config_min() {
    let dir = config_project(
        "cccc_cfg_simple_violations",
        "format = \"simple\"\nviolations = true\nmax-cognitive = 5\nmin = 100\n",
    );
    Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .arg("sample.ts")
        .assert()
        .failure()
        .code(1)
        .stdout("sample.ts:1: sumOfPrimes (function) cognitive 6 (max 5), cyclomatic 4\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// [`simple_project`] with a `cccc.toml`, and a runner that loads it.
fn violations_project(name: &str, toml: &str) -> std::path::PathBuf {
    let dir = simple_project(name);
    std::fs::write(dir.join("cccc.toml"), toml).unwrap();
    dir
}

fn run_with_config(dir: &std::path::Path, args: &[&str]) -> assert_cmd::assert::Assert {
    Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .arg(".")
        .assert()
}

#[test]
fn no_violations_lets_top_and_min_run_in_every_format() {
    // Nothing is over the limit, so with `violations` on nothing would be listed.
    let config = "violations = true\nmax-cognitive = 3\n";
    let dir = violations_project("cccc_no_violations_top_min", config);
    for view in [
        ["--top-cognitive", "1"],
        ["--top-cyclomatic", "1"],
        ["--min", "3"],
    ] {
        for format in ["json", "table", "simple"] {
            let args = ["--format", format, view[0], view[1]];
            let with_config = run_with_config(&dir, &[&args[..], &["--no-violations"]].concat())
                .success()
                .stderr("");
            // The same report as without the setting.
            let mut plain = args.to_vec();
            plain.extend(["--max-cognitive", "3", "."]);
            let expected = stdout_of(&run_in(&dir, &plain).success());
            assert!(expected.contains("inner"), "{args:?}: {expected}");
            assert_eq!(stdout_of(&with_config), expected, "{args:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_violations_keeps_the_threshold_exit_code() {
    let config = "violations = true\nmax-cognitive = 2\nformat = \"simple\"\n";
    let dir = violations_project("cccc_no_violations_exit_code", config);
    for view in [
        &[][..],
        &["--top-cognitive", "1"],
        &["--top-cyclomatic", "1"],
        &["--min", "1"],
    ] {
        let out = run_with_config(&dir, &[view, &["--no-violations"]].concat())
            .failure()
            .code(1);
        let stdout = stdout_of(&out);
        assert!(stdout.contains("inner"), "{view:?}: {stdout}");
        assert!(!stdout.contains("(max"), "{view:?}: {stdout}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_violations_makes_config_min_apply_again() {
    let config = "violations = true\nmax-cognitive = 0\nmin = 3\nformat = \"simple\"\n";
    let dir = violations_project("cccc_no_violations_config_min", config);
    // `violations` ignores `min`: `outer` is over the limit but below it.
    let on = stdout_of(&run_with_config(&dir, &[]).failure().code(1));
    assert!(on.contains("outer"), "{on}");
    run_with_config(&dir, &["--no-violations"])
        .failure()
        .code(1)
        .stdout("./a.ts:2: inner (arrow) cognitive 3, cyclomatic 3\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_violations_without_the_setting_changes_nothing() {
    let dir = simple_project("cccc_no_violations_noop");
    let plain = run_in(&dir, &["."]).success();
    let flag = run_in(&dir, &["--no-violations", "."]).success();
    assert_eq!(plain.get_output().stdout, flag.get_output().stdout);
    assert!(flag.get_output().stderr.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn violations_and_no_violations_conflict() {
    let dir = simple_project("cccc_no_violations_conflict");
    run_in(
        &dir,
        &[
            "--violations",
            "--no-violations",
            "--max-cognitive",
            "0",
            ".",
        ],
    )
    .failure()
    .code(2)
    .stderr(
        predicates::str::contains("'--violations' cannot be used with '--no-violations'").or(
            predicates::str::contains("'--no-violations' cannot be used with '--violations'"),
        ),
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn violations_conflict_error_names_where_it_was_set() {
    let config = "violations = true\nmax-cognitive = 0\n";
    let dir = violations_project("cccc_violations_conflict_source", config);
    for flag in ["--min", "--top-cognitive", "--top-cyclomatic"] {
        run_with_config(&dir, &[flag, "1"])
            .failure()
            .code(2)
            .stdout("")
            .stderr(format!(
                "cccc: {flag} cannot be used with `violations = true` in the config file; pass --no-violations to turn it off\n"
            ));
        // Passed on the command line too, the flag itself is what conflicts.
        run_with_config(&dir, &["--violations", flag, "1"])
            .failure()
            .code(2)
            .stdout("")
            .stderr(format!("cccc: {flag} cannot be used with --violations\n"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_format_beats_config_table() {
    let dir = config_project(
        "cccc_cfg_format_vs_table",
        "table = true\nformat = \"json\"\n",
    );
    let out = Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .arg("sample.ts")
        .assert()
        .success();
    serde_json::from_str::<serde_json::Value>(&stdout_of(&out)).expect("valid JSON");
    assert!(
        String::from_utf8(out.get_output().stderr.clone())
            .unwrap()
            .contains("`table` in the config file is deprecated"),
        "the deprecated config key is reported"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_json_flag_overrides_config_table() {
    let dir = config_project("cccc_cfg_table_override", "table = true\n");
    let out = Command::cargo_bin("cccc")
        .unwrap()
        .current_dir(&dir)
        .args(["--format", "json", "sample.ts"])
        .assert()
        .success();
    serde_json::from_str::<serde_json::Value>(&stdout_of(&out)).expect("valid JSON");
    let _ = std::fs::remove_dir_all(&dir);
}
