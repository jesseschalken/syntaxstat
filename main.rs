#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    io::{self, IsTerminal, Write},
    path::Path,
};

use anyhow::{Result, anyhow};
use clap::Parser;
use rayon::prelude::*;
use tree_sitter_fish as _;
use tree_sitter_language::LanguageFn;

// The crate for Fish has no `LANGUAGE` constant like the others do.
unsafe extern "C" {
    fn tree_sitter_fish() -> *const ();
}

/// Counts syntax tokens excluding comments, or the tokens added and removed between two files or
/// directories.
#[derive(Parser)]
#[command(version, no_binary_name = true, args_override_self = true)]
struct Args {
    /// List each file along with the total, even for single files
    #[arg(long, conflicts_with = "oneline")]
    summary: bool,
    /// Show only the total, even for directories
    #[arg(long)]
    oneline: bool,
    /// Show the net change instead of separate additions and removals
    #[arg(long)]
    net: bool,
    /// File or directory to count [default: stdin]
    path: Option<String>,
    /// File or directory to compare with PATH, as the new version
    new_path: Option<String>,
}

/// Languages to prefer when Linguist finds several for a file, most preferred first. A language
/// is only listed if Linguist would otherwise put a less likely one first. Some are unsupported,
/// so that their files are not parsed as another language.
const DEFAULT_LANGUAGES: [&str; 26] = [
    "AL",                 // .al, over Perl
    "JSON with Comments", // .eslintrc, over YAML
    "RPM Spec",           // .spec, over Python
    "Reason",             // .re, over C++
    "Slice",              // .ice, over JSON
    "Tact",               // .tact, over JSON
    "Yacc",               // .yy, over JSON
    "C",                  // .h, over C++
    "JavaScript",         // .es, over Erlang, and .frag and .gs, over GLSL
    "JSON",               // .releaserc, over YAML
    "Scala",              // .sc, over SuperCollider
    "SuperCollider",      // .scd, over Markdown
    "Markdown",           // .md, over GCC Machine Description
    "Perl",               // .fcgi, over Lua
    "C++",                // .inc, over Assembly
    "PHP",                // .php, over Hack
    "Objective-C",        // .m, over MATLAB
    "Rust",               // .rs, over RenderScript
    "SQL",                // .sql, over PLSQL
    "HTML",               // .html, over Ecmarkup
    "YAML",               // .yaml and .yml, over MiniYAML
    "Fortran",            // .f, .for and .fpp, over Forth
    "Lex",                // .l, over Common Lisp
    "Puppet",             // .pp, over Pascal
    "Solidity",           // .sol, over Gerber Image
    "Starlark",           // .star, over STAR
];

/// Matches the name of a language to its grammar. The first arms are written out in full, and
/// the rest are for languages whose name is a single word and whose crate has one grammar.
macro_rules! grammar {
    ($name:expr, { $($arms:tt)* } $($language:ident $grammar:ident)*) => {
        match $name {
            $($arms)*
            $(stringify!($language) => $grammar::LANGUAGE,)*
            _ => continue,
        }
    };
}

/// Splits source code into tokens: the pieces of text owned by each syntax node, in order,
/// leaving out comments. A leaf owns all of its text. Any other node owns the text between its
/// children. That is trimmed, and dropped if it is only whitespace, unless it is literal text.
fn slices(source: &str, language: tree_sitter::Language) -> Vec<&str> {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&language).unwrap();
    let tree = parser.parse(source, None).unwrap();

    let root = tree.root_node().kind();
    let mut slices = vec![];
    // This is after any byte order mark.
    let mut position = tree.root_node().start_byte();
    // Where the next piece of text ends, whether to keep its whitespace, and the node that
    // starts there with the kind of its parent, if it is not the end of a node. `Node::parent`
    // is slow because it searches from the root.
    let mut stack = vec![(position, true, Some((tree.root_node(), "")))];

    while let Some((end, literal, node)) = stack.pop() {
        let text = &source[position..end];
        let text = if literal { text } else { text.trim() };
        if !text.is_empty() {
            slices.push(text);
        }
        position = end;

        let Some((node, parent)) = node else {
            continue;
        };
        let (kind, end) = (node.kind(), node.end_byte());
        let text = source[position..end].trim();

        // Most grammars call comments `comment`, `line_comment`, `block_comment` or similar, and
        // XML calls them `Comment`. The exception is SQL's `keyword_comment`, which is the
        // keyword in `COMMENT ON TABLE`. Other keywords, such as Kconfig's `comment "..."`, are
        // not named nodes. LaTeX also uses `comment` for the text of a `verbatim` environment.
        if kind.ends_with("omment")
            && node.is_named()
            && kind != "keyword_comment"
            && parent != "verbatim_environment"
            || matches!(
                kind,
                "pod" // Perl: documentation, from `=pod` to `=cut`
                    | "marginalia" // SQL: `/* ... */`
                    | "haddock" // Haskell: documentation, `-- | ...`
                    | "xml_doc" // F#: documentation, `/// ...`
                    | "dis_expr" // Clojure: an expression discarded with `#_`
                    | "comment_environment" // LaTeX: `\begin{comment} ... \end{comment}`
            )
            // Markdown: any block of HTML, so only skip it if it is a single comment.
            || kind == "html_block"
                && text.starts_with("<!--")
                && !text.trim_end_matches("-->").contains("-->")
            // Assembly, Fish and others: a line break that ends a statement. Only .gitignore has
            // names for these.
            || text.is_empty()
                && (!node.is_named() || matches!(kind, "line_ending" | "trailing_space"))
        {
            position = end;
            continue;
        }

        // Whether the node's own text is literal, such as the contents of a string around its
        // escapes, so that all of its whitespace is significant. In other nodes it is code,
        // where whitespace is only layout. The kinds listed are those that can have children as
        // well as literal text of their own, and the languages are those where they do.
        let literal = node.child_count() == 0
            && kind != "setting_value" // INI: value, with the space after the `=`
            || matches!(
                kind,
                "AttValue" // XML: attribute value, around `&amp;`
                    | "PseudoAttValue" // XML: the same in `<?xml-stylesheet ...?>`
                    | "byte_string" // Racket: `#"..."`
                    | "code_fence_content" // Markdown: fenced code, around the `>` of a quote
                    | "double_quote_scalar" // YAML: `"..."`, around escapes
                    | "double_quote_string" // Fish: `"..."`, around `$x` and escapes
                    | "double_quoted_string" // Dockerfile: `"..."`, around `$x` and escapes
                    | "expandable_string_literal" // PowerShell: `"..."`, around `$x` and `$(...)`
                    | "format_string" // F#: `$"..."`, around `{...}`
                    | "heredoc_body" // Shell and PHP: heredoc, around `$x`
                    | "heredoc_content" // Perl: heredoc, around `$x`
                    | "here_string" // Racket: `#<<END ... END`
                    | "indented_code_block" // Markdown: code indented by four spaces
                    | "inline" // Markdown: text of a paragraph, heading, etc., around punctuation
                    | "interpolated_string" // Scala: `s"..."`, around `$x` and `${...}`
                    | "link_title" // Markdown: `"..."` in `[name]: url "..."`, around punctuation
                    | "quoted_element" // CMake: `"..."`, around `${...}` and escapes
                    | "quoted_string" // Pip requirements: `'...'` and `"..."`
                    | "quoted_template" // HCL: `"..."`, for the spaces around `${...}`
                    | "regex" // Racket: `#rx"..."` and `#px"..."`
                    | "regexp_content" // Perl: `m/.../` and `qr/.../`, around `$x` and escapes
                    | "replacement" // Perl: second part of `s/.../.../`, around `$x` and escapes
                    | "shell_text" // Makefile: a recipe line, around `$(...)`
                    | "single_quote_scalar" // YAML: `'...'`, around `''`
                    | "single_quote_string" // Fish: `'...'`, around escapes
                    | "str_lit" // Common Lisp: `"..."`, around `format` directives such as `~a`
                    // F#, GDScript, Makefile, Protocol Buffer, Racket, Scala, Scheme, Solidity and
                    // TOML: `"..."`
                    | "string"
                    | "string_content" // Lua, OCaml, Perl, Python, R and Starlark: inside `"..."`
            )
            // These kinds are code in other languages, so check the kind of the root as well.
            || matches!(
                (root, kind),
                ("document", "string_literal") // Device Tree: `"..."`, around escapes
                    | ("toplevel", "string_literal") // MLIR: `"..."`, around escapes
                    | ("makefile", "text") // Makefile: value or argument, around `$(...)`
            );

        stack.push((end, literal, None));
        let children = stack.len();
        stack.extend(
            node.children(&mut node.walk())
                .map(|child| (child.start_byte(), literal, Some((child, kind)))),
        );
        stack[children..].reverse();
    }
    slices
}

fn display(path: &Path) -> String {
    let name = path
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/");

    if name.contains(char::is_control) {
        format!("{name:?}")
    } else {
        name
    }
}

fn main() -> Result<()> {
    // Parsing allocates a lot, which takes about 15% less CPU time than with Windows' allocator.
    // SAFETY: the functions belong together, and nothing has used tree-sitter yet.
    unsafe {
        tree_sitter::set_allocator(Some(tree_sitter::Allocator {
            malloc: libmimalloc_sys::mi_malloc,
            calloc: libmimalloc_sys::mi_calloc,
            realloc: libmimalloc_sys::mi_realloc,
            free: libmimalloc_sys::mi_free,
        }));
    }

    anstyle_query::windows::enable_ansi_colors();
    match inner_main(
        &std::env::args()
            .skip(1)
            .map(|arg| &*arg.leak())
            .collect::<Vec<_>>(),
        &|| Ok(io::read_to_string(io::stdin())?),
        io::stdout().is_terminal() && !anstyle_query::no_color(),
    ) {
        Ok(output) => match io::stdout().write_all(output.as_bytes()) {
            // The reader, such as `head`, can exit without reading everything.
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => {}
            result => result?,
        },
        // Invalid arguments, `--help` or `--version`.
        Err(error) => error.downcast::<clap::Error>()?.exit(),
    }

    Ok(())
}

/// Runs the program with the given arguments, not including the program name, and returns
/// what it should print. `read_stdin` is only called if no path is given.
fn inner_main(
    args: &[&str],
    read_stdin: &dyn Fn() -> Result<String>,
    color: bool,
) -> Result<String> {
    let Args {
        summary,
        oneline,
        net,
        path,
        new_path,
    } = Args::try_parse_from(args)?;

    // The contents of each file before and after.
    let mut files: BTreeMap<std::path::PathBuf, [Option<Vec<u8>>; 2]> = BTreeMap::new();

    // The name and location of each side.
    let side = |path| {
        (
            str::rsplit(path, std::path::is_separator).next().unwrap(),
            path,
        )
    };

    let null = ("", "/dev/null");

    let sides = match (&path, &new_path) {
        (None, _) => {
            files.insert("-".into(), [None, Some(read_stdin()?.into())]);
            [null, ("-", null.1)]
        }
        (Some(path), None) => [null, side(path)],
        (Some(old), Some(new)) => [side(old), side(new)],
    };

    let any_dir = sides.iter().any(|side| Path::new(side.1).is_dir());

    for (i, (name, path)) in sides.into_iter().enumerate() {
        // Git passes this for added and deleted files, and Git for Windows' shell can translate
        // it to the NUL device.
        if path == "/dev/null"
            || cfg!(windows) && path.trim_end_matches(':').eq_ignore_ascii_case("nul")
        {
            continue;
        }

        let read = |entry: std::result::Result<ignore::DirEntry, _>| {
            let entry = entry?;
            let metadata = entry.metadata()?;
            if metadata.is_dir() {
                return Ok(None);
            }

            let location = entry.path();

            let name = if entry.depth() > 0 {
                location.strip_prefix(path)?.to_path_buf()
            } else if any_dir {
                name.into()
            } else {
                // Two files are compared with each other even if their names differ.
                sides[1].0.into()
            };

            // Errors from `ignore` include the path, but those from `std` don't.
            let with_path = |error| anyhow!("{}: {error}", display(location));

            let contents =
                if metadata.is_file() || location.metadata().map_err(with_path)?.is_file() {
                    std::fs::read(location).map_err(with_path)?
                } else {
                    // Unsupported, because of the NUL, and different from any other.
                    format!("\0{location:?}").into()
                };

            Ok(Some((name, contents)))
        };

        let (sender, receiver) = std::sync::mpsc::channel::<Result<_>>();
        ignore::WalkBuilder::new(path)
            .hidden(false)
            // Git's own directory is not part of the working tree.
            .filter_entry(|entry| entry.file_name() != ".git")
            // The default is at most 12.
            .threads(rayon::current_num_threads())
            .build_parallel()
            .run(|| {
                Box::new(|entry| {
                    sender.send(read(entry)).unwrap();
                    ignore::WalkState::Continue
                })
            });
        drop(sender);

        for file in receiver {
            if let Some((name, contents)) = file? {
                files.entry(name).or_insert([None, None])[i] = Some(contents);
            }
        }
    }

    // What to show for each file. Files that were moved come first, paired up in path order if
    // several have the same contents.
    let mut rows = BTreeMap::new();
    for (from, contents) in &files {
        if contents[1].is_none()
            && let Some((to, _)) = files.iter().find(|(to, other)| {
                other[0].is_none() && other[1] == contents[0] && !rows.contains_key(to)
            })
        {
            rows.insert(from, format!("moved to {}", display(to)));
            rows.insert(to, format!("moved from {}", display(from)));
        }
    }

    let list = summary || any_dir;

    let mut changed: Vec<_> = files
        .iter()
        .filter(|(name, [old, new])| !(rows.contains_key(name) || list && old == new))
        .collect();
    // Start the largest files first, so that the other threads are not left waiting for them.
    changed.sort_by_key(|(_, contents)| {
        std::cmp::Reverse(contents.iter().flatten().map(Vec::len).sum::<usize>())
    });

    let deltas = changed
        .into_iter()
        .par_bridge()
        .map(|(name, contents)| {
            // A missing file is the same as an empty one.
            let (mut sources, mut languages) = ([""; 2], [None; 2]);

            for i in [0, 1] {
                if let Some(contents) = &contents[i] {
                    let (Ok(source), false) = (str::from_utf8(contents), contents.contains(&0)) else {
                        return Ok((name, None));
                    };

                    sources[i] = source;

                    let path = if any_dir {
                        name.to_string_lossy()
                    } else {
                        sides[i].0.into()
                    };

                    // Linguist does not know these languages.
                    let language = match path.rsplit('.').next() {
                        Some("dts" | "dtsi" | "dtso" | "its") => Some("Device Tree"),
                        Some("nwk" | "nh" | "nhx") => Some("Newick"),
                        Some("ilproj") => Some("XML"),
                        Some("arb") => Some("JSON"),
                        Some("fixed") => Some("Rust"), // Expected output of Clippy's fixes
                        // Configuration of LLVM's test runner
                        Some("cfg") if path.ends_with("lit.cfg") || path.ends_with("lit.local.cfg") => {
                            Some("Python")
                        }
                        _ if Path::new(&*path)
                            .file_prefix()
                            .is_some_and(|name| name == "Kconfig") =>
                        {
                            Some("Kconfig")
                        }
                        _ => linguist::detect_language(&*path, Some(source))
                            .or_else(|error| match &error {
                                // Very long lines can exceed the backtracking limit of
                                // Linguist's regexes. Only the message tells this apart from
                                // an invalid regex.
                                linguist::LinguistError::InvalidRegex { error: message, .. }
                                    if message.contains("backtracking count exceeded") =>
                                {
                                    let start = &source[..source.floor_char_boundary(1000)];
                                    linguist::detect_language(&*path, Some(start))
                                }
                                _ => Err(error),
                            })?
                            .iter()
                            .map(|language| language.name)
                            .min_by_key(|name| {
                                DEFAULT_LANGUAGES
                                    .iter()
                                    .position(|default| default == name)
                                    .unwrap_or(DEFAULT_LANGUAGES.len())
                            }),
                    };

                    if let Some(language) = language {
                        languages[i] = Some(grammar!(
                            language,
                            {
                                "OCaml" if path.ends_with(".mli") => tree_sitter_ocaml::LANGUAGE_OCAML_INTERFACE,
                                "OCaml" => tree_sitter_ocaml::LANGUAGE_OCAML,
                                "PHP" => tree_sitter_php::LANGUAGE_PHP,
                                "XML" | "SVG" | "XSLT" | "XML Property List" => tree_sitter_xml::LANGUAGE_XML,
                                "F#" if path.ends_with(".fsi") => tree_sitter_fsharp::LANGUAGE_SIGNATURE,
                                "F#" => tree_sitter_fsharp::LANGUAGE_FSHARP,
                                "TypeScript" if !path.ends_with(".tsx") => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
                                "TypeScript" | "TSX" => tree_sitter_typescript::LANGUAGE_TSX,
                                "Fortran Free Form" => tree_sitter_fortran::LANGUAGE,
                                "C#" => tree_sitter_c_sharp::LANGUAGE,
                                "C++" => tree_sitter_cpp::LANGUAGE,
                                "Cuda" | "HIP" => tree_sitter_cuda::LANGUAGE,
                                "HLSL" => tree_sitter_hlsl::LANGUAGE_HLSL,
                                "Objective-C" | "Objective-C++" => tree_sitter_objc::LANGUAGE,
                                "Protocol Buffer" => tree_sitter_proto::LANGUAGE,
                                "Apex" => tree_sitter_sfapex::apex::LANGUAGE,
                                "Assembly" | "Unix Assembly" | "Motorola 68K Assembly" => tree_sitter_asm::LANGUAGE,
                                "Common Lisp" => tree_sitter_commonlisp::LANGUAGE_COMMONLISP,
                                "Device Tree" => tree_sitter_devicetree::LANGUAGE,
                                "Ignore List" => konomanoasa_tree_sitter_gitignore::LANGUAGE,
                                "Emacs Lisp" => tree_sitter_elisp::LANGUAGE,
                                "JSON" | "JSON with Comments" | "Jupyter Notebook" | "OASv2-json" | "OASv3-json" => tree_sitter_json::LANGUAGE,
                                "YAML" | "OASv2-yaml" | "OASv3-yaml" => tree_sitter_yaml::LANGUAGE,
                                "Kotlin" | "Gradle Kotlin DSL" => tree_sitter_kotlin_ng::LANGUAGE,
                                "INI" | "EditorConfig" => tree_sitter_ini::LANGUAGE,
                                "Go Module" => tree_sitter_gomod_orchard::LANGUAGE,
                                "Go Checksums" => tree_sitter_gosum_orchard::LANGUAGE,
                                "Pip Requirements" => tree_sitter_requirements::LANGUAGE,
                                "fish" => unsafe { LanguageFn::from_raw(tree_sitter_fish) },
                            }
                            Shell tree_sitter_bash
                            Batchfile tree_sitter_batch
                            C tree_sitter_c
                            OpenCL tree_sitter_c
                            Clojure tree_sitter_clojure_orchard
                            CMake tree_sitter_cmake
                            CSS tree_sitter_css
                            Dart tree_sitter_dart
                            Diff tree_sitter_diff
                            Dockerfile tree_sitter_dockerfile_orchard
                            Go tree_sitter_go
                            Haskell tree_sitter_haskell
                            HCL tree_sitter_hcl
                            HTML tree_sitter_html
                            Java tree_sitter_java
                            JavaScript tree_sitter_javascript
                            Julia tree_sitter_julia
                            Lua tree_sitter_lua
                            Makefile tree_sitter_make
                            Markdown tree_sitter_md
                            MATLAB tree_sitter_matlab
                            PowerShell tree_sitter_powershell
                            Python tree_sitter_python
                            R tree_sitter_r
                            Ruby tree_sitter_ruby
                            Rust tree_sitter_rust
                            Scala tree_sitter_scala
                            Solidity tree_sitter_solidity
                            TOML tree_sitter_toml_ng
                            Zig tree_sitter_zig
                            Starlark tree_sitter_starlark
                            Swift tree_sitter_swift
                            Perl tree_sitter_perl
                            SQL tree_sitter_sequel
                            Elixir tree_sitter_elixir
                            Erlang tree_sitter_erlang
                            Nix tree_sitter_nix
                            Fortran tree_sitter_fortran
                            Ada tree_sitter_ada
                            Elm tree_sitter_elm
                            Gleam tree_sitter_gleam
                            TeX codebook_tree_sitter_latex
                            Newick tree_sitter_newick
                            Pascal tree_sitter_pascal
                            QML tree_sitter_qmljs
                            Racket tree_sitter_racket
                            Scheme tree_sitter_scheme
                            VHDL tree_sitter_vhdl
                            GDScript tree_sitter_gdscript
                            Kconfig tree_sitter_kconfig
                            LLVM tree_sitter_llvm
                            MLIR tree_sitter_mlir
                            reStructuredText tree_sitter_rst
                        ));
                    }
                }
            }

            let Some(fallback) = languages[0].or(languages[1]) else {
                return Ok((name, None));
            };

            let side = |i: usize| slices(sources[i], languages[i].unwrap_or(fallback).into());
            let (old, new) = rayon::join(|| side(0), || side(1));

            let mut delta = [old.len(), new.len()];
            // Patience gives smaller diffs than the default Myers, whose heuristics kick in on
            // long lists, and is about as fast. RawMyers is minimal but far too slow on large
            // rewrites.
            for op in similar::capture_diff_slices(similar::Algorithm::Patience, &old, &new) {
                if let similar::DiffOp::Equal { len, .. } = op {
                    delta = delta.map(|count| count - len);
                }
            }

            Ok((name, Some(delta)))
        })
        .collect::<Result<Vec<_>>>()?;

    let show = |delta: Option<[usize; 2]>| {
        let Some([removed, added]) = delta else {
            return "<unsupported>".into();
        };

        // With `net`, what was both added and removed cancels out.
        let common = net as usize * added.min(removed);
        if new_path.is_none() || added + removed == 2 * common {
            return (added - common).to_string();
        }

        [("+", added, 32), ("-", removed, 31)]
            .into_iter()
            .filter(|part| part.1 > common)
            .map(|(sign, amount, code)| {
                let part = format!("{sign}{}", amount - common);
                if color {
                    format!("\x1b[{code}m{part}\x1b[0m")
                } else {
                    part
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    };

    // Unsupported if every file is.
    let total = show(
        deltas
            .iter()
            .filter_map(|delta| delta.1)
            .reduce(|[a, b], [c, d]| [a + c, b + d])
            .or((!rows.is_empty() || deltas.is_empty()).then_some([0; 2])),
    );

    for (name, delta) in deltas {
        rows.insert(name, show(delta));
    }

    if oneline || !list {
        return Ok(total + "\n");
    }

    let width = rows.keys().map(|name| display(name).chars().count()).max();
    let output: String = rows
        .iter()
        .map(|(name, value)| format!(" {:1$} | {value}\n", display(name), width.unwrap_or(0)))
        .collect();

    Ok(output
        + &format!(
            " {} {}file{}, {total} tokens total\n",
            rows.len(),
            if new_path.is_none() { "" } else { "changed " },
            if rows.len() == 1 { "" } else { "s" },
        ))
}
