mod detection_rules;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    env,
    error::Error,
    fmt::Write as _,
    fs,
    io::{self, IsTerminal, Read},
    iter::from_fn,
    path::{Path, PathBuf},
};

use similar::{Algorithm, DiffTag, capture_diff_slices};
use tree_sitter::{Language, Node, Parser, Tree};

const USAGE: &str = "usage: astsizediff [--summary | --oneline] [--net] [--] [PATH [PATH]]
       astsizediff [OPTIONS] [--] PATH OLD_FILE OLD_HEX OLD_MODE NEW_FILE NEW_HEX NEW_MODE [NEW_PATH RENAME_INFO]";

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone)]
enum Source {
    File(PathBuf),
    Stdin,
}

impl Source {
    /// Reads the contents, or returns `None` for something other than a regular file.
    fn load(&self) -> Result<Option<Vec<u8>>> {
        Ok(match self {
            Source::Stdin => {
                let mut bytes = Vec::new();
                io::stdin().read_to_end(&mut bytes)?;
                Some(bytes)
            }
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

#[derive(Default, Clone, Copy)]
struct Delta {
    added: u64,
    removed: u64,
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

fn is_comment(node: Node, source: &str) -> bool {
    let kind = node.kind();
    // SQL's COMMENT keyword is code, even though its node has this suffix.
    kind.ends_with("_comment") && kind != "keyword_comment"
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
            })
}

/// The text of a node excluding its children. Whitespace between children is ignored, since
/// the grammar gives no node to whitespace it treats as insignificant.
fn own_text(node: Node, source: &str) -> String {
    if node.child_count() == 0 {
        return source.get(node.byte_range()).unwrap_or_default().into();
    }
    let mut text = String::new();
    let mut start = node.start_byte();
    for child in node.children(&mut node.walk()) {
        text.push_str(source.get(start..child.start_byte()).unwrap_or_default());
        start = start.max(child.end_byte());
    }
    text.push_str(source.get(start..node.end_byte()).unwrap_or_default());
    text.retain(|c| !c.is_whitespace());
    text
}

/// Numbers each node's kind and own text, and each whole subtree, so that two nodes or
/// subtrees get the same number exactly when they are equal. Shared by both trees.
#[derive(Default)]
struct Ids<'tree> {
    keys: HashMap<(&'tree str, String), u32>,
    subtrees: HashMap<(u32, Vec<u32>), u32>,
}

/// The numbers given to a node: its kind and own text, and its whole subtree.
#[derive(Clone, Copy)]
struct NodeIds {
    key: u32,
    subtree: u32,
}

impl<'tree> Ids<'tree> {
    fn intern<K: Eq + std::hash::Hash>(map: &mut HashMap<K, u32>, value: K) -> u32 {
        let next = map.len() as u32;
        *map.entry(value).or_insert(next)
    }

    /// Numbers every node of a tree, children before parents, keyed by `Node::id`.
    fn number(&mut self, root: Node<'tree>, source: &str) -> HashMap<usize, NodeIds> {
        let mut ids: HashMap<usize, NodeIds> = HashMap::new();
        let mut stack = vec![(root, false)];
        while let Some((node, visited)) = stack.pop() {
            if !visited {
                stack.push((node, true));
                stack.extend(node.children(&mut node.walk()).map(|child| (child, false)));
                continue;
            }
            let key = Self::intern(&mut self.keys, (node.kind(), own_text(node, source)));
            let children = node
                .children(&mut node.walk())
                .map(|child| ids[&child.id()].subtree)
                .collect();
            let subtree = Self::intern(&mut self.subtrees, (key, children));
            ids.insert(node.id(), NodeIds { key, subtree });
        }
        ids
    }
}

/// Counts the nodes in a subtree, leaving out comments.
fn count(node: Node, source: &str) -> u64 {
    let mut cursor = node.walk();
    let mut total = 0;
    loop {
        if !is_comment(cursor.node(), source) {
            total += 1;
            if cursor.goto_first_child() {
                continue;
            }
        }
        loop {
            if cursor.node() == node {
                return total;
            }
            if cursor.goto_next_sibling() {
                break;
            }
            cursor.goto_parent();
        }
    }
}

/// Counts the nodes added and removed between two trees, either of which may be missing.
/// Nodes match if they have the same kind and own text and their parents match. Siblings
/// are aligned with a sequence diff, first on whole subtrees and then, between those, on
/// the nodes themselves. Comments take part in the alignment but are not counted.
fn diff_trees(before: Option<(Node, &str)>, after: Option<(Node, &str)>) -> Delta {
    let size = |side: Option<(Node, &str)>| side.map_or(0, |(node, source)| count(node, source));
    let (Some((before, old_source)), Some((after, new_source))) = (before, after) else {
        return Delta {
            added: size(after),
            removed: size(before),
        };
    };
    let total = |nodes: &[Node], source| nodes.iter().map(|&node| count(node, source)).sum::<u64>();
    let mut numbering = Ids::default();
    let old_ids = numbering.number(before, old_source);
    let new_ids = numbering.number(after, new_source);
    let ids = |nodes: &[Node], ids: &HashMap<usize, NodeIds>, f: fn(NodeIds) -> u32| {
        nodes
            .iter()
            .map(|node| f(ids[&node.id()]))
            .collect::<Vec<_>>()
    };
    let mut delta = Delta::default();
    let mut pairs = vec![(before, after)];
    while let Some((a, b)) = pairs.pop() {
        if is_comment(a, old_source)
            || is_comment(b, new_source)
            || old_ids[&a.id()].key != new_ids[&b.id()].key
        {
            delta.removed += count(a, old_source);
            delta.added += count(b, new_source);
            continue;
        }
        let old_children: Vec<Node> = a.children(&mut a.walk()).collect();
        let new_children: Vec<Node> = b.children(&mut b.walk()).collect();
        for op in capture_diff_slices(
            Algorithm::Myers,
            &ids(&old_children, &old_ids, |ids| ids.subtree),
            &ids(&new_children, &new_ids, |ids| ids.subtree),
        ) {
            let (tag, old_range, new_range) = op.as_tag_tuple();
            if tag == DiffTag::Equal {
                continue;
            }
            let (old, new) = (&old_children[old_range], &new_children[new_range]);
            for op in capture_diff_slices(
                Algorithm::Myers,
                &ids(old, &old_ids, |ids| ids.key),
                &ids(new, &new_ids, |ids| ids.key),
            ) {
                let (tag, old_range, new_range) = op.as_tag_tuple();
                if tag == DiffTag::Equal {
                    pairs.extend(
                        old[old_range]
                            .iter()
                            .copied()
                            .zip(new[new_range].iter().copied()),
                    );
                } else {
                    delta.removed += total(&old[old_range], old_source);
                    delta.added += total(&new[new_range], new_source);
                }
            }
        }
    }
    delta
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

fn parse(source: &str, language: &Language) -> Result<Tree> {
    let mut parser = Parser::new();
    parser.set_language(language)?;
    Ok(parser.parse(source, None).ok_or("could not parse source")?)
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
    let before = match &before {
        Some((_, text)) => Some((parse(text, &before_language)?, text.as_str())),
        None => None,
    };
    let after = match &after {
        Some((_, text)) => Some((parse(text, &after_language)?, text.as_str())),
        None => None,
    };
    fn side<'a>(side: &'a Option<(Tree, &'a str)>) -> Option<(Node<'a>, &'a str)> {
        side.as_ref().map(|(tree, text)| (tree.root_node(), *text))
    }
    Ok(Some(diff_trees(side(&before), side(&after))))
}

fn read_dir_recursive(root: &Path) -> io::Result<impl Iterator<Item = io::Result<PathBuf>>> {
    let mut stack = vec![(PathBuf::new(), root.read_dir()?)];
    let mut next = move || {
        while let Some((relative, entries)) = stack.last_mut() {
            match entries.next().transpose()? {
                Some(entry) => {
                    let path = relative.join(entry.file_name());
                    if entry.file_type()?.is_dir() {
                        stack.push((path, entry.path().read_dir()?));
                    } else {
                        return Ok(Some(path));
                    }
                }
                None => drop(stack.pop()),
            }
        }
        Ok(None)
    };
    Ok(from_fn(move || next().transpose()))
}

/// The files of a directory, or a virtual directory holding only the given file under `name`.
fn listing(source: &Source, name: &Path) -> Result<BTreeMap<PathBuf, Source>> {
    Ok(match source {
        Source::File(path) if is_null(path) => BTreeMap::new(),
        Source::File(path) if path.is_dir() => read_dir_recursive(path)?
            .map(|relative| {
                relative.map(|relative| {
                    let file = Source::File(path.join(&relative));
                    (relative, file)
                })
            })
            .collect::<io::Result<_>>()?,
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

fn compare_listings(
    before: &BTreeMap<PathBuf, Source>,
    after: &BTreeMap<PathBuf, Source>,
    format: &Format,
    oneline: bool,
) -> Result<String> {
    let mut rows = Vec::new();
    let mut total = Delta::default();
    let mut supported = false;
    for relative in before.keys().chain(after.keys()).collect::<BTreeSet<_>>() {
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
            continue;
        }
        let value = measure(before, after)?;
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
        writeln!(
            output,
            "{name:width$} | {value}",
            width = width.unwrap_or(0)
        )?;
    }
    writeln!(
        output,
        "{} {}file{}, {total} nodes total",
        rows.len(),
        if format.count { "" } else { "changed " },
        if rows.len() == 1 { "" } else { "s" },
    )?;
    Ok(output)
}

fn usage() -> Result<()> {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn main() -> Result<()> {
    let color = io::stdout().is_terminal();
    #[cfg(windows)]
    if color {
        let _ = anstyle_query::windows::enable_ansi_colors();
    }

    let (mut summary, mut oneline, mut net) = (false, false, false);
    let mut paths = Vec::new();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--summary") => summary = true,
            Some("--oneline") => oneline = true,
            Some("--net") => net = true,
            Some("--") => paths.extend(args.by_ref().map(PathBuf::from)),
            Some(flag) if flag.starts_with("--") => return usage(),
            _ => paths.push(PathBuf::from(arg)),
        }
    }
    if summary && oneline {
        return usage();
    }

    let file_name = |path: &Path| path.file_name().map_or(path.into(), PathBuf::from);
    let (before, after) = match &paths[..] {
        [] => (None, ("-".into(), Source::Stdin)),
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
        _ => return usage(),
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
    let output = if summary || any_dir {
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
            Some((_, source)) if matches!(source, Source::File(p) if is_null(p)) => None,
            Some(side) => Some(load(side)?),
            None => None,
        };
        let after = match &after.1 {
            Source::File(p) if is_null(p) => None,
            _ => Some(load(&after)?),
        };
        format.value(measure(before, after)?) + "\n"
    };

    print!("{output}");
    Ok(())
}
