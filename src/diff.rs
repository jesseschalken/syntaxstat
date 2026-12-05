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
        assert_eq!(
            diff(typescript(), Some("foo(a,b)"), Some("foo(a)(b)")),
            (2, 1)
        );
        assert_eq!(size(typescript(), ""), 0);
    }

    #[test]
    fn parents_with_their_own_text_are_counted() {
        // < a b = " x & amp ; y " />, where AttValue has children but also owns x and y.
        let xml = tree_sitter_xml::LANGUAGE_XML.into();
        assert_eq!(size(xml, "<a b=\"x&amp;y\"/>"), 12);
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
    fn wrapping_code_counts_only_the_wrapper() {
        // if ( c ) { }
        assert_eq!(
            diff(
                typescript(),
                Some("foo(a, b);\n"),
                Some("if (c) {\n  foo(a, b);\n}\n")
            ),
            (6, 0)
        );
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
