mod detection_rules;

use std::{
    collections::BTreeSet,
    env,
    error::Error,
    fmt::Write as _,
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
};

use tree_sitter::{Language, Parser};

const USAGE: &str = "usage: astsizediff [--] BEFORE AFTER
       astsizediff [--] PATH OLD_FILE OLD_HEX OLD_MODE NEW_FILE NEW_HEX NEW_MODE [NEW_PATH RENAME_INFO]";

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn compare(before: &Path, after: &Path, before_name: &Path, after_name: &Path) -> Result<String> {
    let before_directory = before.is_dir();
    let _ = before_directory != after.is_dir()
        && return Err("both paths must be directories for a directory comparison".into());
    if before_directory {
        return compare_directories(before, after);
    }
    compare_sources(
        before_name,
        after_name,
        read_source(before)?.as_deref(),
        read_source(after)?.as_deref(),
    )
    .map(|delta| delta.map_or("~unsupported file type~".into(), format_delta) + "\n")
}

fn format_delta(delta: i128) -> String {
    if delta == 0 {
        "0".into()
    } else if io::stdout().is_terminal() {
        format!("\x1b[{}m{delta:+}\x1b[0m", 31 + (delta > 0) as u8)
    } else {
        format!("{delta:+}")
    }
}

fn read_source(path: &Path) -> Result<Option<String>> {
    // Git for Windows' shell can translate /dev/null to the NUL device.
    let name = path.as_os_str();
    Ok(if path == "/dev/null"
        || cfg!(windows) && (name.eq_ignore_ascii_case("nul") || name.eq_ignore_ascii_case("nul:"))
    {
        None
    } else {
        Some(String::from_utf8(fs::read(path)?)?)
    })
}

fn count_nodes(source: Option<&str>, language: &Language) -> Result<usize> {
    let Some(source) = source else {
        return Ok(0);
    };
    let mut parser = Parser::new();
    parser.set_language(language)?;
    let tree = parser
        .parse(source, None)
        .ok_or("could not parse source")?;

    // Skip entire comment subtrees, including documentation and reader comments.
    // A cursor traverses the tree without recursive Rust calls.
    let mut cursor = tree.walk();
    let mut count = 0;
    loop {
        let node = cursor.node();
        let kind = node.kind();
        // SQL's COMMENT keyword is code, even though its node has this suffix.
        let is_comment = kind.ends_with("_comment") && kind != "keyword_comment"
            || matches!(
                kind,
                "comment" | "pod" | "marginalia" | "Comment" | "haddock" | "xml_doc" | "dis_expr"
            )
            || kind == "prolog"
                && node
                    .children(&mut node.walk())
                    .all(|child| child.kind() == "Comment")
            || kind == "html_block"
                && source.get(node.byte_range()).is_some_and(|text| {
                    let text = text.trim_start();
                    text.starts_with("<!--")
                        && text
                            .split_once("-->")
                            .is_none_or(|(_, rest)| rest.trim().is_empty())
                });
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
) -> Result<Option<i128>> {
    let before_language = detection_rules::detect(before_name, before_source.unwrap_or_default());
    let Some(after_language) =
        detection_rules::detect(after_name, after_source.unwrap_or_default()).or(before_language)
    else {
        return Ok(None);
    };
    let before = count_nodes(before_source, before_language.unwrap_or(after_language))?;
    Ok(Some(
        count_nodes(after_source, after_language)? as i128 - before as i128,
    ))
}

fn files(root: &Path) -> Result<BTreeSet<PathBuf>> {
    let mut files = BTreeSet::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        let directory = root.join(&relative);
        for entry in fs::read_dir(&directory)? {
            let entry = entry?;
            let relative = relative.join(entry.file_name());
            let path = entry.path();
            let mut kind = entry.file_type()?;
            let symlink = kind.is_symlink();
            if symlink {
                // Git's --symlinks mode can link individual files to the worktree.
                // Do not follow directory symlinks, which could create cycles.
                kind = fs::metadata(&path)?.file_type();
            }
            if kind.is_dir() {
                if !symlink {
                    pending.push(relative);
                }
                continue;
            }
            if !kind.is_file() {
                // Avoid opening devices or FIFOs as if they were source files.
                return Err(format!(
                    "unsupported {}: '{}'",
                    if symlink { "symlink target" } else { "filesystem entry" },
                    path.display()
                )
                .into());
            }
            files.insert(relative);
        }
    }
    Ok(files)
}

fn compare_directories(before: &Path, after: &Path) -> Result<String> {
    let before_files = files(before)?;
    let after_files = files(after)?;
    let mut rows = Vec::new();
    let mut width = 0;
    let mut total = 0;
    let mut skipped = 0;
    for relative in before_files.union(&after_files) {
        let before = before_files
            .contains(relative)
            .then(|| fs::read(before.join(relative)))
            .transpose()?;
        let after = after_files
            .contains(relative)
            .then(|| fs::read(after.join(relative)))
            .transpose()?;
        if before == after {
            continue;
        }
        let mut name = relative
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        if name.chars().any(char::is_control) {
            name = format!("{name:?}");
        }
        width = width.max(name.chars().count());
        rows.push((
            name,
            match if let [Ok(before_text), Ok(after_text)] = [before.as_deref(), after.as_deref()]
                .map(|bytes| bytes.map(std::str::from_utf8).transpose())
                && !before_text
                    .into_iter()
                    .chain(after_text)
                    .any(|s| s.contains('\0'))
            {
                compare_sources(relative, relative, before_text, after_text)?
                    .ok_or("unsupported language")
            } else {
                Err("binary or non-UTF-8")
            } {
                Ok(delta) => {
                    total += delta;
                    format_delta(delta)
                }
                Err(reason) => {
                    skipped += 1;
                    format!("skipped ({reason})")
                }
            },
        ));
    }
    let mut output = String::new();
    for (name, value) in &rows {
        writeln!(output, " {name:width$} | {value}")?;
    }
    writeln!(
        output,
        " {} file{} changed, {} nodes total{}",
        rows.len(),
        if rows.len() == 1 { "" } else { "s" },
        format_delta(total),
        if skipped > 0 {
            format!(" ({skipped} skipped)")
        } else {
            String::new()
        }
    )?;
    Ok(output)
}

fn main() -> Result<()> {
    #[cfg(windows)]
    if io::stdout().is_terminal() {
        let _ = anstyle_query::windows::enable_ansi_colors();
    }

    let args: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    let args = match args.as_slice() {
        [arg, rest @ ..] if arg == "--" => rest,
        [arg, ..] if arg.to_string_lossy().starts_with('-') => return Err(
            format!("unexpected option '{}'; {USAGE}", arg.to_string_lossy()).into()
        ),
        args => args,
    };
    let (before, after, before_name, after_name) = match args {
        [before, after] => (before, after, before, after),
        [path, before, _, _, after, _, _] => (before, after, path, path),
        [path, before, _, _, after, _, _, new_path, _] => (before, after, path, new_path),
        [path] => return Err(
            format!(
                "cannot compare unmerged path '{}' without before/after files",
                path.display()
            )
            .into()
        ),
        _ => return Err(USAGE.into()),
    };

    io::stdout()
        .lock()
        .write_all(compare(before, after, before_name, after_name)?.as_bytes())?;
    Ok(())
}
