mod detection_rules;
mod diff;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    env,
    error::Error,
    fmt, fs,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
};

use diff::{Delta, diff_trees};
use ignore::WalkBuilder;
use rayon::prelude::*;
use tree_sitter::{Language, Node, Parser, Tree};

const USAGE: &str = "usage: astsizediff [--summary | --oneline] [--net] [--] [PATH [PATH]]
       astsizediff [OPTIONS] [--] PATH OLD_FILE OLD_HEX OLD_MODE NEW_FILE NEW_HEX NEW_MODE [NEW_PATH RENAME_INFO]";

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

#[derive(Clone)]
enum Source {
    File(PathBuf),
    /// The contents of stdin.
    Stdin(String),
}

impl Source {
    /// Reads the contents, or returns `None` for something other than a regular file.
    fn load(&self) -> Result<Option<Vec<u8>>> {
        Ok(match self {
            Source::Stdin(text) => Some(text.clone().into_bytes()),
            Source::File(path) => fs::metadata(path)?
                .is_file()
                .then(|| fs::read(path))
                .transpose()?,
        })
    }

    fn is_dir(&self) -> bool {
        matches!(self, Source::File(path) if path.is_dir())
    }
}

/// Whether the path stands for a missing file, as Git passes for added and deleted files.
fn is_null(path: &Path) -> bool {
    // Git for Windows' shell can translate /dev/null to the NUL device.
    let name = path.as_os_str();
    path == "/dev/null"
        || cfg!(windows) && (name.eq_ignore_ascii_case("nul") || name.eq_ignore_ascii_case("nul:"))
}

struct Format {
    /// Print plain node counts rather than changes.
    count: bool,
    net: bool,
    color: bool,
}

impl Format {
    fn value(&self, value: Option<Delta>) -> String {
        let Some(Delta { added, removed }) = value else {
            return "<unsupported>".into();
        };
        if self.count {
            return added.to_string();
        }
        let paint = |sign: char, amount: u64, color: u8| {
            if self.color {
                format!("\x1b[{color}m{sign}{amount}\x1b[0m")
            } else {
                format!("{sign}{amount}")
            }
        };
        let mut parts = Vec::new();
        if self.net {
            if added > removed {
                parts.push(paint('+', added - removed, 32));
            } else if removed > added {
                parts.push(paint('-', removed - added, 31));
            }
        } else {
            if added > 0 {
                parts.push(paint('+', added, 32));
            }
            if removed > 0 {
                parts.push(paint('-', removed, 31));
            }
        }
        if parts.is_empty() {
            "0".into()
        } else {
            parts.join(" ")
        }
    }
}

/// A file being compared: its name for language detection, and its contents if it is a
/// regular file.
type Side<'a> = Option<(&'a Path, Option<Vec<u8>>)>;

/// Returns `None` if the file is unsupported, or `Some(None)` if it is missing.
fn load_text(side: Side<'_>) -> Option<Option<(&Path, String)>> {
    let Some((name, bytes)) = side else {
        return Some(None);
    };
    let text = String::from_utf8(bytes?)
        .ok()
        .filter(|s| !s.contains('\0'))?;
    Some(Some((name, text)))
}

fn parse(source: &str, language: &Language) -> Tree {
    let mut parser = Parser::new();
    parser
        .set_language(language)
        .expect("grammars should be compatible with the tree-sitter version");
    parser
        .parse(source, None)
        .expect("parsing only fails without a language or when cancelled")
}

fn measure(before: Side, after: Side) -> Result<Option<Delta>> {
    let (Some(before), Some(after)) = (load_text(before), load_text(after)) else {
        return Ok(None);
    };
    let detect = |side: &Option<(&Path, String)>| -> Result<Option<Language>> {
        Ok(match side {
            Some((name, text)) => detection_rules::detect(name, text)?,
            None => None,
        })
    };
    let (before_language, after_language) = (detect(&before)?, detect(&after)?);
    let Some(after_language) = after_language.or(before_language.clone()) else {
        return Ok(None);
    };
    let before_language = before_language.unwrap_or(after_language.clone());
    let before = before
        .as_ref()
        .map(|(_, text)| (parse(text, &before_language), text.as_str()));
    let after = after
        .as_ref()
        .map(|(_, text)| (parse(text, &after_language), text.as_str()));
    fn side<'a>(side: &'a Option<(Tree, &'a str)>) -> Option<(Node<'a>, &'a str)> {
        side.as_ref().map(|(tree, text)| (tree.root_node(), *text))
    }
    Ok(Some(diff_trees(side(&before), side(&after))))
}

/// The files under a directory, relative to it, leaving out files ignored by Git.
fn walk(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in WalkBuilder::new(root)
        .hidden(false)
        // Git's own directory is not part of the working tree.
        .filter_entry(|entry| entry.file_name() != ".git")
        .build()
    {
        let entry = entry?;
        if !entry.file_type().is_some_and(|t| t.is_dir()) {
            let relative = entry.path().strip_prefix(root);
            files.push(
                relative
                    .expect("entries should be under the root")
                    .to_owned(),
            );
        }
    }
    Ok(files)
}

/// The files of a directory, or a virtual directory holding only the given file under `name`.
fn listing(source: &Source, name: &Path) -> Result<BTreeMap<PathBuf, Source>> {
    Ok(match source {
        Source::File(path) if is_null(path) => BTreeMap::new(),
        Source::File(path) if path.is_dir() => walk(path)?
            .into_iter()
            .map(|relative| (relative.clone(), Source::File(path.join(relative))))
            .collect(),
        _ => BTreeMap::from([(name.to_owned(), source.clone())]),
    })
}

fn display_name(path: &Path) -> String {
    let name = path
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/");
    if name.chars().any(char::is_control) {
        format!("{name:?}")
    } else {
        name
    }
}

/// Finds files that are only in `before` and have exactly the same contents as a file that is
/// only in `after`, returning their old and new paths. Files that share the same contents are
/// paired up in path order.
fn find_moves<'a>(
    before: &'a BTreeMap<PathBuf, Source>,
    after: &'a BTreeMap<PathBuf, Source>,
) -> Result<Vec<(&'a Path, &'a Path)>> {
    type Files<'a> = Vec<(&'a Path, &'a Path, u64)>;
    /// The regular files missing from the other side: name, location and size.
    fn unique<'a>(
        files: &'a BTreeMap<PathBuf, Source>,
        other: &BTreeMap<PathBuf, Source>,
    ) -> Result<Files<'a>> {
        let mut unique = Vec::new();
        for (name, source) in files {
            if let Source::File(path) = source
                && !other.contains_key(name)
            {
                let metadata = fs::metadata(path)?;
                if metadata.is_file() {
                    unique.push((name.as_path(), path.as_path(), metadata.len()));
                }
            }
        }
        Ok(unique)
    }
    /// Reads the files whose size also occurs on the other side.
    fn read<'a>(files: &Files<'a>, other: &Files) -> Result<Vec<(&'a Path, Vec<u8>)>> {
        let sizes: HashSet<u64> = other.iter().map(|&(_, _, size)| size).collect();
        files
            .par_iter()
            .filter(|(_, _, size)| sizes.contains(size))
            .map(|&(name, path, _)| Ok((name, fs::read(path)?)))
            .collect()
    }

    let (removed, added) = (unique(before, after)?, unique(after, before)?);
    let mut sources: HashMap<Vec<u8>, VecDeque<&Path>> = HashMap::new();
    for (name, contents) in read(&removed, &added)? {
        sources.entry(contents).or_default().push_back(name);
    }
    Ok(read(&added, &removed)?
        .into_iter()
        .filter_map(|(to, contents)| Some((sources.get_mut(&contents)?.pop_front()?, to)))
        .collect())
}

fn compare_listings(
    before: &BTreeMap<PathBuf, Source>,
    after: &BTreeMap<PathBuf, Source>,
    format: &Format,
    oneline: bool,
) -> Result<String> {
    let mut moves: HashMap<&Path, String> = HashMap::new();
    for (from, to) in find_moves(before, after)? {
        moves.insert(from, format!("moved to {}", display_name(to)));
        moves.insert(to, format!("moved from {}", display_name(from)));
    }
    // Returns `None` if the file is unchanged or moved.
    let compare = |relative: &PathBuf| -> Result<Option<Option<Delta>>> {
        if moves.contains_key(relative.as_path()) {
            return Ok(None);
        }
        let load = |files: &BTreeMap<PathBuf, Source>| -> Result<Side> {
            Ok(match files.get(relative) {
                Some(source) => Some((relative.as_path(), source.load()?)),
                None => None,
            })
        };
        let (before, after) = (load(before)?, load(after)?);
        if let (Some((_, Some(before))), Some((_, Some(after)))) = (&before, &after)
            && before == after
        {
            return Ok(None);
        }
        measure(before, after).map(Some)
    };
    let names: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    // Collecting keeps the files in order.
    let values = names
        .into_par_iter()
        .map(|relative| Ok((relative, compare(relative)?)))
        .collect::<Result<Vec<_>>>()?;

    let mut rows = Vec::new();
    let mut total = Delta::default();
    let mut supported = false;
    for (relative, value) in values {
        if let Some(moved) = moves.remove(relative.as_path()) {
            supported = true;
            rows.push((display_name(relative), moved));
            continue;
        }
        let Some(value) = value else {
            continue;
        };
        if let Some(delta) = value {
            supported = true;
            total.added += delta.added;
            total.removed += delta.removed;
        }
        rows.push((display_name(relative), format.value(value)));
    }
    let total = format.value((supported || rows.is_empty()).then_some(total));
    if oneline {
        return Ok(total + "\n");
    }
    let width = rows.iter().map(|(name, _)| name.chars().count()).max();
    let mut output = String::new();
    for (name, value) in &rows {
        output += &format!("{name:width$} | {value}\n", width = width.unwrap_or(0));
    }
    output += &format!(
        "{} {}file{}, {total} nodes total\n",
        rows.len(),
        if format.count { "" } else { "changed " },
        if rows.len() == 1 { "" } else { "s" },
    );
    Ok(output)
}

/// The arguments were invalid, so the usage should be shown.
#[derive(Debug)]
struct UsageError;

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(USAGE)
    }
}

impl Error for UsageError {}

fn main() -> Result<()> {
    let color = io::stdout().is_terminal();
    #[cfg(windows)]
    if color {
        let _ = anstyle_query::windows::enable_ansi_colors();
    }

    let args = env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|arg| format!("argument is not valid Unicode: {arg:?}").into())
        })
        .collect::<Result<Vec<_>>>()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let read_stdin = || Ok(io::read_to_string(io::stdin())?);
    match inner_main(&args, read_stdin, color) {
        Ok(output) => {
            print!("{output}");
            Ok(())
        }
        Err(error) if error.is::<UsageError>() => {
            eprintln!("{error}");
            std::process::exit(2);
        }
        Err(error) => Err(error),
    }
}

/// Runs the program with the given arguments, not including the program name, and returns
/// what it should print. `read_stdin` is only called if no paths are given.
fn inner_main(
    args: &[&str],
    read_stdin: impl FnOnce() -> Result<String>,
    color: bool,
) -> Result<String> {
    let (mut summary, mut oneline, mut net) = (false, false, false);
    let mut paths = Vec::new();
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        match arg {
            "--summary" => summary = true,
            "--oneline" => oneline = true,
            "--net" => net = true,
            "--" => paths.extend(args.by_ref().map(PathBuf::from)),
            flag if flag.starts_with("--") => return Err(UsageError.into()),
            path => paths.push(PathBuf::from(path)),
        }
    }
    if summary && oneline {
        return Err(UsageError.into());
    }

    let file_name = |path: &Path| path.file_name().map_or(path.into(), PathBuf::from);
    let (before, after) = match &paths[..] {
        [] => (None, ("-".into(), Source::Stdin(read_stdin()?))),
        [path] => (None, (file_name(path), Source::File(path.clone()))),
        [before, after] => (
            Some((file_name(before), Source::File(before.clone()))),
            (file_name(after), Source::File(after.clone())),
        ),
        [path, before, _, _, after, _, _] => (
            Some((path.clone(), Source::File(before.clone()))),
            (path.clone(), Source::File(after.clone())),
        ),
        [path, before, _, _, after, _, _, new_path, _] => (
            Some((path.clone(), Source::File(before.clone()))),
            (new_path.clone(), Source::File(after.clone())),
        ),
        _ => return Err(UsageError.into()),
    };

    let format = Format {
        count: before.is_none(),
        net,
        color,
    };
    let any_dir = after.1.is_dir() || before.as_ref().is_some_and(|(_, s)| s.is_dir());
    // Two files are compared with each other even if their names differ.
    let before_name = if any_dir {
        before.as_ref().map(|(n, _)| n)
    } else {
        Some(&after.0)
    };
    Ok(if summary || any_dir {
        let before_files = match (&before, before_name) {
            (Some((_, source)), Some(name)) => listing(source, name)?,
            _ => BTreeMap::new(),
        };
        compare_listings(
            &before_files,
            &listing(&after.1, &after.0)?,
            &format,
            oneline,
        )?
    } else {
        fn load((name, source): &(PathBuf, Source)) -> Result<(&Path, Option<Vec<u8>>)> {
            Ok((name, source.load()?))
        }
        let before = match &before {
            Some((_, Source::File(p))) if is_null(p) => None,
            Some(side) => Some(load(side)?),
            None => None,
        };
        let after = match &after.1 {
            Source::File(p) if is_null(p) => None,
            _ => Some(load(&after)?),
        };
        format.value(measure(before, after)?) + "\n"
    })
}
