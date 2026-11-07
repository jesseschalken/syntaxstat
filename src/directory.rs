use std::collections::BTreeSet;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use crate::compare_sources;
use crate::detection::LanguageDetector;
use crate::language::SourceLanguage;

enum Change {
    Counted(i128),
    Skipped(&'static str),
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
            let path = root.join(&relative);
            let kind = entry
                .file_type()
                .map_err(|error| format!("cannot inspect '{}': {error}", path.display()))?;
            if kind.is_dir() {
                pending.push(relative);
            } else if kind.is_file() {
                files.insert(relative);
            } else if kind.is_symlink() {
                // Git's --symlinks mode can link individual files to the worktree.
                // Do not follow directory symlinks, which could create cycles.
                let target = fs::metadata(&path).map_err(|error| {
                    format!("cannot inspect symlink '{}': {error}", path.display())
                })?;
                if target.is_file() {
                    files.insert(relative);
                } else if !target.is_dir() {
                    return Err(format!("unsupported symlink target: '{}'", path.display()));
                }
            } else {
                // Avoid opening devices or FIFOs as if they were source files.
                return Err(format!(
                    "unsupported filesystem entry: '{}'",
                    path.display()
                ));
            }
        }
    }
    Ok(files)
}

fn read_file(root: &Path, relative: &Path, present: bool) -> Result<Option<Vec<u8>>, String> {
    if !present {
        return Ok(None);
    }
    let path = root.join(relative);
    fs::read(&path)
        .map(Some)
        .map_err(|error| format!("cannot read '{}': {error}", path.display()))
}

fn display_path(path: &Path) -> String {
    let name = path
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    if name.chars().any(char::is_control) {
        format!("{name:?}")
    } else {
        name
    }
}

pub fn compare(
    before: &Path,
    after: &Path,
    language: Option<SourceLanguage>,
) -> Result<String, String> {
    let before_files = files(before)?;
    let after_files = files(after)?;
    let paths: BTreeSet<_> = before_files.union(&after_files).collect();
    let detector = LanguageDetector::bundled()?;
    let mut rows = Vec::new();
    let mut total = 0;
    let mut skipped = 0;
    for relative in paths {
        let before = read_file(before, relative, before_files.contains(relative))?;
        let after = read_file(after, relative, after_files.contains(relative))?;
        if before == after {
            continue;
        }
        let before_text = before.as_deref().map(std::str::from_utf8).transpose();
        let after_text = after.as_deref().map(std::str::from_utf8).transpose();
        let contains_nul = before
            .iter()
            .chain(after.iter())
            .any(|bytes| bytes.contains(&0));
        let change = match (before_text, after_text) {
            (Ok(before_text), Ok(after_text)) if !contains_nul => {
                match compare_sources(
                    &detector,
                    language,
                    relative,
                    relative,
                    before_text,
                    after_text,
                )? {
                    Some(delta) => Change::Counted(delta),
                    None => Change::Skipped("unsupported language"),
                }
            }
            _ => Change::Skipped("binary or non-UTF-8"),
        };
        match &change {
            Change::Counted(delta) => total += delta,
            Change::Skipped(_) => skipped += 1,
        }
        rows.push((display_path(relative), change));
    }
    rows.sort_by(|(left, _), (right, _)| left.cmp(right));
    let width = rows
        .iter()
        .map(|(name, _)| name.chars().count())
        .max()
        .unwrap_or(0);
    let mut output = String::new();
    for (name, change) in &rows {
        let value = match change {
            Change::Counted(delta) => format!("{delta:+}"),
            Change::Skipped(reason) => format!("skipped ({reason})"),
        };
        writeln!(output, " {name:width$} | {value}").unwrap();
    }
    write!(
        output,
        " {} file{} changed, {total:+} nodes total",
        rows.len(),
        if rows.len() == 1 { "" } else { "s" }
    )
    .unwrap();
    if skipped > 0 {
        write!(output, " ({skipped} skipped)").unwrap();
    }
    output.push('\n');
    Ok(output)
}
