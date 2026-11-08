mod detection_rules;

use std::{
    collections::BTreeSet,
    env,
    fmt::Write as _,
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use tree_sitter::{Language, Parser};

const USAGE: &str = "usage: astsizediff [--] BEFORE AFTER
       astsizediff [--] PATH OLD_FILE OLD_HEX OLD_MODE NEW_FILE NEW_HEX NEW_MODE [NEW_PATH RENAME_INFO]";

fn compare() -> Result<String, String> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let args = match args.as_slice() {
        [arg, rest @ ..] if arg == Path::new("--") => rest,
        [arg, ..] if arg.to_string_lossy().starts_with('-') => {
            return Err(format!(
                "unexpected option '{}'; {USAGE}",
                arg.to_string_lossy()
            ));
        }
        args => args,
    };

    let (before, after, before_name, after_name) = match args {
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
        return compare_directories(before, after);
    }
    let before_source = read_source(before)?;
    let after_source = read_source(after)?;
    compare_sources(
        before_name,
        after_name,
        before_source.as_deref(),
        after_source.as_deref(),
    )
    .map(|delta| match delta {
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
        let kind = node.kind();
        // SQL's COMMENT keyword is code, even though its node has this suffix.
        let is_comment = (kind.ends_with("_comment") && kind != "keyword_comment")
            || matches!(
                kind,
                "comment" | "pod" | "marginalia" | "Comment" | "haddock" | "xml_doc" | "dis_expr"
            )
            || (kind == "prolog"
                && node
                    .children(&mut node.walk())
                    .all(|child| child.kind() == "Comment"))
            || (kind == "html_block"
                && source.get(node.byte_range()).is_some_and(|text| {
                    text.trim_start()
                        .strip_prefix("<!--")
                        .is_some_and(|comment| {
                            comment
                                .split_once("-->")
                                .is_none_or(|(_, rest)| rest.trim().is_empty())
                        })
                }));
        count += (!is_comment) as usize;
        if !is_comment && cursor.goto_first_child() {
            continue;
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
    let before_language = detection_rules::detect(before_name, before_source.unwrap_or_default());
    let after_language = detection_rules::detect(after_name, after_source.unwrap_or_default());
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

fn files(root: &Path) -> Result<BTreeSet<PathBuf>, String> {
    let mut files = BTreeSet::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        let directory = root.join(&relative);
        let entries = fs::read_dir(&directory)
            .map_err(|error| format!("cannot read directory '{}': {error}", directory.display()))?;
        for entry in entries {
            let entry = entry.map_err(|error| {
                format!("cannot read entry in '{}': {error}", directory.display())
            })?;
            let relative = relative.join(entry.file_name());
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|error| format!("cannot inspect '{}': {error}", path.display()))?;
            if kind.is_dir() {
                pending.push(relative);
                continue;
            }
            if kind.is_symlink() {
                // Git's --symlinks mode can link individual files to the worktree.
                // Do not follow directory symlinks, which could create cycles.
                let target = fs::metadata(&path).map_err(|error| {
                    format!("cannot inspect symlink '{}': {error}", path.display())
                })?;
                if target.is_dir() {
                    continue;
                }
                if !target.is_file() {
                    return Err(format!("unsupported symlink target: '{}'", path.display()));
                }
            } else if !kind.is_file() {
                // Avoid opening devices or FIFOs as if they were source files.
                return Err(format!(
                    "unsupported filesystem entry: '{}'",
                    path.display()
                ));
            }
            files.insert(relative);
        }
    }
    Ok(files)
}

fn compare_directories(before: &Path, after: &Path) -> Result<String, String> {
    let before_files = files(before)?;
    let after_files = files(after)?;
    let read = |root: &Path, files: &BTreeSet<PathBuf>, relative: &Path| {
        files
            .contains(relative)
            .then(|| read_file(&root.join(relative)))
            .transpose()
    };
    let mut rows = Vec::new();
    let mut total = 0;
    let mut skipped = 0;
    for relative in before_files.union(&after_files) {
        let before = read(before, &before_files, relative)?;
        let after = read(after, &after_files, relative)?;
        if before == after {
            continue;
        }
        let change = match [before.as_deref(), after.as_deref()]
            .map(|bytes| bytes.map(std::str::from_utf8).transpose())
        {
            [Ok(before_text), Ok(after_text)]
                if !before_text
                    .into_iter()
                    .chain(after_text)
                    .any(|s| s.contains('\0')) =>
            {
                compare_sources(relative, relative, before_text, after_text)?
                    .ok_or("unsupported language")
            }
            _ => Err("binary or non-UTF-8"),
        };
        let value = match change {
            Ok(delta) => {
                total += delta;
                format_delta(delta)
            }
            Err(reason) => {
                skipped += 1;
                format!("skipped ({reason})")
            }
        };
        let name = relative
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        rows.push((
            if name.chars().any(char::is_control) {
                format!("{name:?}")
            } else {
                name
            },
            value,
        ));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let width = rows
        .iter()
        .map(|(name, _)| name.chars().count())
        .max()
        .unwrap_or(0);
    let mut output = String::new();
    for (name, value) in &rows {
        writeln!(output, " {name:width$} | {value}").unwrap();
    }
    write!(
        output,
        " {} file{} changed, {} nodes total",
        rows.len(),
        if rows.len() == 1 { "" } else { "s" },
        format_delta(total)
    )
    .unwrap();
    if skipped > 0 {
        write!(output, " ({skipped} skipped)").unwrap();
    }
    output.push('\n');
    Ok(output)
}

fn main() -> ExitCode {
    #[cfg(windows)]
    if io::stdout().is_terminal() {
        let _ = anstyle_query::windows::enable_ansi_colors();
    }
    if let Err(error) = compare().and_then(|output| {
        io::stdout()
            .lock()
            .write_all(output.as_bytes())
            .map_err(|error| format!("cannot write output: {error}"))
    }) {
        eprintln!("astsizediff: {error}");
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    }
}
