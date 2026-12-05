//! Counts the syntax nodes added and removed between two tree-sitter trees.

use std::collections::HashMap;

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

/// Counts the nodes in a subtree that own some text themselves, leaving out comments. Nodes
/// that only group their children, and empty nodes the parser inserts, are not counted.
fn count(node: Node, source: &str) -> u64 {
    let mut cursor = node.walk();
    let mut total = 0;
    loop {
        if !is_comment(cursor.node(), source) {
            total += u64::from(!own_text(cursor.node(), source).is_empty());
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
/// the nodes themselves. Comments and nodes with no text of their own take part in the
/// alignment but are not counted.
pub fn diff_trees(before: Option<(Node, &str)>, after: Option<(Node, &str)>) -> Delta {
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

#[cfg(test)]
mod tests {
    use super::*;
    use tree_sitter::{Language, Parser};

    fn python() -> Language {
        tree_sitter_python::LANGUAGE.into()
    }

    fn rust() -> Language {
        tree_sitter_rust::LANGUAGE.into()
    }

    fn json() -> Language {
        tree_sitter_json::LANGUAGE.into()
    }

    fn typescript() -> Language {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    }

    /// Diffs two sources, either of which may be missing, returning (added, removed).
    fn diff(language: Language, before: Option<&str>, after: Option<&str>) -> (u64, u64) {
        let mut parser = Parser::new();
        parser.set_language(&language).unwrap();
        let before_tree = before.map(|text| parser.parse(text, None).unwrap());
        let after_tree = after.map(|text| parser.parse(text, None).unwrap());
        let delta = diff_trees(
            before_tree
                .as_ref()
                .zip(before)
                .map(|(t, s)| (t.root_node(), s)),
            after_tree
                .as_ref()
                .zip(after)
                .map(|(t, s)| (t.root_node(), s)),
        );
        (delta.added, delta.removed)
    }

    fn size(language: Language, source: &str) -> u64 {
        diff(language, None, Some(source)).0
    }

    #[test]
    fn identical_files_have_no_changes() {
        let source = "def f(x):\n    return x + 1\n";
        assert_eq!(diff(python(), Some(source), Some(source)), (0, 0));
    }

    #[test]
    fn missing_sides_count_the_whole_tree() {
        let source = "x = 1\n";
        let n = size(python(), source);
        assert!(n > 0);
        assert_eq!(diff(python(), Some(source), None), (0, n));
        assert_eq!(diff(python(), None, None), (0, 0));
    }

    #[test]
    fn only_nodes_with_their_own_text_are_counted() {
        // foo ( a , b )
        assert_eq!(size(typescript(), "foo(a,b)"), 6);
        // foo ( a ) ( b )
        assert_eq!(size(typescript(), "foo(a)(b)"), 7);
        let (added, removed) = diff(typescript(), Some("foo(a,b)"), Some("foo(a)(b)"));
        assert_eq!(added, removed + 1);
        assert_eq!(size(typescript(), ""), 0);
    }

    #[test]
    fn parents_with_their_own_text_are_counted() {
        // < a b = " AttValue & amp ; " />, where AttValue has children but also owns "xy".
        let xml = tree_sitter_xml::LANGUAGE_XML.into();
        assert_eq!(size(xml, "<a b=\"x&amp;y\"/>"), 11);
    }

    #[test]
    fn whitespace_between_tokens_is_ignored() {
        let before = "fn f(x: i32) -> i32 {\n    if x > 0 {\n        g(x, 1)\n    } else {\n        0\n    }\n}\n";
        let after = "fn f(x: i32) -> i32 {\n  if x > 0 { g(x,1) } else { 0 }\n}\n";
        assert_eq!(diff(rust(), Some(before), Some(after)), (0, 0));
    }

    #[test]
    fn whitespace_inside_tokens_is_significant() {
        let (added, removed) = diff(python(), Some("x = \"a b\"\n"), Some("x = \"ab\"\n"));
        assert!(added > 0 && removed > 0, "+{added} -{removed}");
    }

    #[test]
    fn comments_are_not_counted() {
        assert_eq!(
            size(python(), "# a comment\nx = 1\n"),
            size(python(), "x = 1\n")
        );
        assert_eq!(
            diff(python(), Some("x = 1  # old\n"), Some("x = 1  # new\n")),
            (0, 0)
        );
        assert_eq!(
            diff(python(), Some("x = 1\n"), Some("# added\nx = 1\n")),
            (0, 0)
        );
    }

    #[test]
    fn inserting_a_statement_counts_only_that_statement() {
        let before = "a = 1\nc = 3\n";
        let after = "a = 1\nb = 2\nc = 3\n";
        let statement = size(python(), "b = 2\n") - size(python(), "");
        assert_eq!(diff(python(), Some(before), Some(after)), (statement, 0));
        assert_eq!(diff(python(), Some(after), Some(before)), (0, statement));
    }

    #[test]
    fn changing_a_token_counts_only_that_token() {
        assert_eq!(diff(python(), Some("x = 1\n"), Some("x = 2\n")), (1, 1));
    }

    #[test]
    fn moving_a_statement_counts_it_once_each_way() {
        let before = "a = 1\nb = 2\nc = 3\n";
        let after = "b = 2\nc = 3\na = 1\n";
        let statement = size(python(), "a = 1\n") - size(python(), "");
        assert_eq!(
            diff(python(), Some(before), Some(after)),
            (statement, statement)
        );
    }

    #[test]
    fn deep_nesting_is_fast() {
        let depth = 20_000;
        let nested = |value| format!("{}{value}{}", "[".repeat(depth), "]".repeat(depth));
        let start = std::time::Instant::now();
        assert_eq!(diff(json(), Some(&nested("1")), Some(&nested("2"))), (1, 1));
        assert!(start.elapsed().as_secs() < 5, "took {:?}", start.elapsed());
    }
}
