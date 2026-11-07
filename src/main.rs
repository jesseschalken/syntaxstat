mod detection;
mod directory;
mod language;

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use detection::LanguageDetector;
use language::SourceLanguage;
use tree_sitter::Parser;

const HELP: &str = "git-ast-count - report the signed change in syntax tree node count

USAGE:
    git-ast-count [--language LANGUAGE] BEFORE AFTER
    git-ast-count [--language LANGUAGE] BEFORE_DIR AFTER_DIR
    git-ast-count [--language LANGUAGE] PATH OLD_FILE OLD_HEX OLD_MODE NEW_FILE NEW_HEX NEW_MODE [NEW_PATH RENAME_INFO]

LANGUAGES:
    rust, python, javascript (including JSX), typescript, tsx, json, c, cpp, go
    fsharp (f#), fsharp-signature, csharp (c#), clojure, scala, kotlin, java
    xml, yaml, toon, ocaml, ocaml-interface, haskell, starlark

Language is detected from the original filename, with first-line fallback.
Metadata content rules resolve ambiguous extensions. Use --language to override.
Use -- before filenames that begin with a dash.

Output is AFTER minus BEFORE, e.g. +12, -4, or +0, followed by a newline.
Tree-sitter nodes include the root, punctuation, and error-recovery nodes.
Comments and their children are excluded. /dev/null means zero nodes.
Two directories produce a per-file report and a signed total. Identical files
are omitted; changed unsupported or binary files are marked as skipped.
Successful comparisons exit with 0; errors exit with 2.

OPTIONS:
    -l, --language LANGUAGE    Override the grammar for all input files
    -h, --help                 Show this help
    -V, --version              Show the version
";

struct Comparison {
    before: PathBuf,
    after: PathBuf,
    before_name: PathBuf,
    after_name: PathBuf,
    language: Option<SourceLanguage>,
}

enum Command {
    Compare(Comparison),
    Help,
    Version,
}

fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Command, String> {
    let mut args = args.into_iter().peekable();
    let mut language = None;
    while let Some(arg) = args.peek() {
        if arg == "--" {
            args.next();
            break;
        }
        if arg == "--help" || arg == "-h" {
            return Ok(Command::Help);
        }
        if arg == "--version" || arg == "-V" {
            return Ok(Command::Version);
        }
        if arg == "--language" || arg == "-l" {
            args.next();
            let value = args.next().ok_or("--language requires a language name")?;
            let value = value.to_str().ok_or("language name must be valid UTF-8")?;
            language = Some(SourceLanguage::from_name(value)?);
        } else {
            if arg.to_string_lossy().starts_with('-') {
                return Err(format!(
                    "unknown option: {} (see --help)",
                    arg.to_string_lossy()
                ));
            }
            break;
        }
    }

    let paths: Vec<PathBuf> = args.map(PathBuf::from).collect();
    let (before, after, before_name, after_name) = match paths.as_slice() {
        [before, after] => (before, after, before, after),
        [path, before, _, _, after, _, _] => (before, after, path, path),
        [path, before, _, _, after, _, _, new_path, _] => (before, after, path, new_path),
        [path] => {
            return Err(format!(
                "cannot compare unmerged path '{}' without before/after files",
                path.display()
            ));
        }
        _ => {
            return Err(
                "expected two filenames or Git's seven (or nine rename) arguments; see --help"
                    .into(),
            );
        }
    };

    Ok(Command::Compare(Comparison {
        before: before.clone(),
        after: after.clone(),
        before_name: before_name.clone(),
        after_name: after_name.clone(),
        language,
    }))
}

fn is_missing(path: &Path) -> bool {
    // Git for Windows' shell can translate /dev/null to the NUL device.
    path == Path::new("/dev/null")
        || (cfg!(windows)
            && path.to_str().is_some_and(|name| {
                name.eq_ignore_ascii_case("nul") || name.eq_ignore_ascii_case("nul:")
            }))
}

fn read_source(path: &Path) -> Result<Option<String>, String> {
    if is_missing(path) {
        return Ok(None);
    }
    let source =
        fs::read(path).map_err(|error| format!("cannot read '{}': {error}", path.display()))?;
    let source = String::from_utf8(source)
        .map_err(|error| format!("'{}' is not UTF-8 source: {error}", path.display()))?;
    Ok(Some(source))
}

fn count_nodes(source: Option<&str>, language: SourceLanguage) -> Result<usize, String> {
    let Some(source) = source else {
        return Ok(0);
    };
    let mut parser = Parser::new();
    parser
        .set_language(&language.grammar())
        .map_err(|error| format!("cannot load grammar: {error}"))?;
    let tree = parser.parse(source, None).ok_or("could not parse source")?;

    // Skip entire comment subtrees, including documentation and reader comments.
    // A cursor traverses the tree without recursive Rust calls.
    let mut cursor = tree.walk();
    let mut count = 0;
    loop {
        let node = cursor.node();
        let is_comment = matches!(
            node.kind(),
            "comment"
                | "line_comment"
                | "block_comment"
                | "html_comment"
                | "xml_comment"
                | "Comment"
                | "haddock"
                | "xml_doc"
                | "dis_expr"
        ) || (node.kind() == "prolog"
            && node
                .children(&mut node.walk())
                .all(|child| child.kind() == "Comment"));
        if !is_comment {
            count += 1;
            if cursor.goto_first_child() {
                continue;
            }
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return Ok(count);
            }
        }
    }
}

fn compare_sources(
    detector: &LanguageDetector,
    language: Option<SourceLanguage>,
    before_name: &Path,
    after_name: &Path,
    before_source: Option<&str>,
    after_source: Option<&str>,
) -> Result<Option<i128>, String> {
    let before_language =
        language.or_else(|| detector.detect(before_name, before_source.unwrap_or_default()));
    let after_language =
        language.or_else(|| detector.detect(after_name, after_source.unwrap_or_default()));
    let Some(before_language) = before_language.or(after_language) else {
        return Ok(None);
    };
    let after_language = after_language.unwrap_or(before_language);
    let before = count_nodes(before_source, before_language)
        .map_err(|error| format!("'{}': {error}", before_name.display()))?;
    let after = count_nodes(after_source, after_language)
        .map_err(|error| format!("'{}': {error}", after_name.display()))?;
    Ok(Some(after as i128 - before as i128))
}

fn compare(comparison: Comparison) -> Result<String, String> {
    let before_directory = comparison.before.is_dir();
    let after_directory = comparison.after.is_dir();
    if before_directory || after_directory {
        if !before_directory || !after_directory {
            return Err("both paths must be directories for a directory comparison".into());
        }
        return directory::compare(&comparison.before, &comparison.after, comparison.language);
    }
    let before_source = read_source(&comparison.before)?;
    let after_source = read_source(&comparison.after)?;
    let detector = LanguageDetector::bundled()?;
    let delta = compare_sources(
        &detector,
        comparison.language,
        &comparison.before_name,
        &comparison.after_name,
        before_source.as_deref(),
        after_source.as_deref(),
    )?.ok_or_else(|| format!(
        "unsupported file type for '{}'; select a supported grammar with --language (see --help)",
        comparison.before_name.display()
    ))?;
    Ok(format!("{delta:+}\n"))
}

fn run() -> Result<(), String> {
    let output = match parse_args(env::args_os().skip(1))? {
        Command::Help => HELP.to_owned(),
        Command::Version => format!("git-ast-count {}\n", env!("CARGO_PKG_VERSION")),
        Command::Compare(comparison) => compare(comparison)?,
    };
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .map_err(|error| format!("cannot write output: {error}"))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("git-ast-count: {error}");
            ExitCode::from(2)
        }
    }
}
