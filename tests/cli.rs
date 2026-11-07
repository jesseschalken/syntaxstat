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
        (
            "swift",
            "let x = 1\n",
            "// Leading\n/* Block */\nlet x = 1 // Trailing\n",
        ),
        (
            "dart",
            "int x = 1;\n",
            "/// Docs\n/** Block docs */\nint x = 1; // Trailing\n",
        ),
        (
            "pl",
            "my $x = 1;\n",
            "# Leading\n=head1 Docs\n\nDocumentation.\n\n=cut\n\nmy $x = 1; # Trailing\n",
        ),
        (
            "m",
            "@interface Sample\n@end\n",
            "// Leading\n/** Docs */\n@interface Sample\n@end // Trailing\n",
        ),
        (
            "mm",
            "@interface Sample\n@end\nnamespace detail {}\n",
            "// Leading\n/* Block */\n@interface Sample\n@end\nnamespace detail {} // Trailing\n",
        ),
        (
            "cmake",
            "set(X 1)\n",
            "# Leading\n#[=[ Block ]=]\nset(X 1) # Trailing\n",
        ),
        ("mk", "X = 1\n", "# Leading\nX = 1 # Trailing\n"),
        (
            "lua",
            "local x = 1\n",
            "-- Leading\n--[=[ Block ]=]\nlocal x = 1 -- Trailing\n",
        ),
        (
            "rb",
            "x = 1\n",
            "# Leading\n=begin\nBlock docs\n=end\nx = 1 # Trailing\n",
        ),
        (
            "php",
            "<?php\n$x = 1;\n",
            "<?php\n// Leading\n/** Docs */\n$x = 1; /* Trailing */\n",
        ),
        ("sh", "x=1\n", "# Leading\nx=1 # Trailing\n"),
        (
            "ps1",
            "$x = 1\n",
            "# Leading\n<# Block #>\n$x = 1 # Trailing\n",
        ),
        (
            "html",
            "<p>Hello</p>",
            "<!-- Leading --><p><!-- Inside -->Hello</p><!-- Trailing -->",
        ),
        (
            "css",
            "body { color: red; }\n",
            "/* Leading */ body { /* Inside */ color: red; } /* Trailing */\n",
        ),
        (
            "sql",
            "SELECT 1;\n",
            "-- Leading\n/* Block */ SELECT 1; -- Trailing\n",
        ),
        ("R", "x <- 1\n", "# Leading\nx <- 1 # Trailing\n"),
        (
            "jl",
            "x = 1\n",
            "# Leading\n#= Block =#\nx = 1 # Trailing\n",
        ),
        ("ex", "x = 1\n", "# Leading\nx = 1 # Trailing\n"),
        ("erl", "x() -> 1.\n", "% Leading\nx() -> 1. % Trailing\n"),
        (
            "zig",
            "const x = 1;\n",
            "//! Module docs\n/// Docs\nconst x = 1; // Trailing\n",
        ),
        ("toml", "x = 1\n", "# Leading\nx = 1 # Trailing\n"),
        (
            "Dockerfile",
            "FROM alpine\n",
            "# Leading\nFROM alpine\n# Trailing\n",
        ),
        (
            "f90",
            "program sample\nend program sample\n",
            "! Leading\nprogram sample ! Inside\nend program sample\n! Trailing\n",
        ),
        (
            "m",
            "x = 1;\n",
            "% Leading\n%{\nBlock\n%}\nx = 1; % Trailing\n",
        ),
        (
            "hcl",
            "x = 1\n",
            "# Leading\n/* Block */\nx = 1 // Trailing\n",
        ),
        (
            "tf",
            "locals { x = 1 }\n",
            "# Leading\n/* Block */\nlocals { x = 1 } // Trailing\n",
        ),
        (
            "nix",
            "{ x = 1; }\n",
            "# Leading\n/* Block */ { x = 1; } # Trailing\n",
        ),
        (
            "sol",
            "contract Sample {}\n",
            "// Leading\n/// Docs\n/** Block docs */\ncontract Sample {} // Trailing\n",
        ),
        (
            "proto",
            "message Sample {}\n",
            "// Leading\n/* Block */\nmessage Sample {} // Trailing\n",
        ),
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
        ("swift", "// Comment\n/* Block */\n"),
        (
            "dart",
            "// Comment\n/* Block */\n/// Docs\n/** Block docs */\n",
        ),
        ("pl", "# Comment\n=head1 Docs\n\nDocumentation.\n\n=cut\n"),
        ("objc", "// Comment\n/* Block */\n"),
        ("mm", "// Comment\n/* Block */\n"),
        ("cmake", "# Comment\n#[=[ Block ]=]\n"),
        ("mk", "# Comment\n"),
        ("lua", "-- Comment\n--[=[ Block ]=]\n"),
        ("rb", "# Comment\n=begin\nBlock docs\n=end\n"),
        ("sh", "# Comment\n"),
        ("html", "<!-- Comment -->"),
        ("css", "/* Comment */\n"),
        ("sql", "-- Comment\n/* Block */\n"),
        ("R", "# Comment\n"),
        ("jl", "# Comment\n#= Block =#\n"),
        ("ex", "# Comment\n"),
        ("erl", "% Comment\n"),
        ("zig", "// Comment\n/// Docs\n//! Module docs\n"),
        ("toml", "# Comment\n"),
        ("Dockerfile", "# Comment\n"),
        ("f90", "! Comment\n"),
        ("m", "% Comment\n%{\nBlock\n%}"),
        ("hcl", "# Comment\n/* Block */\n// Comment\n"),
        ("tf", "# Comment\n/* Block */\n// Comment\n"),
        ("nix", "# Comment\n/* Block */\n"),
        ("sol", "// Comment\n/** Docs */\n"),
        ("proto", "// Comment\n/* Block */\n"),
    ] {
        let files = Files::new(b"", comment.as_bytes(), extension);
        eprintln!("Checking comment-only {extension}: {comment}");
        assert_output(run([&files.before, &files.after]), "+0\n");
    }
}

#[test]
fn comment_markers_in_strings_are_still_counted() {
    let files = Files::new(b"", br#""// not a comment""#, "json");
    assert_output(run([&files.before, &files.after]), "+4\n");
}

#[test]
fn grammar_recovery_and_significant_newlines_are_still_counted() {
    // MATLAB exposes the final newline as a syntax token even in comment-only
    // files. PowerShell's grammar requires a statement and recovers at EOF.
    for (extension, before, after) in [
        ("m", "", "% Comment\n"),
        ("ps1", "", "# Comment\n<# Block #>\n"),
    ] {
        let files = Files::new(before.as_bytes(), after.as_bytes(), extension);
        assert_output(run([&files.before, &files.after]), "+1\n");
    }
    let files = Files::new(b"<?php\n", b"<?php\n// Comment\n/** Docs */\n", "php");
    assert_output(run([&files.before, &files.after]), "+0\n");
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
        ("swift", "let x = 1\n", "let x = 1\nlet y = 2\n"),
        ("dart", "int x = 1;\n", "int x = 1;\nint y = 2;\n"),
        ("pl", "my $x = 1;\n", "my $x = 1;\nmy $y = 2;\n"),
        (
            "m",
            "@interface Sample\n@end\n",
            "@interface Sample\n- (int)value;\n@end\n",
        ),
        (
            "mm",
            "namespace detail {}\n@interface Sample\n@end\n",
            "namespace detail { int x = 1; }\n@interface Sample\n- (int)value;\n@end\n",
        ),
        ("cmake", "set(X 1)\n", "set(X 1)\nset(Y 2)\n"),
        ("mk", "X = 1\n", "X = 1\nY = 2\n"),
        ("lua", "local x = 1\n", "local x = 1\nlocal y = 2\n"),
        ("rb", "x = 1\n", "x = 1\ny = 2\n"),
        ("php", "<?php\n$x = 1;\n", "<?php\n$x = 1;\n$y = 2;\n"),
        ("sh", "x=1\n", "x=1\ny=2\n"),
        ("ps1", "$x = 1\n", "$x = 1\n$y = 2\n"),
        ("html", "<p>Hello</p>", "<p>Hello</p><p>World</p>"),
        (
            "css",
            "body { color: red; }",
            "body { color: red; margin: 0; }",
        ),
        ("sql", "SELECT 1;", "SELECT 1, 2;"),
        ("sql", "", "COMMENT ON TABLE users IS 'Documentation';"),
        ("R", "x <- 1\n", "x <- 1\ny <- 2\n"),
        ("jl", "x = 1\n", "x = 1\ny = 2\n"),
        ("ex", "x = 1\n", "x = 1\ny = 2\n"),
        ("erl", "x() -> 1.\n", "x() -> 1.\ny() -> 2.\n"),
        ("zig", "const x = 1;\n", "const x = 1;\nconst y = 2;\n"),
        ("toml", "x = 1\n", "x = 1\ny = 2\n"),
        (
            "Dockerfile",
            "FROM alpine\n",
            "FROM alpine\nRUN echo hello\n",
        ),
        (
            "f90",
            "program sample\nend program sample\n",
            "program sample\ninteger :: x\nx = 1\nend program sample\n",
        ),
        ("m", "x = 1;\n", "x = 1;\ny = 2;\n"),
        ("hcl", "x = 1\n", "x = 1\ny = 2\n"),
        ("tf", "locals { x = 1 }\n", "locals { x = 1\ny = 2 }\n"),
        ("nix", "{ x = 1; }", "{ x = 1; y = 2; }"),
        (
            "sol",
            "contract Sample {}",
            "contract Sample { uint x = 1; }",
        ),
        (
            "proto",
            "message Sample {}",
            "message Sample { string name = 1; }",
        ),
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
fn file_comparison_falls_back_to_the_identified_side() {
    let files = Files::new(b"[1]", b"[1,2]", "unknown");
    let after = files.after.with_extension("json");
    fs::rename(&files.after, &after).unwrap();
    assert_output(run([&files.before, &after]), "+2\n");
}

#[test]
fn first_line_detection_uses_git_temp_contents_for_extensionless_logical_paths() {
    for (extension, before, after) in [
        (
            "py",
            "#!/usr/bin/env python3\nx = 1\n",
            "#!/usr/bin/env python3\nx = 1\ny = 2\n",
        ),
        (
            "js",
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
        let known_files = Files::new(before.as_bytes(), after.as_bytes(), extension);
        let known = run([&known_files.before, &known_files.after]);
        assert!(known.status.success());
        let expected = String::from_utf8(known.stdout).unwrap();
        assert!(expected.trim().parse::<i128>().unwrap() > 0, "{extension}");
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
    let cpp_files = Files::new(
        b"namespace sample {}",
        b"namespace sample { class Item {}; }",
        "cpp",
    );
    let known = run([&cpp_files.before, &cpp_files.after]);
    assert!(known.status.success());
    let expected = String::from_utf8(known.stdout).unwrap();
    assert!(expected.trim().parse::<i128>().unwrap() > 0);
    assert_output(run([&files.before, &files.after]), &expected);
}

#[test]
fn malformed_source_is_counted_using_tree_sitter_recovery() {
    let files = Files::new(b"fn broken( {", b"fn broken( {", "rs");
    assert_output(run([&files.before, &files.after]), "+0\n");
}

#[test]
fn unsupported_file_types_are_reported_successfully() {
    let files = Files::new(b"[1]", b"[1,2]", "unknown");
    for (before, after) in [
        (files.before.as_path(), files.after.as_path()),
        (Path::new("/dev/null"), files.after.as_path()),
        (files.before.as_path(), Path::new("/dev/null")),
    ] {
        assert_output(run([before, after]), "~unsupported file type~\n");
    }
    assert_output(
        run([
            OsStr::new("readme.md"),
            files.before.as_os_str(),
            OsStr::new("abc"),
            OsStr::new("100644"),
            files.after.as_os_str(),
            OsStr::new("def"),
            OsStr::new("100644"),
        ]),
        "~unsupported file type~\n",
    );
}

#[test]
fn reports_errors_on_stderr_without_a_partial_delta() {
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
    for args in [vec![], vec!["--bad"], vec!["conflicted.rs"]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}

#[test]
fn removed_flags_and_short_aliases_are_rejected() {
    let files = Files::new(b"[1]", b"[1,2]", "json");
    for flag in ["--language", "--help", "--version", "-l", "-h", "-V"] {
        let output = run([
            OsStr::new(flag),
            files.before.as_os_str(),
            files.after.as_os_str(),
        ]);
        assert_eq!(output.status.code(), Some(2), "{flag}");
        assert!(output.stdout.is_empty(), "{flag}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("unexpected option"),
            "{flag}"
        );
    }
}

#[test]
fn argument_delimiter_allows_dash_prefixed_paths() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("--help"),
        "#!/usr/bin/env python3\nx = 1\n",
    )
    .unwrap();
    fs::write(
        directory.path().join("--version"),
        "#!/usr/bin/env python3\nx = 1\ny = 2\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .current_dir(directory.path())
        .args(["--", "--help", "--version"])
        .output()
        .unwrap();
    assert_output(output, "+5\n");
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
        "*.json diff=ast-count\nscript diff=ast-count\na-unsupported.md diff=ast-count\n",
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
    let unsupported = root.join("a-unsupported.md");
    fs::write(&unsupported, "Before\n").unwrap();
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
    fs::write(&unsupported, "After\n").unwrap();
    assert_output(
        git(
            root,
            &[
                "-c",
                "diff.ast-count.trustExitCode=true",
                "diff",
                "--ext-diff",
                "--",
                "a-unsupported.md",
                "data with spaces.json",
            ],
        ),
        "~unsupported file type~\n+2\n",
    );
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
