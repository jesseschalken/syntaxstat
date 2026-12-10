#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    fs::FileType,
    io::{self, Write},
    ops::Add,
    path::{MAIN_SEPARATOR, Path, PathBuf, is_separator},
};

use anyhow::Result;
use clap::Parser;
use rayon::prelude::*;
use tree_sitter::Language;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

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
    /// Detect the language as if every file had this name, such as for stdin
    #[arg(long, value_name = "NAME")]
    filename: Option<String>,
    /// List the supported languages
    #[arg(long, exclusive = true)]
    list_languages: bool,
    /// File or directory to count [default: stdin]
    path: Option<String>,
    /// File or directory to compare with PATH, as the new version
    new_path: Option<String>,
}

/// Languages to prefer when Linguist finds several for a file, most preferred first. A language
/// is only listed if Linguist would otherwise put a less likely one first. Some are unsupported,
/// so that their files are not parsed as another language.
const DEFAULT_LANGUAGES: &[&str] = &[
    "AL",                 // .al, over Perl
    "JSON with Comments", // .eslintrc, over YAML
    "RPM Spec",           // .spec, over Python
    "Reason",             // .re, over C++
    "Slice",              // .ice, over JSON
    "Tact",               // .tact, over JSON
    "Yacc",               // .yy, over JSON
    "C",                  // .h, over C++
    "JavaScript",         // .es, over Erlang, and .gs, over GLSL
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

/// Defines the supported languages and their grammars. The last ones are those whose name is a
/// single word and whose crate has one grammar.
macro_rules! languages {
    (
        $($($name:literal)|+ $($grammar:ident)::+)*
        $($word:ident $crate_name:ident)*
    ) => {
        const LANGUAGES: &[&str] = &["fish", $($($name,)+)* $(stringify!($word),)*];

        fn grammar(language: &str) -> Option<Language> {
            Some(match language {
                // These are not listed because they are only kinds of file, not languages.
                "OCaml Interface" => tree_sitter_ocaml::LANGUAGE_OCAML_INTERFACE,
                "F# Signature" => tree_sitter_fsharp::LANGUAGE_SIGNATURE,
                // This crate has no constant like the others do, only a function that returns a
                // `Language`.
                "fish" => return Some(tree_sitter_fish::language()),
                $($($name)|+ => $($grammar)::+,)*
                $(stringify!($word) => $crate_name::LANGUAGE,)*
                _ => return None,
            }.into())
        }
    };
}

languages! {
    "OCaml" tree_sitter_ocaml::LANGUAGE_OCAML
    "PHP" tree_sitter_php::LANGUAGE_PHP
    "XML" | "SVG" | "XSLT" | "XML Property List" tree_sitter_xml::LANGUAGE_XML
    "F#" tree_sitter_fsharp::LANGUAGE_FSHARP
    "TypeScript" tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    "TSX" tree_sitter_typescript::LANGUAGE_TSX
    "Fortran Free Form" tree_sitter_fortran::LANGUAGE
    "C#" tree_sitter_c_sharp::LANGUAGE
    "C++" tree_sitter_cpp::LANGUAGE
    "GLSL" tree_sitter_glsl::LANGUAGE_GLSL
    "HLSL" tree_sitter_hlsl::LANGUAGE_HLSL
    "Objective-C" | "Objective-C++" tree_sitter_objc::LANGUAGE
    "Protocol Buffer" tree_sitter_proto::LANGUAGE
    "Apex" tree_sitter_sfapex::apex::LANGUAGE
    "Unix Assembly" | "Motorola 68K Assembly" tree_sitter_asm::LANGUAGE
    "Common Lisp" tree_sitter_commonlisp::LANGUAGE_COMMONLISP
    "Device Tree" tree_sitter_devicetree::LANGUAGE
    "Ignore List" konomanoasa_tree_sitter_gitignore::LANGUAGE
    "Emacs Lisp" tree_sitter_elisp::LANGUAGE
    "JSON with Comments" | "Jupyter Notebook" | "OASv2-json" | "OASv3-json" tree_sitter_json::LANGUAGE
    "OASv2-yaml" | "OASv3-yaml" tree_sitter_yaml::LANGUAGE
    "Gradle Kotlin DSL" tree_sitter_kotlin_ng::LANGUAGE
    "Go Module" tree_sitter_gomod_orchard::LANGUAGE
    "Go Checksums" tree_sitter_gosum_orchard::LANGUAGE
    "Pip Requirements" tree_sitter_requirements::LANGUAGE

    Ada tree_sitter_ada
    Assembly tree_sitter_asm
    Batchfile tree_sitter_batch
    C tree_sitter_c
    Clojure tree_sitter_clojure_orchard
    CMake tree_sitter_cmake
    CSS tree_sitter_css
    Cuda tree_sitter_cuda
    Dart tree_sitter_dart
    Diff tree_sitter_diff
    Dockerfile tree_sitter_dockerfile_orchard
    EditorConfig tree_sitter_ini
    Elixir tree_sitter_elixir
    Elm tree_sitter_elm
    Erlang tree_sitter_erlang
    Flow tree_sitter_flow
    Fortran tree_sitter_fortran
    GDScript tree_sitter_gdscript
    Gleam tree_sitter_gleam
    Go tree_sitter_go
    Haskell tree_sitter_haskell
    HCL tree_sitter_hcl
    HIP tree_sitter_cuda
    HTML tree_sitter_html
    INI tree_sitter_ini
    Java tree_sitter_java
    JavaScript tree_sitter_flow
    JSON tree_sitter_json
    Julia tree_sitter_julia
    Kconfig tree_sitter_kconfig
    Kotlin tree_sitter_kotlin_ng
    LLVM tree_sitter_llvm
    Lua tree_sitter_lua
    Makefile tree_sitter_make
    Markdown tree_sitter_md
    MATLAB tree_sitter_matlab
    MLIR tree_sitter_mlir
    Newick tree_sitter_newick
    Nix tree_sitter_nix
    OpenCL tree_sitter_c
    Pascal tree_sitter_pascal
    Perl tree_sitter_perl
    PowerShell tree_sitter_powershell
    Python tree_sitter_python
    QML tree_sitter_qmljs
    R tree_sitter_r
    Racket tree_sitter_racket
    reStructuredText tree_sitter_rst
    Ruby tree_sitter_ruby
    Rust tree_sitter_rust
    Scala tree_sitter_scala
    Scheme tree_sitter_scheme
    Shell tree_sitter_bash
    Solidity tree_sitter_solidity
    SQL tree_sitter_sequel
    Starlark tree_sitter_starlark
    Swift tree_sitter_swift
    TeX codebook_tree_sitter_latex
    TOML tree_sitter_toml_ng
    VHDL tree_sitter_vhdl
    YAML tree_sitter_yaml
    Zig tree_sitter_zig
}

/// Finds the language of a file, which is not necessarily a supported one.
fn detect_language(path: &str, source: &str) -> Result<&'static str> {
    Ok(match path.rsplit('.').next().unwrap() {
        "mli" => "OCaml Interface",
        "fsi" => "F# Signature",
        "tsx" => "TSX", // Even if it has a modeline for TypeScript
        // Linguist does not know these files.
        "dts" | "dtsi" | "dtso" | "its" => "Device Tree",
        "nwk" | "nh" | "nhx" => "Newick",
        "ilproj" => "XML",
        "arb" => "JSON",
        "frag" => "GLSL",
        "fir" => "MLIR",    // Fortran IR, from LLVM's Flang
        "fixed" => "Rust",  // Expected output of Clippy's fixes
        "td" => "TableGen", // Linguist takes it for C++ if it has a comment for Emacs
        // From the Rust compiler, unlike LLVM's, which is YAML
        "mir" if source.starts_with("//") => "Rust MIR",
        _ if path.ends_with(".js.flow") => "Flow",
        // Configuration of LLVM's test runner
        _ if path.ends_with("lit.cfg") || path.ends_with("lit.local.cfg") => "Python",
        _ if Path::new(path).file_prefix() == Some("Kconfig".as_ref()) => "Kconfig",
        _ => linguist::detect_language(path, Some(source))
            // Very long lines can exceed the backtracking limit of Linguist's regexes.
            .or_else(|_| {
                linguist::detect_language(path, Some(&source[..source.floor_char_boundary(1000)]))
            })?
            .iter()
            .map(|language| language.name)
            .min_by_key(|name| {
                DEFAULT_LANGUAGES
                    .iter()
                    .position(|default| default == name)
                    .unwrap_or(usize::MAX)
            })
            .unwrap_or_default(),
    })
}

/// Splits source code into tokens: the pieces of text owned by each syntax node, in order,
/// leaving out comments. A leaf owns all of its text. Any other node owns the text between its
/// children. That is trimmed, and dropped if it is only whitespace, unless it is literal text.
fn slices<'a>(source: &'a str, language: &Language) -> Vec<&'a str> {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(language).unwrap();
    let tree = parser.parse(source, None).unwrap();

    let root = tree.root_node();
    let mut slices = vec![];
    // This is after any byte order mark.
    let mut position = root.start_byte();
    // Where the next piece of text ends, whether to keep its whitespace, and the node that
    // starts there with the kind of its parent, if it is not the end of a node. `Node::parent`
    // is slow because it searches from the root.
    let mut stack = vec![(position, true, Some((root, "")))];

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
        let kind = node.kind();
        let end = node.end_byte();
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
                (root.kind(), kind),
                // Device Tree and MLIR: `"..."`, around escapes
                ("document" | "toplevel", "string_literal")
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
    let name = path.to_string_lossy().replace(MAIN_SEPARATOR, "/");

    if name.contains(char::is_control) {
        format!("{name:?}")
    } else {
        name
    }
}

/// Lists a directory and everything in it that Git does not ignore, or a single file.
/// Uses all cores divided by `denominator`, for running several at once.
fn walk(path: &str, denominator: usize) -> Result<Vec<(FileType, PathBuf)>> {
    let (sender, receiver) = std::sync::mpsc::channel();
    ignore::WalkBuilder::new(path)
        .hidden(false)
        // Git's own directory is not part of the working tree.
        .filter_entry(|entry| entry.file_name() != ".git")
        .threads(rayon::current_num_threads().div_ceil(denominator))
        .build_parallel()
        .run(|| {
            Box::new(|entry| {
                sender
                    .send(entry.map(|entry| (entry.file_type().unwrap(), entry.into_path())))
                    .unwrap();
                ignore::WalkState::Continue
            })
        });
    drop(sender);
    Ok(receiver.into_iter().collect::<Result<_, _>>()?)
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

    let output = inner_main(std::env::args_os().skip(1), &|| {
        io::read_to_string(io::stdin())
    })
    // Invalid arguments, `--help` or `--version`.
    .or_else(|error| -> Result<_> { error.downcast::<clap::Error>()?.exit() })?;

    match anstream::stdout().write_all(output.as_bytes()) {
        // The reader, such as `head`, can exit without reading everything.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => Ok(result?),
    }
}

/// The contents of each file before and after, by name. `None` if it is missing on that side.
type Files = BTreeMap<PathBuf, [Option<Vec<u8>>; 2]>;

/// Reads a file, or every file in a directory by its path relative to the directory. A file given
/// directly is named `name`. Uses all cores divided by `denominator`.
fn read(path: &str, name: &str, denominator: usize) -> Result<Vec<(PathBuf, Vec<u8>)>> {
    walk(path, denominator)?
        .par_iter()
        .filter(|(file_type, _)| !file_type.is_dir())
        .map(|(file_type, location)| {
            let given = location == Path::new(path);
            let name = if given {
                name.into()
            } else {
                location.strip_prefix(path).unwrap().to_path_buf()
            };

            // Errors from `walk` include the path, but those from `std` don't.
            let with_path = |error| anyhow::anyhow!("{}: {error}", display(location));

            // Read anything that was asked for by name. In a directory, read only files and links
            // to them, which `git difftool -d` uses. Others can fail, such as links to
            // directories, or wait forever, such as pipes.
            let contents = if given
                || file_type.is_file()
                || location.metadata().map_err(with_path)?.is_file()
            {
                std::fs::read(location).map_err(with_path)?
            } else {
                // Unsupported, because of the NUL, and different from any other.
                format!("\0{location:?}").into()
            };

            Ok((name, contents))
        })
        .collect()
}

/// Finds the files that were moved, and says where to and from. Only unchanged files count, and
/// if several have the same contents they are paired up in order of name.
fn moves(files: &Files) -> BTreeMap<&PathBuf, String> {
    let mut moves = BTreeMap::new();
    for (from, contents) in files {
        if let [old, None] = contents
            && let Some((to, _)) = files.iter().find(|(to, other)| {
                other[0].is_none() && other[1] == *old && !moves.contains_key(to)
            })
        {
            moves.insert(from, format!("moved to {}", display(to)));
            moves.insert(to, format!("moved from {}", display(from)));
        }
    }
    moves
}

/// The text of a file, or `None` if it is binary.
fn text(contents: &[u8]) -> Option<&str> {
    str::from_utf8(contents)
        .ok()
        .filter(|text| !text.contains('\0'))
}

/// Counts the tokens in a file, detecting its language from the given path. `None` if it is not
/// supported.
fn count(contents: &[u8], path: &str) -> Result<Option<usize>> {
    let Some(source) = text(contents) else {
        return Ok(None);
    };
    let language = grammar(detect_language(path, source)?);
    Ok(language.map(|language| slices(source, &language).len()))
}

/// Counts the tokens removed from and added to a file, detecting each side's language from the
/// given path. `None` if it is not supported.
fn delta(contents: &[Option<Vec<u8>>; 2], paths: [&str; 2]) -> Result<Option<[usize; 2]>> {
    // A missing file is the same as an empty one.
    let mut sources = [""; 2];
    let mut languages = [None, None];

    for i in [0, 1] {
        if let Some(contents) = &contents[i] {
            let Some(source) = text(contents) else {
                return Ok(None);
            };
            sources[i] = source;
            languages[i] = grammar(detect_language(paths[i], source)?);
        }
    }

    // A side in an unsupported language is parsed as the other side's.
    let [old, new] = languages.each_ref().map(Option::as_ref);
    let Some(fallback) = old.or(new) else {
        return Ok(None);
    };

    let (old, new) = rayon::join(
        || slices(sources[0], old.unwrap_or(fallback)),
        || slices(sources[1], new.unwrap_or(fallback)),
    );
    Ok(Some(diff(&old, &new)))
}

/// Counts the tokens removed and added between two lists of tokens.
fn diff(old: &[&str], new: &[&str]) -> [usize; 2] {
    let mut delta = [old.len(), new.len()];

    // Patience gives smaller diffs than the default Myers, whose heuristics kick in on long
    // lists, and is about as fast. RawMyers is minimal but far too slow on large rewrites.
    for op in similar::capture_diff_slices(similar::Algorithm::Patience, old, new) {
        if let similar::DiffOp::Equal { len, .. } = op {
            delta = delta.map(|count| count - len);
        }
    }

    delta
}

/// Runs `f` on every item in parallel, starting with the largest, so that the other threads are
/// not left waiting for it at the end.
fn largest_first<T: Send, R: Send>(
    mut items: Vec<T>,
    size: impl Fn(&T) -> usize,
    f: impl Fn(T) -> Result<R> + Sync + Send,
) -> Result<Vec<R>> {
    items.sort_by_key(|item| std::cmp::Reverse(size(item)));
    items.into_iter().par_bridge().map(f).collect()
}

/// Adds up the counts of the supported files. `None` if there are files and none is supported.
fn sum<T: Default + Copy>(counts: &[Option<T>], add: fn(T, T) -> T) -> Option<T> {
    let total = counts.iter().flatten().copied().reduce(add);
    total.or(counts.is_empty().then(T::default))
}

/// Formats a count of tokens.
fn show_count(count: Option<usize>) -> String {
    count.map_or("<unsupported>".into(), |count| count.to_string())
}

/// Formats the tokens removed and added. With `net`, the smaller amount is subtracted from both,
/// leaving only a net addition or removal.
fn show_delta(delta: Option<[usize; 2]>, net: bool) -> String {
    let Some([removed, added]) = delta else {
        return "<unsupported>".into();
    };
    let common = net as usize * added.min(removed);
    if added.max(removed) == common {
        return "0".into();
    }
    [("32m+", added), ("31m-", removed)]
        .map(|(sign, amount)| match amount - common {
            0 => String::new(),
            amount => format!("\x1b[{sign}{amount}\x1b[0m"),
        })
        .join(" ")
        .trim()
        .into()
}

/// Lays out what to show for each file, followed by the total.
fn table(rows: &BTreeMap<&PathBuf, String>, total: &str, comparison: bool) -> String {
    let width = rows
        .keys()
        .map(|name| display(name).chars().count())
        .max()
        .unwrap_or(0);
    let rows: String = rows
        .iter()
        .map(|(name, value)| format!(" {:width$} | {value}\n", display(name)))
        .collect();

    format!(
        "{rows} {} {}file{}, {total} tokens total\n",
        rows.lines().count(),
        if comparison { "changed " } else { "" },
        if rows.lines().count() == 1 { "" } else { "s" },
    )
}

/// The last part of a path, which names a file given directly.
fn file_name(path: &str) -> &str {
    path.rsplit(is_separator).next().unwrap()
}

/// The path to read, or `None` for the null device, which is the same as no file.
fn readable(path: &str) -> Option<&str> {
    match path {
        // Git passes this for added and deleted files, and Git for Windows' shell can translate
        // it to the NUL device.
        "/dev/null" => None,
        path if cfg!(windows) && path.trim_end_matches(':').eq_ignore_ascii_case("nul") => None,
        "-" => Some("./-"), // `walk` would take it to mean stdin.
        path => Some(path),
    }
}

/// Runs the program with the given arguments, not including the program name, and returns
/// what it should print. `read_stdin` is only called if no path is given.
fn inner_main(
    args: impl IntoIterator<Item: Into<std::ffi::OsString> + Clone>,
    read_stdin: &dyn Fn() -> io::Result<String>,
) -> Result<String> {
    let args = Args::try_parse_from(args)?;

    if args.list_languages {
        let mut names = LANGUAGES.to_vec();
        names.sort_by_key(|name| name.to_lowercase());
        return Ok(names.join("\n") + "\n");
    }

    match (&args.path, &args.new_path) {
        (Some(old), Some(new)) => compare(&args, old, new),
        (path, _) => count_all(&args, path.as_deref(), read_stdin),
    }
}

/// Counts the tokens in a file, every file in a directory, or stdin if `path` is `None`.
fn count_all(
    args: &Args,
    path: Option<&str>,
    read_stdin: &dyn Fn() -> io::Result<String>,
) -> Result<String> {
    let (files, dir) = match path.map(readable) {
        None => (vec![("-".into(), read_stdin()?.into())], false),
        Some(None) => (vec![], false),
        Some(Some(path)) => (read(path, file_name(path), 1)?, Path::new(path).is_dir()),
    };

    let counts = largest_first(
        files,
        |(_, contents)| contents.len(),
        |(name, contents)| {
            let name_lossy = name.to_string_lossy();
            let path = args.filename.as_deref().unwrap_or(&name_lossy);
            let count = count(&contents, path)?;
            Ok((name, count))
        },
    )?;

    let total = show_count(sum(
        &counts.iter().map(|count| count.1).collect::<Vec<_>>(),
        Add::add,
    ));
    if args.oneline || !(args.summary || dir) {
        return Ok(total + "\n");
    }

    let rows = counts
        .iter()
        .map(|(name, count)| (name, show_count(*count)))
        .collect();
    Ok(table(&rows, &total, false))
}

/// Counts the tokens removed and added between two files or directories.
fn compare(args: &Args, old: &str, new: &str) -> Result<String> {
    let names = [old, new].map(file_name);
    let paths = [old, new].map(readable);
    let any_dir = paths.iter().flatten().any(|path| Path::new(path).is_dir());

    // Two files are compared with each other even if their names differ.
    let sides = paths
        .into_par_iter()
        .enumerate()
        .map(|(i, path)| match path {
            Some(path) => read(path, names[if any_dir { i } else { 1 }], 2),
            None => Ok(vec![]),
        });

    let mut files = Files::new();
    for (i, side) in sides.collect::<Result<Vec<_>>>()?.into_iter().enumerate() {
        for (name, contents) in side {
            files.entry(name).or_default()[i] = Some(contents);
        }
    }

    let mut rows = moves(&files);
    let list = args.summary || any_dir;

    let changed: Vec<_> = files
        .iter()
        .filter(|(name, [old, new])| !(rows.contains_key(name) || list && old == new))
        .collect();

    let deltas = largest_first(
        changed,
        |(_, contents)| contents.iter().flatten().map(Vec::len).sum(),
        |(name, contents)| {
            let name_lossy = name.to_string_lossy();
            let paths = match &args.filename {
                Some(filename) => [filename.as_str(); 2],
                None if any_dir => [&*name_lossy; 2],
                None => names,
            };
            Ok((name, delta(contents, paths)?))
        },
    )?;

    // Moved files count as unchanged.
    let mut sums: Vec<_> = deltas.iter().map(|delta| delta.1).collect();
    if !rows.is_empty() {
        sums.push(Some([0; 2]));
    }
    let total = show_delta(sum(&sums, |[a, b], [c, d]| [a + c, b + d]), args.net);

    if args.oneline || !list {
        return Ok(total + "\n");
    }

    for (name, delta) in deltas {
        rows.insert(name, show_delta(delta, args.net));
    }
    Ok(table(&rows, &total, true))
}
