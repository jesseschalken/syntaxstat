//! Tests of the whole program, through `inner_main`.

use std::{
    env, fs, io,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

use crate::{display, inner_main};

/// A temporary directory, deleted when dropped.
struct TempDir(PathBuf);

impl TempDir {
    /// Creates a directory holding the given files.
    fn new<C: AsRef<[u8]>>(files: &[(&str, C)]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!("syntaxstat-{}-{id}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let directory = Self(root);
        for (name, contents) in files {
            let path = directory.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }
        directory
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().into()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Makes a file or directory unreadable, though it can still be seen, until dropped.
struct Unreadable {
    #[cfg(windows)]
    _handle: fs::File,
    #[cfg(unix)]
    path: String,
}

impl Unreadable {
    #[cfg(windows)]
    fn new(path: &str) -> Self {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000; // Needed to open a directory.
        let mut options = fs::OpenOptions::new();
        options.read(true).share_mode(0);
        options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
        Self {
            _handle: options.open(path).unwrap(),
        }
    }

    #[cfg(unix)]
    fn new(path: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0)).unwrap();
        Self { path: path.into() }
    }
}

#[cfg(unix)]
impl Drop for Unreadable {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o700));
    }
}

/// Creates a link to a directory.
fn link_directory(target: &str, link: &str) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    // Unlike a symbolic link, a junction needs no special privileges.
    #[cfg(windows)]
    assert!(
        std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([link, target].map(|path| path.replace('/', "\\")))
            .output()
            .unwrap()
            .status
            .success()
    );
}

/// For tests that shouldn't read stdin.
fn no_stdin() -> io::Result<String> {
    panic!("stdin should not be read")
}

/// Returns the output without colors.
fn run(args: &[&str]) -> String {
    let output = inner_main(args, &no_stdin).unwrap();
    anstream::adapter::strip_str(&output).to_string()
}

/// Runs with arguments that should fail to read the given path.
fn assert_unreadable(args: &[&str], path: &str) {
    let error = inner_main(args, &no_stdin).unwrap_err().to_string();
    let (error, path) = (error.replace('\\', "/"), path.replace('\\', "/"));
    assert!(error.starts_with(&format!("{path}: ")), "{error}");
}

/// Counts the tokens of a file with the given name.
fn count(name: &str, source: &str) -> String {
    let dir = TempDir::new(&[(name, source)]);
    run(&[&dir.path(name)]).trim_end().into()
}

/// Compares two versions of a file with the given name.
fn diff(name: &str, before: &str, after: &str) -> String {
    let (before, after) = (
        TempDir::new(&[(name, before)]),
        TempDir::new(&[(name, after)]),
    );
    run(&[&before.path(name), &after.path(name)])
        .trim_end()
        .into()
}

/// Compares two directories holding the given files.
fn compare(before: &[(&str, &str)], after: &[(&str, &str)]) -> String {
    let (before, after) = (TempDir::new(before), TempDir::new(after));
    run(&[&before.path(""), &after.path("")])
}

// Arguments and output

#[test]
fn one_file_is_counted() {
    let dir = TempDir::new(&[("a.py", "x = 1\n")]);
    let path = dir.path("a.py");
    assert_eq!(run(&[&path]), "3\n");
    assert_eq!(run(&["--", &path]), "3\n");
    assert_eq!(
        run(&["--summary", &path]),
        " a.py | 3\n 1 file, 3 tokens total\n"
    );
}

#[test]
fn stdin_is_counted() {
    let count = |text: &str| inner_main([""; 0], &|| Ok(text.into())).unwrap();
    assert_eq!(count("#!/usr/bin/env python\nx = 1\n"), "3\n");
    assert_eq!(count("hello"), "<unsupported>\n");
    assert_eq!(
        inner_main(&["--summary"], &|| Ok("hello".into())).unwrap(),
        " - | <unsupported>\n 1 file, <unsupported> tokens total\n"
    );
}

#[test]
fn one_directory_is_counted() {
    let dir = TempDir::new(&[("a.py", "x = 1\n"), ("lib/b.py", "y\n")]);
    assert_eq!(
        run(&[&dir.path("")]),
        " a.py     | 3\n lib/b.py | 1\n 2 files, 4 tokens total\n"
    );
    assert_eq!(run(&["--oneline", &dir.path("")]), "4\n");
    assert_eq!(run(&["--oneline", &dir.path(""), &dir.path("lib")]), "-3\n");
}

#[test]
fn ignored_files_and_the_git_directory_are_left_out() {
    let dir = TempDir::new(&[
        (".git/a.py", "x = 1\n"),
        (".gitignore", "ignored.py\n"),
        (".hidden.py", "x = 1\n"),
        ("ignored.py", "x = 1\n"),
    ]);
    assert_eq!(
        run(&[&dir.path("")]),
        " .gitignore | 1\n .hidden.py | 3\n 2 files, 4 tokens total\n"
    );
}

#[test]
fn two_files_are_compared() {
    let dir = TempDir::new(&[("a.py", "x = 1\n"), ("b.py", "x = 2\ny\n")]);
    let (a, b) = (dir.path("a.py"), dir.path("b.py"));
    assert_eq!(run(&[&a, &b]), "+2 -1\n");
    assert_eq!(run(&["--net", &a, &b]), "+1\n");
    assert_eq!(run(&["--net", &b, &a]), "-1\n");
    assert_eq!(run(&["--net", &a, &a]), "0\n");
    assert_eq!(run(&[&a, &a]), "0\n");
    assert_eq!(
        run(&["--summary", &a, &b]),
        " b.py | +2 -1\n 1 changed file, +2 -1 tokens total\n"
    );
    assert_eq!(
        inner_main(&[&a, &b], &no_stdin).unwrap(),
        "\x1b[32m+2\x1b[0m \x1b[31m-1\x1b[0m\n"
    );
}

#[test]
fn a_file_is_compared_with_a_directory() {
    let dir = TempDir::new(&[("a.py", "x = 1\n"), ("dir/a.py", "x = 2\n")]);
    assert_eq!(
        run(&[&dir.path("a.py"), &dir.path("dir")]),
        " a.py | +1 -1\n 1 changed file, +1 -1 tokens total\n"
    );
}

#[test]
fn the_null_device_is_an_empty_file() {
    let dir = TempDir::new(&[("a.py", "x = 1\n")]);
    let a = dir.path("a.py");
    assert_eq!(run(&["/dev/null", &a]), "+3\n");
    assert_eq!(run(&[&a, "/dev/null"]), "-3\n");
    assert_eq!(run(&["/dev/null"]), "0\n");
    if cfg!(windows) {
        assert_eq!(run(&["NUL", &a]), "+3\n");
        assert_eq!(run(&["nul:", &a]), "+3\n");
    }
}

#[test]
fn control_characters_in_names_are_escaped() {
    assert_eq!(display("a\n.py".as_ref()), "\"a\\n.py\"");
}

#[test]
fn invalid_arguments_are_usage_errors() {
    for args in [
        &["--unknown"][..],
        &["--summary", "--oneline"],
        &["a", "b", "c"],
    ] {
        let error = inner_main(args, &no_stdin).unwrap_err();
        assert!(error.is::<clap::Error>());
        assert!(error.to_string().contains("Usage: syntaxstat"));
    }
}

#[test]
fn the_name_for_language_detection_can_be_given() {
    let stdin = || Ok("x = 1 # a\n".into());
    let count = |args: &[&str]| inner_main(args, &stdin).unwrap();
    assert_eq!(count(&["--filename", "a.py"]), "3\n");
    assert_eq!(
        count(&["--filename", "a.py", "--summary"]),
        " - | 3\n 1 file, 3 tokens total\n"
    );

    let dir = TempDir::new(&[("a", "x\n"), ("b.json", "x = 1\n")]);
    let (a, b) = (dir.path("a"), dir.path("b.json"));
    assert_eq!(run(&[&a]), "<unsupported>\n");
    assert_eq!(run(&["--filename=c.py", &a]), "1\n");
    assert_eq!(run(&["--filename=c.py", &a, &b]), "+2\n");
    assert_eq!(
        run(&["--filename=c.py", &dir.path("")]),
        " a      | 1\n b.json | 3\n 2 files, 4 tokens total\n"
    );

    // Linguist rejects a name that is not a file name.
    for args in [&["--filename=", &a][..], &["--filename=", &a, &b]] {
        let error = inner_main(args, &no_stdin).unwrap_err().to_string();
        assert_eq!(error, "Invalid path: Not a filename");
    }
}

#[cfg(unix)]
#[test]
fn pipes_are_only_read_if_named() {
    let dir = TempDir::new(&[("a/b.py", "x\n")]);
    let pipe = dir.path("a/pipe.py");
    let status = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(status.unwrap().success());
    assert_eq!(
        run(&[&dir.path("a")]),
        " b.py    | 1\n pipe.py | <unsupported>\n 2 files, 1 tokens total\n"
    );
    let writer = std::thread::spawn({
        let pipe = pipe.clone();
        move || fs::write(pipe, "x = 1\n").unwrap()
    });
    assert_eq!(run(&[&pipe]), "3\n");
    writer.join().unwrap();
}

#[test]
fn languages_are_listed() {
    let output = inner_main(&["--list-languages"], &no_stdin).unwrap();
    let languages: Vec<&str> = output.lines().collect();
    assert_eq!(languages[..3], ["Ada", "Apex", "Assembly"]);
    // Linguist knows Rust and COBOL but not Flow and Kconfig.
    for language in ["Rust", "Flow", "Kconfig"] {
        assert!(languages.contains(&language));
    }
    assert!(!languages.contains(&"COBOL"));
    assert!(inner_main(&["--list-languages", "a.py"], &no_stdin).is_err());
}

#[test]
fn help_is_shown() {
    let error = inner_main(&["--help"], &no_stdin).unwrap_err();
    assert_eq!(
        error.to_string(),
        "\
Counts syntax tokens excluding comments, or the tokens added and removed between two files or directories

Usage: syntaxstat [OPTIONS] [PATH] [NEW_PATH]

Arguments:
  [PATH]      File or directory to count [default: stdin]
  [NEW_PATH]  File or directory to compare with PATH, as the new version

Options:
      --summary          List each file along with the total, even for single files
      --oneline          Show only the total, even for directories
      --net              Show the net change instead of separate additions and removals
      --filename <NAME>  Detect the language as if every file had this name, such as for stdin
      --list-languages   List the supported languages
  -h, --help             Print help
  -V, --version          Print version
"
    );
}

#[test]
fn missing_files_are_errors() {
    let dir = TempDir::new(&[("a.py", "x = 1\n")]);
    let (missing, a) = (dir.path("--missing"), dir.path("a.py"));
    for args in [&[&*missing][..], &[&missing, &a], &[&a, &missing]] {
        assert_unreadable(args, &missing);
        assert_unreadable(&[&["--summary"], args].concat(), &missing);
    }

    // A dash is a file, not stdin.
    assert_unreadable(&["-"], "./-");
}

#[test]
fn unreadable_files_are_errors() {
    let dir = TempDir::new(&[("a/a.py", "x = 1\n"), ("b/b.py", "y = 1\n")]);
    let (a, b, file) = (dir.path("a"), dir.path("b"), dir.path("a/a.py"));
    let _unreadable = Unreadable::new(&file);
    assert_unreadable(&[&file], &file);
    assert_unreadable(&[&a], &file);
    // Both files are the same size, so they are read to see if one was moved.
    assert_unreadable(&[&a, &b], &file);
    assert_unreadable(&[&b, &a], &file);
}

#[test]
fn unreadable_directories_are_errors() {
    let dir = TempDir::new(&[("a/sub/a.py", "x = 1\n"), ("b/b.py", "y = 1\n")]);
    let (a, b) = (dir.path("a"), dir.path("b"));
    let sub = dir.path("a/sub");
    let _unreadable = Unreadable::new(&sub);
    assert_unreadable(&[&a], &sub);
    assert_unreadable(&[&a, &b], &sub);
    assert_unreadable(&[&b, &a], &sub);
}

#[test]
fn unreadable_stdin_is_an_error() {
    let broken = || Err(io::ErrorKind::BrokenPipe.into());
    let error = inner_main([""; 0], &broken).unwrap_err();
    assert!(error.is::<io::Error>());
}

// Directories

#[test]
fn directories_show_only_changed_files() {
    assert_eq!(
        compare(
            &[
                ("changed.py", "x = 1\n"),
                ("removed.py", "x = 1\n"),
                ("same.py", "x = 1\n"),
            ],
            &[
                ("added.py", "y\n"),
                ("changed.py", "x = 2\n"),
                ("same.py", "x = 1\n"),
            ],
        ),
        " added.py   | +1\n\
         \x20changed.py | +1 -1\n\
         \x20removed.py | -3\n\
         \x203 changed files, +2 -4 tokens total\n"
    );
    assert_eq!(
        compare(&[("a.py", "x\n")], &[("a.py", "x\n")]),
        " 0 changed files, 0 tokens total\n"
    );
}

#[test]
fn identical_files_are_moved() {
    assert_eq!(
        compare(
            &[("a.py", "x = 1\n"), ("same.py", "y = 2\n")],
            &[("lib/b.py", "x = 1\n"), ("same.py", "y = 2\n")],
        ),
        " a.py     | moved to lib/b.py\n\
         \x20lib/b.py | moved from a.py\n\
         \x202 changed files, 0 tokens total\n"
    );
}

#[test]
fn changed_files_are_not_moved() {
    assert_eq!(
        compare(&[("a.py", "x = 1\n")], &[("b.py", "x = 2\n")]),
        " a.py | -3\n b.py | +3\n 2 changed files, +3 -3 tokens total\n"
    );
}

#[test]
fn copies_are_not_moved() {
    // The original still exists, or has already been paired with another file.
    assert_eq!(
        compare(
            &[("a.py", "x = 1\n"), ("b.py", "y = 2\n")],
            &[
                ("a.py", "x = 1\n"),
                ("c.py", "x = 1\n"),
                ("d.py", "y = 2\n"),
                ("e.py", "y = 2\n"),
            ],
        ),
        " b.py | moved to d.py\n\
         \x20c.py | +3\n\
         \x20d.py | moved from b.py\n\
         \x20e.py | +3\n\
         \x204 changed files, +6 tokens total\n"
    );
}

#[test]
fn links_to_directories_are_not_followed() {
    let dir = TempDir::new(&[("a/a.py", "x\n"), ("b/a.py", "x\n"), ("target/b.py", "y\n")]);
    let (a, b, link) = (dir.path("a"), dir.path("b"), dir.path("a/link"));
    link_directory(&dir.path("target"), &link);
    assert_eq!(
        run(&[&a]),
        " a.py | 1\n link | <unsupported>\n 2 files, 1 tokens total\n"
    );
    assert_eq!(
        run(&[&a, &b]),
        " link | <unsupported>\n 1 changed file, <unsupported> tokens total\n"
    );
    // A link to something that doesn't exist is an error.
    fs::remove_dir_all(dir.path("target")).unwrap();
    assert_unreadable(&[&a], &link);
    assert_unreadable(&[&a, &b], &link);
    assert_unreadable(&[&b, &a], &link);
}

#[test]
fn links_to_files_are_followed() {
    // `git difftool -d` links to the files in the working tree. On Windows, this needs Developer
    // Mode or administrator rights.
    let dir = TempDir::new(&[("a/a.py", "x\n"), ("b/a.py", "x\n"), ("c.py", "x = 1\n")]);
    let (a, b) = (dir.path("a"), dir.path("b"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path("c.py"), dir.path("a/link.py")).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(dir.path("c.py"), dir.path("a/link.py")).unwrap();
    assert_eq!(
        run(&[&a]),
        " a.py    | 1\n link.py | 3\n 2 files, 4 tokens total\n"
    );
    assert_eq!(
        run(&[&b, &a]),
        " link.py | +3\n 1 changed file, +3 tokens total\n"
    );
}

// Languages

#[test]
fn unknown_and_binary_files_are_unsupported() {
    let dir = TempDir::new(&[
        ("a.unknown", &b"hello"[..]),
        ("nul.py", b"x = 1\0"),
        ("utf16.py", b"\xff\xfex\0"),
    ]);
    for name in ["a.unknown", "nul.py", "utf16.py"] {
        assert_eq!(run(&[&dir.path(name)]), "<unsupported>\n", "{name}");
        assert_eq!(
            run(&[&dir.path(name), "/dev/null"]),
            "<unsupported>\n",
            "{name}"
        );
    }
}

#[test]
fn files_that_look_like_another_language_are_unsupported() {
    let table = "//===- a.td -*- C++ -*-===//\ndef A;\n";
    assert_eq!(count("a.td", table), "<unsupported>");
    let mir = "// MIR for `f` after built\n\nfn f() -> () {\n}\n";
    assert_eq!(count("a.mir", mir), "<unsupported>");
}

#[test]
fn the_language_of_either_side_is_used_if_the_other_is_unknown() {
    let dir = TempDir::new(&[("a.py", "x = 1\n"), ("b.unknown", "x = 2\n")]);
    let (a, b) = (dir.path("a.py"), dir.path("b.unknown"));
    assert_eq!(run(&[&a, &b]), "+1 -1\n");
    let dir = TempDir::new(&[
        ("old", "#!/usr/bin/env python\nx = 1\n"),
        ("new", "x = 2\n"),
    ]);
    let (old, new) = (dir.path("old"), dir.path("new"));
    assert_eq!(run(&[&old, &new]), "+1 -1\n");
    assert_eq!(run(&[&new, &old]), "+1 -1\n");
}

#[test]
fn ambiguous_rs_files_are_rust() {
    assert_eq!(count("a.rs", ""), "0");
    assert_eq!(count("a.rs", "// a\n/* b */\n"), "0");
    assert_eq!(count("a.rs", "struct A;\n"), "3");
    // Files that are recognizably something else are not.
    assert_eq!(count("a.rs", "#pragma version(1)\n"), "<unsupported>");
    let xml = "<?xml version=\"1.0\"?>\n<a/>\n";
    assert_eq!(count("a.rs", xml), count("a.xml", xml));
}

#[test]
fn ambiguous_php_and_solidity_files_are_counted() {
    assert_eq!(count("a.php", ""), "0");
    assert_eq!(count("a.sol", "// a\n"), "0");
}

#[test]
fn ambiguous_files_are_the_most_likely_language() {
    for (name, same_as, source) in [
        ("a.h", "a.c", "int x;\n"),
        ("a.md", "a.markdown", "a *b*\n"),
        ("a.yml", "a.yaml", "a: 1\n"),
        ("a.f", "a.f90", "      end\n"),
        ("a.gs", "a.js", "a(b)\n"),
    ] {
        assert_eq!(count(name, source), count(same_as, source), "{name}");
    }
    // Reason, not C++.
    assert_eq!(count("a.re", "x;\n"), "<unsupported>");
}

#[test]
fn very_long_lines_are_counted() {
    // Linguist's regexes fail on these.
    let long = format!("{}{}", "[".repeat(200_000), "]".repeat(200_000));
    assert!(linguist::detect_language("a.json", Some(&long)).is_err());
    assert_eq!(count("a.json", &long), "400000");
    let script = format!("#!/usr/bin/env python3\nx = {long}\n");
    assert!(linguist::detect_language("a", Some(&script)).is_err());
    assert_ne!(count("a", &script), "<unsupported>");
}

#[test]
fn typescript_in_a_tsx_file_can_contain_jsx() {
    // The modeline makes this TypeScript rather than TSX.
    let source = "// vim: ft=typescript\n<a />;\n";
    assert_eq!(count("a.tsx", source), count("a.tsx", "<a />;\n"));
}

#[test]
fn each_file_is_parsed_by_its_own_name() {
    // <a/> is JSX in a .js file but not in a .ts file.
    let dir = TempDir::new(&[("a.js", "x = <a/>;\n"), ("b.ts", "x;\n")]);
    let (a, b) = (dir.path("a.js"), dir.path("b.ts"));
    assert_eq!(count("a.js", "x = <a/>;\n"), "6");
    assert_eq!(run(&[&a, &b]), "-4\n");
    assert_eq!(
        run(&["--summary", &a, &b]),
        " b.ts | -4\n 1 changed file, -4 tokens total\n"
    );
    assert_eq!(
        run(&["--summary", &a, "/dev/null"]),
        " null | -6\n 1 changed file, -6 tokens total\n"
    );
}

#[test]
fn every_language_is_counted() {
    let files = [
        ("a.sh", "echo hi\n", 2),
        ("a.c", "int x;\n", 3),
        ("a.cs", "int x;\n", 3),
        ("a.cpp", "int x;\n", 3),
        ("a.h", "#include <iostream>\nclass Widget {};\n", 7),
        ("a.clj", "(a b)\n", 4),
        ("a.cmake", "set(A b)\n", 5),
        ("a.css", "a { b: c; }\n", 7),
        ("a.dart", "var x;\n", 3),
        ("Dockerfile", "FROM a\n", 2),
        ("a.go", "package a\n", 2),
        ("a.hs", "x = y\n", 3),
        ("a.hcl", "a = 1\n", 3),
        ("a.html", "<p>a</p>\n", 7),
        ("a.java", "class A {}\n", 4),
        ("a.js", "a(b)\n", 4),
        ("b.js", "// @flow\nopaque type A = {...};\n", 8),
        ("b.js.flow", "declare type A = {...};\n", 8),
        ("a.json", "[1]\n", 3),
        ("a.jl", "x = 1\n", 3),
        ("a.kt", "val x = 1\n", 4),
        ("a.lua", "x = 1\n", 3),
        ("Makefile", "A = b\n", 3),
        ("a.md", "# A\n", 2),
        ("a.matlab", "x = 1\n", 3),
        ("a.ml", "let x = 1\n", 4),
        ("a.mli", "val x : int\n", 4),
        ("a.php", "<?php f();\n", 5),
        ("a.ps1", "$x = 1\n", 3),
        ("a.py", "x = 1\n", 3),
        ("a.r", "x <- 1\n", 3),
        ("a.rb", "x = 1\n", 3),
        ("a.rs", "fn f() {}\n", 6),
        ("a.scala", "val x = 1\n", 4),
        ("a.sol", "contract A {}\n", 4),
        ("a.toml", "a = 1\n", 3),
        ("a.xml", "<a/>\n", 3),
        ("a.yaml", "a: 1\n", 3),
        ("a.zig", "const x = 1;\n", 5),
        ("a.fs", "let x = 1\n", 4),
        ("a.fsi", "val x : int\n", 4),
        ("a.bzl", "x = 1\n", 3),
        ("a.ts", "let x: y;\n", 5),
        ("a.tsx", "<a />;\n", 4),
        ("a.swift", "let x = 1\n", 4),
        ("a.pl", "use strict;\nmy $x = 1;\n", 9),
        ("a.m", "#import <A.h>\n@interface A\n@end\n", 5),
        ("a.sql", "SELECT a;\n", 3),
        ("a.ex", "x = 1\n", 3),
        ("a.erl", "-module(a).\n", 6),
        ("a.f90", "program a\nend program a\n", 5),
        ("a.f", "      program a\n      end\n", 3),
        ("a.nix", "{ a = 1; }\n", 6),
        ("a.proto", "syntax = \"proto3\";\n", 6),
        ("a.ads", "package A is\nend A;\n", 6),
        ("a.apex", "class A {}\n", 4),
        ("a.asm", "section .text\nret\n", 3),
        ("a.s", ".globl a\na:\n", 4),
        ("a.lisp", "(a b)\n", 4),
        ("a.dts", "/ { a = <1>; };\n", 10),
        ("a.elm", "x = 1\n", 3),
        ("a.el", "(a b)\n", 4),
        ("a.fish", "echo a\n", 2),
        ("a.gleam", "const a = 1\n", 4),
        ("a.tex", "\\textbf{a}\n", 4),
        ("a.nwk", "(A,B);\n", 6),
        ("a.pas", "program A;\nbegin\nend.\n", 6),
        ("a.qml", "Item {}\n", 3),
        ("a.rkt", "(a b)\n", 4),
        ("a.scm", "(a b)\n", 4),
        ("a.vhdl", "entity A is\nend;\n", 5),
        (".gitignore", "# a\n/b\n!*.c\n", 5),
        (".dockerignore", "a/b\n", 3),
        ("a.svg", "<svg/>\n", 3),
        ("a.xslt", "<a/>\n", 3),
        ("a.plist", "<?xml version=\"1.0\"?>\n<plist/>\n", 11),
        ("a.ilproj", "<a/>\n", 3),
        ("a.jsonc", "// a\n[1]\n", 3),
        ("a.ipynb", "[1]\n", 3),
        ("a.arb", "[1]\n", 3),
        ("a.gradle.kts", "val x = 1\n", 4),
        ("a.ll", "@a = global i32 1 ; b\n", 5),
        ("a.fir", "func.func @f() {\n  return // a\n}\n", 8),
        ("a.mlir", "func.func @f() {\n  return // a\n}\n", 8),
        ("Kconfig", "# a\ncomment \"b c\"\n", 4),
        ("Kconfig.debug", "config A\n\tbool \"b\"\n", 6),
        ("a.frag", "uniform vec2 a; // b\n", 4),
        ("a.vert", "uniform vec2 a; // b\n", 4),
        ("a.mir", "a: 1\n", 3),
        ("a.hlsl", "float4 a; // b\n", 3),
        ("a.cu", "__global__ void f() {}\n", 7),
        ("a.hip", "__global__ void f() {}\n", 7),
        ("a.gd", "var x = 1 # a\n", 4),
        ("a.rst", "a *b c*\n\n.. d\n", 2),
        ("a.ini", "; a\n[b]\nc = d e\n", 6),
        (".editorconfig", "root = true\n", 3),
        ("a.bat", "rem a\nset X=1\n", 4),
        ("go.mod", "module a.b/c // d\n\ngo 1.22\n", 4),
        ("go.sum", "a.b/c v1.0.0 h1:a=\n", 10),
        ("requirements.txt", "a>=2.0 # b\n", 3),
        (
            "a.diff",
            "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a b\n-c d\n+e f\n",
            13,
        ),
        (
            "a.patch",
            "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a b\n-c d\n+e f\n",
            13,
        ),
        ("a.mm", "#import <A.h>\n@interface A\n@end\n", 5),
        ("a.cl", "// a\nkernel void f() {}\n", 7),
        ("b.cl", "kernel void f() {}\n", 7),
        ("a.fixed", "fn f() {}\n", 6),
        ("lit.cfg", "x = 1\n", 3),
        ("lit.local.cfg", "x = 1\n", 3),
    ];
    let failures: Vec<String> = files
        .iter()
        .filter_map(|&(name, source, expected)| {
            let actual = count(name, source);
            (actual != expected.to_string()).then(|| format!("{name}: {actual} != {expected}"))
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

// Counting and comparing tokens

#[test]
fn only_nodes_with_their_own_text_are_counted() {
    // foo ( a , b )
    assert_eq!(count("a.ts", "foo(a,b)"), "6");
    // foo ( a ) ( b )
    assert_eq!(count("a.ts", "foo(a)(b)"), "7");
    assert_eq!(diff("a.ts", "foo(a,b)", "foo(a)(b)"), "+2 -1");
    assert_eq!(count("a.ts", ""), "0");
}

#[test]
fn parents_with_their_own_text_are_counted() {
    // < a b = " x & amp ; y " />, where AttValue has children but also owns x and y.
    assert_eq!(count("a.xml", "<a b=\"x&amp;y\"/>"), "12");
}

#[test]
fn comments_are_not_counted() {
    assert_eq!(count("a.py", "# a comment\nx = 1\n"), "3");
    assert_eq!(diff("a.py", "x = 1  # old\n", "x = 1  # new\n"), "0");
    assert_eq!(diff("a.py", "x = 1\n", "# added\nx = 1\n"), "0");
    assert_eq!(count("a.js", "/* a */ // b\n"), "0");
    assert_eq!(count("a.xml", "<!-- a --><a/>"), count("a.xml", "<a/>"));
    assert_eq!(count("a.md", "<!-- a -->\n"), "0");
    assert_eq!(count("a.md", "<!-- a\n"), "0");
    assert_ne!(count("a.md", "<!-- a --> b\n"), "0");
    assert_ne!(count("a.md", "<p>a</p>\n"), "0");
    // SQL's COMMENT keyword is not a comment: COMMENT ON TABLE a IS 'b' ;
    assert_eq!(count("a.sql", "COMMENT ON TABLE a IS 'b';\n"), "7");
    let latex = |name| format!("\\begin{{{name}}}\na\n\\end{{{name}}}\n");
    assert_eq!(count("a.tex", &latex("comment")), "0");
    // \begin { verbatim } a \end { verbatim }
    assert_eq!(count("a.tex", &latex("verbatim")), "9");
}

#[test]
fn whitespace_between_tokens_is_ignored() {
    let before = "fn f(x: i32) -> i32 {\n    if x > 0 {\n        g(x, 1)\n    } else {\n        0\n    }\n}\n";
    let after = "fn f(x: i32) -> i32 {\n  if x > 0 { g(x,1) } else { 0 }\n}\n";
    assert_eq!(diff("a.rs", before, after), "0");
    assert_eq!(diff("a.ini", "a=b c\n", "a = b c\n"), "0");
}

#[test]
fn whitespace_inside_tokens_is_significant() {
    assert_eq!(diff("a.ini", "a = b c\n", "a = bc\n"), "+1 -1");
    assert_eq!(diff("a.py", "x = \"a b\"\n", "x = \"ab\"\n"), "+1 -1");
}

#[test]
fn whitespace_around_escapes_in_strings_is_significant() {
    assert_eq!(
        diff("a.xml", "<a b='x&amp;y'/>", "<a b='x &amp;y'/>"),
        "+1 -1"
    );
    assert_eq!(
        diff("a.xml", "<a b='x&amp;y'/>", "<a b='x&amp; y'/>"),
        "+1 -1"
    );
    assert_eq!(
        diff("a.xml", "<a b='&lt;&gt;'/>", "<a b='&lt; &gt;'/>"),
        "+1"
    );
    assert_eq!(diff("a.xml", "<a b='&lt;'/>", "<a b=' &lt; '/>"), "+2");
    for (name, before, after) in [
        ("a.cmake", "set(A \"${b}${c}\")\n", "set(A \"${b} ${c}\")\n"),
        ("a.fs", "let x = $\"{b}{c}\"\n", "let x = $\"{b} {c}\"\n"),
        ("a.hcl", "a = \"${b}${c}\"\n", "a = \"${b} ${c}\"\n"),
        (
            "a.dts",
            "/ { a = \"\\n\\n\"; };\n",
            "/ { a = \"\\n \\n\"; };\n",
        ),
        ("a.fish", "a \"$b$c\"\n", "a \"$b $c\"\n"),
        ("a.gd", "var x = \"\\n\\n\"\n", "var x = \"\\n \\n\"\n"),
        (
            "a.mlir",
            "\"a\"() {b = \"\\n\\n\"} : () -> ()\n",
            "\"a\"() {b = \"\\n \\n\"} : () -> ()\n",
        ),
        ("a.lisp", "(a \"~a~a\")\n", "(a \"~a ~a\")\n"),
        ("a.lua", "x = \"\\n\\n\"\n", "x = \"\\n \\n\"\n"),
        ("a.md", "*a*`b`\n", "*a* `b`\n"),
        ("a.ml", "let x = \"\\n\\n\"\n", "let x = \"\\n \\n\"\n"),
        ("a.py", "x = \"\\n\\n\"\n", "x = \"\\n \\n\"\n"),
        ("a.r", "x <- \"\\n\\n\"\n", "x <- \"\\n \\n\"\n"),
        ("a.rkt", "(a \"\\n\\n\")\n", "(a \"\\n \\n\")\n"),
        ("a.scm", "(a \"\\n\\n\")\n", "(a \"\\n \\n\")\n"),
        ("a.toml", "a = \"\\n\\n\"\n", "a = \"\\n \\n\"\n"),
        ("a.yaml", "a: \"\\n\\n\"\n", "a: \"\\n \\n\"\n"),
    ] {
        assert_eq!(diff(name, before, after), "+1", "{name}");
    }
}

#[test]
fn whitespace_around_code_without_its_own_node_is_ignored() {
    // Adjacent strings are joined, so the space between them is not part of either.
    assert_eq!(
        diff("a.py", "x = \"a\" \"b\"\n", "x = \"a\"   \"b\"\n"),
        "0"
    );
    assert_eq!(
        diff("a.dart", "var x = 'a' 'b';\n", "var x = 'a'   'b';\n"),
        "0"
    );
    assert_eq!(diff("a.tex", "a b\n", "a\n  b\n"), "0");
    // These grammars have nodes for line breaks.
    for (name, before, after) in [
        ("a.asm", "ret\nret\n", "ret\n\n\nret\n"),
        ("a.dockerfile", "FROM a\nRUN b\n", "FROM a\n\n\nRUN b\n"),
        ("a.fish", "a\nb\n", "a\n\n\nb\n"),
        ("a.matlab", "a\nb\n", "a\n\n\nb\n"),
        (".gitignore", "a\nb\n", "a  \n\n\nb\n"),
    ] {
        assert_eq!(diff(name, before, after), "0", "{name}");
    }
    // These grammars have no nodes for the ; and \.
    assert_eq!(diff("a.matlab", "x = [1;2];\n", "x = [1;\n  2];\n"), "0");
    assert_eq!(diff("a.sh", "a \\\n  b\n", "a \\\n      b\n"), "0");
}

#[test]
fn inserting_a_statement_counts_only_that_statement() {
    let (before, after) = ("a = 1\nc = 3\n", "a = 1\nb = 2\nc = 3\n");
    assert_eq!(diff("a.py", before, after), "+3");
    assert_eq!(diff("a.py", after, before), "-3");
}

#[test]
fn moving_a_statement_counts_it_once_each_way() {
    assert_eq!(
        diff("a.py", "a = 1\nb = 2\nc = 3\n", "b = 2\nc = 3\na = 1\n"),
        "+3 -3"
    );
}

#[test]
fn wrapping_code_counts_only_the_wrapper() {
    // if ( c ) { }
    assert_eq!(
        diff("a.ts", "foo(a, b);\n", "if (c) {\n  foo(a, b);\n}\n"),
        "+6"
    );
}

#[test]
fn many_comments_are_fast() {
    let start = Instant::now();
    assert_eq!(count("a.py", &"# a\n".repeat(50_000)), "0");
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn deep_nesting_is_fast() {
    let depth = 20_000;
    let nested = |value| format!("{}{value}{}", "[".repeat(depth), "]".repeat(depth));
    let start = Instant::now();
    assert_eq!(diff("a.json", &nested("1"), &nested("2")), "+1 -1");
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "took {:?}",
        start.elapsed()
    );
}
