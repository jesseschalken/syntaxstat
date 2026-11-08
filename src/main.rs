mod detection;
mod detection_rules;
mod directory;

use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use tree_sitter::{Language, Parser};

const USAGE: &str = "usage: astsizediff [--] BEFORE AFTER
       astsizediff [--] PATH OLD_FILE OLD_HEX OLD_MODE NEW_FILE NEW_HEX NEW_MODE [NEW_PATH RENAME_INFO]";

fn compare() -> Result<String, String> {
    let mut args = env::args_os().skip(1).peekable();
    if args.peek().is_some_and(|arg| arg == "--") {
        args.next();
    } else if let Some(arg) = args
        .peek()
        .filter(|arg| arg.to_string_lossy().starts_with('-'))
    {
        return Err(format!(
            "unexpected option '{}'; {USAGE}",
            arg.to_string_lossy()
        ));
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
        _ => return Err(USAGE.into()),
    };

    let before_directory = before.is_dir();
    if before_directory != after.is_dir() {
        return Err("both paths must be directories for a directory comparison".into());
    }
    if before_directory {
        return directory::compare(before, after);
    }
    let before_source = read_source(before)?;
    let after_source = read_source(after)?;
    let delta = compare_sources(
        before_name,
        after_name,
        before_source.as_deref(),
        after_source.as_deref(),
    )?;
    Ok(match delta {
        Some(delta) => format!("{}\n", format_delta(delta)),
        None => "~unsupported file type~\n".into(),
    })
}

fn format_delta(delta: i128) -> String {
    if delta != 0 && io::stdout().is_terminal() {
        format!("\x1b[{}m{delta:+}\x1b[0m", if delta > 0 { 32 } else { 31 })
    } else {
        format!("{delta:+}")
    }
}

fn read_source(path: &Path) -> Result<Option<String>, String> {
    // Git for Windows' shell can translate /dev/null to the NUL device.
    if path == Path::new("/dev/null")
        || (cfg!(windows)
            && path.to_str().is_some_and(|name| {
                name.strip_suffix(':')
                    .unwrap_or(name)
                    .eq_ignore_ascii_case("nul")
            }))
    {
        return Ok(None);
    }
    String::from_utf8(read_file(path)?)
        .map(Some)
        .map_err(|error| format!("'{}' is not UTF-8 source: {error}", path.display()))
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("cannot read '{}': {error}", path.display()))
}

fn count_nodes(source: Option<&str>, language: &Language) -> Result<usize, String> {
    let Some(source) = source else {
        return Ok(0);
    };
    let mut parser = Parser::new();
    parser
        .set_language(language)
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
                | "multiline_comment"
                | "documentation_comment"
                | "documentation_block_comment"
                | "bracket_comment"
                | "js_comment"
                | "inline_preproc_comment"
                | "multiline_preproc_comment"
                | "pod"
                | "marginalia"
                | "html_comment"
                | "xml_comment"
                | "Comment"
                | "haddock"
                | "xml_doc"
                | "dis_expr"
        ) || (node.kind() == "prolog"
            && node
                .children(&mut node.walk())
                .all(|child| child.kind() == "Comment"))
            || (node.kind() == "html_block"
                && source.get(node.byte_range()).is_some_and(|text| {
                    text.trim_start()
                        .strip_prefix("<!--")
                        .is_some_and(|comment| {
                            comment
                                .find("-->")
                                .is_none_or(|end| comment[end + 3..].trim().is_empty())
                        })
                }));
        if !is_comment {
            count += 1;
            if cursor.goto_first_child() {
                continue;
            }
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return Ok(count);
            }
        }
    }
}

fn compare_sources(
    before_name: &Path,
    after_name: &Path,
    before_source: Option<&str>,
    after_source: Option<&str>,
) -> Result<Option<i128>, String> {
    let before_language = detection::detect(before_name, before_source.unwrap_or_default());
    let after_language = detection::detect(after_name, after_source.unwrap_or_default());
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

fn main() -> ExitCode {
    #[cfg(windows)]
    if io::stdout().is_terminal() {
        let _ = anstyle_query::windows::enable_ansi_colors();
    }
    match compare().and_then(|output| {
        io::stdout()
            .lock()
            .write_all(output.as_bytes())
            .map_err(|error| format!("cannot write output: {error}"))
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("astsizediff: {error}");
            ExitCode::from(2)
        }
    }
}
