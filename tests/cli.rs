use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_git-ast-count")
}

fn run(args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Output {
    Command::new(binary()).args(args).output().unwrap()
}

fn assert_output(output: Output, expected: &str) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    assert!(output.stderr.is_empty());
}

struct Files {
    _directory: TempDir,
    before: PathBuf,
    after: PathBuf,
}

impl Files {
    fn new(before: &[u8], after: &[u8], extension: &str) -> Self {
        let directory = tempfile::Builder::new()
            .prefix("ast count ")
            .tempdir()
            .unwrap();
        let before_path = directory.path().join(format!("before file.{extension}"));
        let after_path = directory.path().join(format!("after file.{extension}"));
        fs::write(&before_path, before).unwrap();
        fs::write(&after_path, after).unwrap();
        Self {
            _directory: directory,
            before: before_path,
            after: after_path,
        }
    }
}

#[test]
fn reports_positive_negative_and_zero_deltas() {
    let files = Files::new(b"[1]", b"[1, 2]", "json");
    assert_output(run([&files.before, &files.after]), "+2\n");
    assert_output(run([&files.after, &files.before]), "-2\n");
    assert_output(run([&files.before, &files.before]), "+0\n");
}

#[test]
fn formatting_and_literal_changes_with_equal_node_counts_report_zero() {
    let files = Files::new(b"[1,2]", b"[\n  100,\n  200\n]\n", "json");
    assert_output(run([&files.before, &files.after]), "+0\n");
}

#[test]
fn comment_edits_do_not_change_counts() {
    for (extension, source, commented) in [
        (
            "rs",
            "fn main() {}\n",
            "//! Module docs\n/*! Inner block docs */\n/// Function docs\n/** Outer block docs */\n// Line comment\n/* Block /* nested */ comment */\nfn main() { /* Inside */ } // Trailing\n",
        ),
        ("py", "x = 1\n", "# Leading\nx = 1 # Trailing\n"),
        (
            "js",
            "const x = 1;\n",
            "// Leading\n/* Block */ const x = 1; // Trailing\n",
        ),
        (
            "jsx",
            "const x = <div />;\n",
            "// Leading\n/* Block */ const x = <div />; // Trailing\n",
        ),
        (
            "ts",
            "const x: number = 1;\n",
            "// Leading\n/* Block */ const x: number = 1; // Trailing\n",
        ),
        (
            "tsx",
            "const x = <div />;\n",
            "// Leading\n/* Block */ const x = <div />; // Trailing\n",
        ),
        ("json", "[1]\n", "/* Leading */ [1] // Trailing\n"),
        (
            "c",
            "int x = 1;\n",
            "// Leading\n/* Block */ int x = 1; // Trailing\n",
        ),
        (
            "cpp",
            "int x = 1;\n",
            "// Leading\n/* Block */ int x = 1; // Trailing\n",
        ),
        (
            "go",
            "package main\n",
            "// Leading\n/* Block */ package main // Trailing\n",
        ),
        (
            "js",
            "const x = 1;\n",
            "<!-- HTML-style comment\nconst x = 1;\n",
        ),
        (
            "fs",
            "module Sample\nlet x = 1\n",
            "// Leading\nmodule Sample\n(* Block *)\n/// Docs\nlet x = 1 // Trailing\n",
        ),
        (
            "fsi",
            "module Sample\nval x: int\n",
            "// Leading\nmodule Sample\n(* Block *)\n/// Docs\nval x: int // Trailing\n",
        ),
        (
            "cs",
            "class Sample {}\n",
            "// Leading\n/// <summary>Docs</summary>\nclass Sample { /* Inside */ } // Trailing\n",
        ),
        ("clj", "(def x 1)\n", "; Leading\n(def x 1) ; Trailing\n"),
        ("clj", "(def x 1)\n", "#_(def ignored 42)\n(def x 1)\n"),
        (
            "scala",
            "object Sample { val x = 1 }\n",
            "// Leading\n/** Docs */ object Sample { /* Inside */ val x = 1 } // Trailing\n",
        ),
        (
            "scala",
            "object Sample { val x = <root><item/></root> }\n",
            "object Sample { val x = <root><!-- XML comment --><item/></root> }\n",
        ),
        (
            "kt",
            "val x = 1\n",
            "// Leading\n/** Docs */ val x = 1 /* Trailing */\n",
        ),
        (
            "java",
            "class Sample {}\n",
            "// Leading\n/** Docs */ class Sample { /* Inside */ } // Trailing\n",
        ),
        (
            "xml",
            "<root><item/></root>",
            "<!-- Leading --><root><!-- Inside --><item/><!-- More --></root><!-- Trailing -->",
        ),
        (
            "yaml",
            "name: sample\n",
            "# Leading\nname: sample # Trailing\n",
        ),
        (
            "ml",
            "let x = 1\n",
            "(** Docs *)\nlet (* Inside *) x = 1 (* Trailing *)\n",
        ),
        (
            "mli",
            "val x : int\n",
            "(** Docs *)\nval x : int (* Trailing *)\n",
        ),
        (
            "hs",
            "module Sample where\nx = 1\n",
            "-- Leading\nmodule Sample where\n-- | Haddock docs\nx = 1 {- Trailing -}\n",
        ),
        ("bzl", "x = 1\n", "# Leading\nx = 1 # Trailing\n"),
    ] {
        let files = Files::new(source.as_bytes(), commented.as_bytes(), extension);
        eprintln!("Checking {extension}: {commented}");
        assert_output(run([&files.before, &files.after]), "+0\n");
        assert_output(run([&files.after, &files.before]), "+0\n");
    }
}

#[test]
fn comment_only_files_count_like_empty_files() {
    for (extension, comment) in [
        (
            "rs",
            "//! Module docs\n/// Function docs\n/* Block comment */\n",
        ),
        ("py", "# Comment\n"),
        ("js", "// Comment\n/* Block */\n"),
        ("ts", "// Comment\n/* Block */\n"),
        ("tsx", "// Comment\n/* Block */\n"),
        ("json", "/* Comment */\n"),
        ("c", "// Comment\n/* Block */\n"),
        ("cpp", "// Comment\n/* Block */\n"),
        ("go", "// Comment\n/* Block */\n"),
        ("fs", "// Comment\n(* Block *)\n/// Docs\n"),
        ("fsi", "// Comment\n(* Block *)\n/// Docs\n"),
        ("cs", "// Comment\n/** Docs */\n"),
        ("clj", "; Comment\n#_(def ignored 42)\n"),
        ("scala", "// Comment\n/** Docs */\n"),
        ("kt", "// Comment\n/** Docs */\n"),
        ("java", "// Comment\n/** Docs */\n"),
        ("xml", "<!-- Comment -->"),
        ("yaml", "# Comment\n"),
        ("ml", "(* Comment *)\n(** Docs *)\n"),
        ("mli", "(* Comment *)\n(** Docs *)\n"),
        ("hs", "-- Comment\n{- Block -}\n-- | Haddock\n"),
        ("bzl", "# Comment\n"),
    ] {
        let files = Files::new(b"", comment.as_bytes(), extension);
        assert_output(run([&files.before, &files.after]), "+0\n");
    }
}

#[test]
fn comment_markers_in_strings_are_still_counted() {
    let files = Files::new(b"", br#""// not a comment""#, "json");
    assert_output(run([&files.before, &files.after]), "+4\n");
}

#[test]
fn new_languages_report_increases_and_decreases() {
    for (extension, before, after) in [
        (
            "fs",
            "module Sample\nlet x = 1\n",
            "module Sample\nlet x = 1\nlet y = 2\n",
        ),
        (
            "fsi",
            "module Sample\nval x: int\n",
            "module Sample\nval x: int\nval y: int\n",
        ),
        ("cs", "class Sample {}", "class Sample { int x = 1; }"),
        ("clj", "(def x 1)\n", "(def x 1)\n(def y 2)\n"),
        ("scala", "object Sample {}", "object Sample { val x = 1 }"),
        ("kt", "val x = 1\n", "val x = 1\nval y = 2\n"),
        ("java", "class Sample {}", "class Sample { int x = 1; }"),
        ("xml", "<root/>", "<root><item/></root>"),
        ("json", "[1]", "[1,2]"),
        ("yaml", "name: sample\n", "name: sample\nvalue: 1\n"),
        ("toon", "name: sample\n", "name: sample\nvalue: 1\n"),
        ("ml", "let x = 1\n", "let x = 1\nlet y = 2\n"),
        ("mli", "val x : int\n", "val x : int\nval y : int\n"),
        (
            "hs",
            "module Sample where\nx = 1\n",
            "module Sample where\nx = 1\ny = 2\n",
        ),
        ("bzl", "x = 1\n", "x = 1\ny = 2\n"),
    ] {
        let files = Files::new(before.as_bytes(), after.as_bytes(), extension);
        let output = run([&files.before, &files.after]);
        assert!(
            output.status.success(),
            "{extension}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let delta = String::from_utf8(output.stdout)
            .unwrap()
            .trim()
            .parse::<i128>()
            .unwrap();
        assert!(delta > 0, "{extension}: expected more nodes, got {delta}");
        assert_output(
            run([&files.after, &files.before]),
            &format!("{:+}\n", -delta),
        );
        assert_output(run([&files.before, &files.before]), "+0\n");
    }
}

#[test]
fn starlark_build_filenames_work_without_an_extension() {
    let directory = tempfile::tempdir().unwrap();
    let before = directory.path().join("BUILD");
    let after = directory.path().join("WORKSPACE");
    fs::write(&before, "x = 1\n").unwrap();
    fs::write(&after, "# Comment\nx = 1\n").unwrap();
    assert_output(run([before, after]), "+0\n");
}

#[test]
fn missing_files_count_as_zero_and_empty_files_include_the_root() {
    let files = Files::new(b"", b"[1]", "json");
    let missing = Path::new("/dev/null");
    assert_output(run([missing, &files.after]), "+5\n");
    assert_output(run([&files.after, missing]), "-5\n");
    assert_output(run([missing, &files.before]), "+1\n");
    assert_output(run([&files.before, &files.after]), "+4\n");
}

#[test]
fn git_arguments_use_logical_names_instead_of_temp_file_extensions() {
    let files = Files::new(b"[1]", b"[1,2]", "tmp");
    assert_output(
        run([
            OsStr::new("directory with spaces/data.json"),
            files.before.as_os_str(),
            OsStr::new("abc"),
            OsStr::new("100644"),
            files.after.as_os_str(),
            OsStr::new("def"),
            OsStr::new("100644"),
        ]),
        "+2\n",
    );
}

#[test]
fn git_rename_arguments_are_accepted() {
    let files = Files::new(b"[1]", b"[1,2]", "tmp");
    assert_output(
        run([
            OsStr::new("old.json"),
            files.before.as_os_str(),
            OsStr::new("abc"),
            OsStr::new("100644"),
            files.after.as_os_str(),
            OsStr::new("def"),
            OsStr::new("100644"),
            OsStr::new("new.json"),
            OsStr::new("similarity index 80%\n"),
        ]),
        "+2\n",
    );
}

#[test]
fn explicit_language_supports_extensionless_files() {
    let files = Files::new(b"[1]", b"[1,2]", "unknown");
    assert_output(
        run([
            OsStr::new("--language"),
            OsStr::new("json"),
            files.before.as_os_str(),
            files.after.as_os_str(),
        ]),
        "+2\n",
    );
}

#[test]
fn first_line_detection_uses_git_temp_contents_for_extensionless_logical_paths() {
    for (language, before, after) in [
        (
            "python",
            "#!/usr/bin/env python3\nx = 1\n",
            "#!/usr/bin/env python3\nx = 1\ny = 2\n",
        ),
        (
            "javascript",
            "#!/usr/bin/env node\nconst x = 1;\n",
            "#!/usr/bin/env node\nconst x = 1;\nconst y = 2;\n",
        ),
        (
            "xml",
            "<?xml version=\"1.0\"?><root/>",
            "<?xml version=\"1.0\"?><root><item/></root>",
        ),
        (
            "yaml",
            "%YAML 1.2\n---\nx: 1\n",
            "%YAML 1.2\n---\nx: 1\ny: 2\n",
        ),
    ] {
        let files = Files::new(before.as_bytes(), after.as_bytes(), "tmp");
        let explicit = run([
            OsStr::new("--language"),
            OsStr::new(language),
            files.before.as_os_str(),
            files.after.as_os_str(),
        ]);
        assert!(explicit.status.success());
        let expected = String::from_utf8(explicit.stdout).unwrap();
        assert!(expected.trim().parse::<i128>().unwrap() > 0, "{language}");
        assert_output(
            run([
                OsStr::new("scripts/logical-name-does-not-exist"),
                files.before.as_os_str(),
                OsStr::new("abc"),
                OsStr::new("100644"),
                files.after.as_os_str(),
                OsStr::new("def"),
                OsStr::new("100644"),
            ]),
            &expected,
        );
    }
}

#[test]
fn explicit_language_overrides_detected_filenames() {
    let files = Files::new(b"[1]", b"[1,2]", "rs");
    assert_output(
        run([
            OsStr::new("--language"),
            OsStr::new("json"),
            files.before.as_os_str(),
            files.after.as_os_str(),
        ]),
        "+2\n",
    );
}

#[test]
fn first_line_detection_handles_additions_and_deletions() {
    let files = Files::new(b"", b"#!/usr/bin/env python3\nx = 1\n", "unknown");
    let output = run([Path::new("/dev/null"), &files.after]);
    assert!(output.status.success());
    let delta = String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .parse::<i128>()
        .unwrap();
    assert!(delta > 0);
    assert_output(
        run([&files.after, Path::new("/dev/null")]),
        &format!("{:+}\n", -delta),
    );
}

#[test]
fn cpp_header_content_selects_the_bundled_cpp_parser() {
    let files = Files::new(
        b"namespace sample {}",
        b"namespace sample { class Item {}; }",
        "h",
    );
    let explicit = run([
        OsStr::new("--language"),
        OsStr::new("cpp"),
        files.before.as_os_str(),
        files.after.as_os_str(),
    ]);
    assert!(explicit.status.success());
    let expected = String::from_utf8(explicit.stdout).unwrap();
    assert!(expected.trim().parse::<i128>().unwrap() > 0);
    assert_output(run([&files.before, &files.after]), &expected);
}

#[test]
fn malformed_source_is_counted_using_tree_sitter_recovery() {
    let files = Files::new(b"fn broken( {", b"fn broken( {", "rs");
    assert_output(run([&files.before, &files.after]), "+0\n");
}

#[test]
fn reports_errors_on_stderr_without_a_partial_delta() {
    let files = Files::new(b"[1]", b"[1,2]", "unknown");
    let output = run([&files.before, &files.after]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported file type"));

    let files = Files::new(b"[1]", &[0xff], "json");
    let output = run([&files.before, &files.after]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("not UTF-8"));

    let absent = files.after.with_file_name("does-not-exist.json");
    let output = run([&files.before, &absent]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot read"));
}

#[test]
fn rejects_invalid_arguments_and_unmerged_paths() {
    for args in [
        vec![],
        vec!["--language"],
        vec!["--language", "unknown"],
        vec!["--bad"],
        vec!["conflicted.rs"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}

#[test]
fn help_and_version_are_available() {
    let output = run(["--help"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("USAGE:"));
    assert_output(
        run(["--version"]),
        concat!("git-ast-count ", env!("CARGO_PKG_VERSION"), "\n"),
    );
}

fn git(directory: &Path, args: &[&str]) -> Output {
    let output = Command::new("git")
        .current_dir(directory)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env_remove("GIT_EXTERNAL_DIFF")
        .env_remove("GIT_EXTERNAL_DIFF_TRUST_EXIT_CODE")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .args(["-c", "core.autocrlf=false", "-c", "core.fsmonitor=false"])
        .args(args)
        .output()
        .expect("Git must be installed to test the diff driver");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn works_as_an_actual_git_diff_driver() {
    let directory = tempfile::Builder::new()
        .prefix("ast git driver ")
        .tempdir()
        .unwrap();
    let root = directory.path();
    git(root, &["init", "--quiet"]);
    fs::write(
        root.join(".gitattributes"),
        "*.json diff=ast-count\nscript diff=ast-count\n",
    )
    .unwrap();
    // Git interprets driver commands through a shell, so quote paths with spaces.
    let executable = binary().replace('\\', "/").replace('\'', "'\\''");
    git(
        root,
        &[
            "config",
            "diff.ast-count.command",
            &format!("'{executable}' --"),
        ],
    );
    git(root, &["config", "diff.ast-count.trustExitCode", "false"]);
    let file = root.join("data with spaces.json");
    fs::write(&file, "[1]").unwrap();
    let script = root.join("script");
    fs::write(&script, "#!/usr/bin/env python3\nx = 1\n").unwrap();
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--quiet",
            "--no-gpg-sign",
            "-m",
            "fixture",
        ],
    );

    fs::write(&script, "#!/usr/bin/env python3\nx = 1\ny = 2\n").unwrap();
    assert_output(git(root, &["diff", "--ext-diff", "--", "script"]), "+5\n");

    fs::write(&file, "[1,2]").unwrap();
    assert_output(
        git(root, &["diff", "--ext-diff", "--", "data with spaces.json"]),
        "+2\n",
    );

    fs::write(&file, "[\n  1\n]").unwrap();
    assert_output(
        git(root, &["diff", "--ext-diff", "--", "data with spaces.json"]),
        "+0\n",
    );

    fs::remove_file(&file).unwrap();
    assert_output(
        git(root, &["diff", "--ext-diff", "--", "data with spaces.json"]),
        "-5\n",
    );

    fs::write(root.join("added.json"), "[1]").unwrap();
    git(root, &["add", "added.json"]);
    assert_output(
        git(
            root,
            &["diff", "--cached", "--ext-diff", "--", "added.json"],
        ),
        "+5\n",
    );

    fs::write(&file, "[1]").unwrap();
    git(root, &["mv", "data with spaces.json", "renamed.json"]);
    assert_output(
        git(
            root,
            &[
                "diff",
                "--cached",
                "--ext-diff",
                "--find-renames",
                "--",
                "data with spaces.json",
                "renamed.json",
            ],
        ),
        "+0\n",
    );
}

struct Directories {
    _directory: TempDir,
    before: PathBuf,
    after: PathBuf,
}

impl Directories {
    fn new(before_files: &[(&str, &[u8])], after_files: &[(&str, &[u8])]) -> Self {
        let directory = tempfile::Builder::new()
            .prefix("ast directories ")
            .tempdir()
            .unwrap();
        let before = directory.path().join("before");
        let after = directory.path().join("after");
        for (root, files) in [(&before, before_files), (&after, after_files)] {
            fs::create_dir(root).unwrap();
            for (name, content) in files {
                let path = root.join(name);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, content).unwrap();
            }
        }
        Self {
            _directory: directory,
            before,
            after,
        }
    }
}

fn assert_report(output: Output, rows: &[(&str, &str)], summary: &str) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let report = String::from_utf8(output.stdout).unwrap();
    let mut lines: Vec<_> = report.lines().collect();
    assert_eq!(lines.pop(), Some(summary));
    let actual: Vec<_> = lines
        .into_iter()
        .map(|line| {
            let (path, change) = line.split_once(" | ").unwrap();
            (path.trim(), change)
        })
        .collect();
    assert_eq!(actual, rows);
}

#[test]
fn directory_report_includes_each_changed_file_and_a_signed_total() {
    let directories = Directories::new(
        &[
            ("changed.json", b"[1]"),
            ("nested/deleted.json", b"[1]"),
            ("empty-deleted.json", b""),
            ("same-count.json", b"[1]"),
            ("nested/unchanged.json", b"[1]"),
        ],
        &[
            ("added with spaces.json", b"[1]"),
            ("changed.json", b"[1,2]"),
            ("empty-added.json", b""),
            ("same-count.json", b"[200]"),
            ("nested/unchanged.json", b"[1]"),
        ],
    );
    assert_report(
        run([&directories.before, &directories.after]),
        &[
            ("added with spaces.json", "+5"),
            ("changed.json", "+2"),
            ("empty-added.json", "+1"),
            ("empty-deleted.json", "-1"),
            ("nested/deleted.json", "-5"),
            ("same-count.json", "+0"),
        ],
        " 6 files changed, +2 nodes total",
    );
    assert_report(
        run([&directories.after, &directories.before]),
        &[
            ("added with spaces.json", "-5"),
            ("changed.json", "-2"),
            ("empty-added.json", "-1"),
            ("empty-deleted.json", "+1"),
            ("nested/deleted.json", "+5"),
            ("same-count.json", "+0"),
        ],
        " 6 files changed, -2 nodes total",
    );
}

#[test]
fn directory_report_marks_skips_and_omits_identical_files() {
    let directories = Directories::new(
        &[
            ("binary.rs", b"old"),
            ("nul.json", b"[]"),
            ("readme.md", b"old"),
            ("unchanged.bin", &[0xff]),
            ("code.json", b"[1]"),
        ],
        &[
            ("binary.rs", &[0xff]),
            ("nul.json", b"[\0]"),
            ("readme.md", b"new"),
            ("unchanged.bin", &[0xff]),
            ("code.json", b"[1,2]"),
        ],
    );
    assert_report(
        run([&directories.before, &directories.after]),
        &[
            ("binary.rs", "skipped (binary or non-UTF-8)"),
            ("code.json", "+2"),
            ("nul.json", "skipped (binary or non-UTF-8)"),
            ("readme.md", "skipped (unsupported language)"),
        ],
        " 4 files changed, +2 nodes total (3 skipped)",
    );
}

#[test]
fn directory_report_retains_comment_only_changes_as_zero() {
    let directories = Directories::new(
        &[("code.rs", b"fn main() {}")],
        &[("code.rs", b"// New comment\nfn main() {}")],
    );
    assert_output(
        run([&directories.before, &directories.after]),
        " code.rs | +0\n 1 file changed, +0 nodes total\n",
    );
}

#[test]
fn directory_report_handles_empty_and_identical_directories() {
    let directories = Directories::new(&[], &[]);
    assert_output(
        run([&directories.before, &directories.after]),
        " 0 files changed, +0 nodes total\n",
    );
    let directories = Directories::new(&[("same.json", b"[1]")], &[("same.json", b"[1]")]);
    assert_output(
        run([&directories.before, &directories.after]),
        " 0 files changed, +0 nodes total\n",
    );
    assert_output(
        run([&directories.before, &directories.before]),
        " 0 files changed, +0 nodes total\n",
    );
}

#[test]
fn directory_report_supports_language_overrides() {
    let directories = Directories::new(&[("data.txt", b"[1]")], &[("data.txt", b"[1,2]")]);
    assert_output(
        run([
            OsStr::new("--language"),
            OsStr::new("json"),
            directories.before.as_os_str(),
            directories.after.as_os_str(),
        ]),
        " data.txt | +2\n 1 file changed, +2 nodes total\n",
    );
}

#[test]
fn directory_report_detects_extensionless_scripts_in_nested_paths() {
    let directories = Directories::new(
        &[("scripts/run", b"#!/usr/bin/env python3\nx = 1\n")],
        &[
            ("scripts/new", b"#!/usr/bin/env python3\nx = 1\n"),
            ("scripts/run", b"#!/usr/bin/env python3\nx = 1\ny = 2\n"),
        ],
    );
    assert_report(
        run([&directories.before, &directories.after]),
        &[("scripts/new", "+6"), ("scripts/run", "+5")],
        " 2 files changed, +11 nodes total",
    );
}

#[test]
fn directory_report_handles_files_replaced_by_directories() {
    let directories = Directories::new(
        &[("entry.json", b"[1]")],
        &[("entry.json/child.json", b"[1]")],
    );
    assert_report(
        run([&directories.before, &directories.after]),
        &[("entry.json", "-5"), ("entry.json/child.json", "+5")],
        " 2 files changed, +0 nodes total",
    );
}

#[test]
fn rejects_mixed_file_and_directory_inputs_without_partial_output() {
    let directories = Directories::new(&[("data.json", b"[1]")], &[]);
    let file = directories.before.join("data.json");
    for args in [[&file, &directories.after], [&directories.after, &file]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("both paths must be directories"));
    }
}

#[cfg(unix)]
#[test]
fn directory_report_follows_file_symlinks_and_ignores_directory_cycles() {
    use std::os::unix::fs::symlink;
    let directories = Directories::new(&[], &[]);
    let old_target = directories._directory.path().join("old-target");
    let new_target = directories._directory.path().join("new-target");
    fs::write(&old_target, "[1]").unwrap();
    fs::write(&new_target, "[1,2]").unwrap();
    symlink(old_target, directories.before.join("linked.json")).unwrap();
    symlink(new_target, directories.after.join("linked.json")).unwrap();
    symlink(&directories.before, directories.before.join("cycle")).unwrap();
    symlink(&directories.after, directories.after.join("cycle")).unwrap();
    assert_output(
        run([&directories.before, &directories.after]),
        " linked.json | +2\n 1 file changed, +2 nodes total\n",
    );
}

#[cfg(unix)]
#[test]
fn directory_report_errors_on_broken_symlinks_without_partial_output() {
    use std::os::unix::fs::symlink;
    let directories = Directories::new(&[("a.json", b"[1]")], &[("a.json", b"[1,2]")]);
    symlink("missing-target", directories.after.join("z.json")).unwrap();
    let output = run([&directories.before, &directories.after]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot inspect symlink"));
}

#[test]
fn works_with_git_difftool_directory_mode() {
    let directory = tempfile::Builder::new()
        .prefix("ast dir difftool ")
        .tempdir()
        .unwrap();
    let root = directory.path();
    git(root, &["init", "--quiet"]);
    for (name, contents) in [
        ("a.json", "[1]"),
        ("old.json", "[1]"),
        ("readme.md", "old"),
        ("same-count.rs", "fn main() {}"),
    ] {
        fs::write(root.join(name), contents).unwrap();
    }
    git(root, &["add", "."]);
    git(
        root,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--quiet",
            "--no-gpg-sign",
            "-m",
            "fixture",
        ],
    );
    fs::write(root.join("a.json"), "[1,2]").unwrap();
    fs::write(root.join("b.json"), "[1]").unwrap();
    git(root, &["add", "b.json"]);
    fs::remove_file(root.join("old.json")).unwrap();
    fs::write(root.join("readme.md"), "new").unwrap();
    fs::write(root.join("same-count.rs"), "// New comment\nfn main() {}").unwrap();
    assert_report(
        git(
            root,
            &[
                "difftool",
                "--dir-diff",
                "--no-symlinks",
                "--trust-exit-code",
                "--extcmd",
                binary(),
                "HEAD",
                "--",
            ],
        ),
        &[
            ("a.json", "+2"),
            ("b.json", "+5"),
            ("old.json", "-5"),
            ("readme.md", "skipped (unsupported language)"),
            ("same-count.rs", "+0"),
        ],
        " 5 files changed, +2 nodes total (1 skipped)",
    );
}
