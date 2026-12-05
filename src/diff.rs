//! Counts the syntax nodes added and removed between two tree-sitter trees, by flattening
//! each into a list of the text its nodes own and diffing the lists.

use similar::{Algorithm, DiffTag, capture_diff_slices};
use tree_sitter::Node;

#[derive(Default, Clone, Copy)]
pub struct Delta {
    pub added: u64,
    pub removed: u64,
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

/// Splits a tree into the pieces of source text owned by each node, in source order, leaving
/// out comments. A leaf owns all of its text. Any other node owns the text between its
/// children, which is trimmed and dropped if it is only whitespace.
fn slices<'a>(root: Node, source: &'a str) -> Vec<&'a str> {
    fn push_gap<'a>(slices: &mut Vec<&'a str>, source: &'a str, start: usize, end: usize) {
        let text = source.get(start..end).unwrap_or_default().trim();
        if !text.is_empty() {
            slices.push(text);
        }
    }

    let mut slices = Vec::new();
    let mut cursor = root.walk();
    // Everything before this offset has been handled.
    let mut position = root.start_byte();
    loop {
        let node = cursor.node();
        push_gap(&mut slices, source, position, node.start_byte());
        position = position.max(node.start_byte());
        if !is_comment(node, source) {
            if cursor.goto_first_child() {
                continue;
            }
            let text = source.get(node.byte_range()).unwrap_or_default();
            if !text.is_empty() {
                slices.push(text);
            }
        }
        position = position.max(node.end_byte());
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return slices;
            }
            let end = cursor.node().end_byte();
            push_gap(&mut slices, source, position, end);
            position = position.max(end);
        }
    }
}

/// Counts the slices added and removed between two trees, either of which may be missing.
pub fn diff_trees(before: Option<(Node, &str)>, after: Option<(Node, &str)>) -> Delta {
    let before = before.map(|(root, source)| slices(root, source));
    let after = after.map(|(root, source)| slices(root, source));
    let (before, after) = match (before, after) {
        (Some(before), Some(after)) => (before, after),
        (before, after) => {
            return Delta {
                added: after.map_or(0, |slices| slices.len() as u64),
                removed: before.map_or(0, |slices| slices.len() as u64),
            };
        }
    };
    let mut delta = Delta::default();
    // Patience gives smaller diffs than the default Myers, whose heuristics kick in on long
    // lists, and is about as fast. RawMyers is minimal but far too slow on large rewrites.
    for op in capture_diff_slices(Algorithm::Patience, &before, &after) {
        let (tag, old, new) = op.as_tag_tuple();
        if tag != DiffTag::Equal {
            delta.removed += old.len() as u64;
            delta.added += new.len() as u64;
        }
    }
    delta
}
