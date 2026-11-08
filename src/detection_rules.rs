use std::{ffi::OsStr, path::Path, sync::LazyLock};

use regex::Regex;
use tree_sitter::Language;

macro_rules! rules {
    ($(
        $language:ident $(:: $grammar:ident)?, $file_types:expr
        $(, $first_line:literal)?
        $(, content: $content:literal)?;
    )*) => {
        // Language, file types, first-line regex, content regex.
        static RULES: LazyLock<Vec<(Language, &str, Option<Regex>, Option<Regex>)>> = LazyLock::new(|| vec![$((
            rules!(@language $language $($grammar)?).into(),
            $file_types,
            rules!(@option $($first_line)?),
            rules!(@option $($content)?),
        )),*]);
    };
    (@option $value:expr) => { Some(Regex::new($value).expect("invalid detection regex")) };
    (@option) => { None };
    (@language $language:ident $grammar:ident) => { $language::$grammar };
    (@language $language:ident) => { $language::LANGUAGE };
}

// Rules are in priority order. Grammars default to LANGUAGE; an optional regex
// after the slash-separated file types matches the first line; content regexes are labeled.
rules! {
    tree_sitter_bash,
        "sh/bash/.bashrc/.bash_profile/ebuild/eclass/.profile/.bash_login/.bash_logout",
        r#"^#!.*\b(sh|bash|dash)\b.*$"#;
    tree_sitter_c_sharp, "cs/csx";
    tree_sitter_c, "c/h";
    tree_sitter_clojure_orchard,
        "clj/cljs/cljc/edn/bb",
        r#"^#!.*\b(?:clojure|bb)\b"#;
    tree_sitter_cmake, "cmake/CMakeLists.txt/cmake.in";
    tree_sitter_cpp,
        "cc/cpp/cxx/hpp/hxx/h/c++/hh/h++/C/H",
        content: r#"\b(?:namespace|template|class)\b|\bstd::"#;
    tree_sitter_css, "css";
    tree_sitter_dart, "dart", r#"^#!.*\bdart\b"#;
    tree_sitter_dockerfile_orchard,
        "Dockerfile/dockerfile/docker/Containerfile/container";
    tree_sitter_go, "go";
    tree_sitter_haskell,
        "hs/hs-boot",
        r#"^#!.*\b(?:runhaskell|runghc)\b"#;
    tree_sitter_hcl, "hcl/tf/tfvars";
    tree_sitter_html, "html/htm/xhtml";
    tree_sitter_java, "java", r#"^#!.*\bjava\b"#;
    tree_sitter_javascript,
        "js/mjs/cjs/jsx",
        r#"^#!.*\b(?:node|nodejs)\b"#;
    tree_sitter_json, "json";
    tree_sitter_julia, "jl", r#"^#!.*\bjulia\b"#;
    tree_sitter_kotlin_ng, "kt/kts", r#"^#!.*\b(?:kotlin|kscript)\b"#;
    tree_sitter_lua,
        "lua",
        r#"^#!.*\b(?:lua(?:[0-9]+(?:\.[0-9]+)*)?|luajit)\b"#;
    tree_sitter_make,
        "makefile/Makefile/MAKEFILE/GNUmakefile/mk/mak/dsp/Makefile.am/Makefile.in";
    tree_sitter_md, "md/markdown/mdown/mdwn/mkd/mkdn/mkdown/mdtxt/mdtext";
    tree_sitter_matlab,
        "m",
        r#"^#!.*\boctave(?:-cli)?\b"#,
        content: r#"(?m)^\s*(?:%|function\b|classdef\b|(?:clear|clc|close)\b|[A-Za-z_]\w*\s*(?:=|\())|\b(?:end|endfunction)\s*$|\.[*^/]"#;
    tree_sitter_ocaml::LANGUAGE_OCAML, "ml", r#"^#!.*\bocaml\b"#;
    tree_sitter_ocaml::LANGUAGE_OCAML_INTERFACE, "mli";
    tree_sitter_php::LANGUAGE_PHP,
        "php/php3/php4/php5/php7/php8/phtml",
        r#"^#!.*\bphp(?:[0-9]+(?:\.[0-9]+)*)?\b|^\s*<\?php\b"#;
    tree_sitter_powershell,
        "ps1/psm1/psd1",
        r#"^#!.*\b(?:pwsh|powershell)\b"#;
    tree_sitter_python,
        "py/pyi/pyw",
        r#"^#!.*\b(?:python|pypy)(?:[0-9]+(?:\.[0-9]+)*)?\b"#;
    tree_sitter_r, "R/r", r#"^#!.*\bRscript\b"#;
    tree_sitter_ruby,
        "rb/rake/gemspec/Gemfile/Rakefile/Guardfile/Vagrantfile/Brewfile",
        r#"^#!.*\b(?:ruby(?:[0-9]+(?:\.[0-9]+)*)?|jruby)\b"#;
    tree_sitter_rust, "rs";
    tree_sitter_scala, "scala/sbt/sc", r#"^#!.*\b(?:scala|amm)\b"#;
    tree_sitter_solidity, "sol";
    tree_sitter_toml_ng, "toml/Cargo.lock";
    tree_sitter_toon, "toon";
    tree_sitter_xml::LANGUAGE_XML,
        "xml/svg/xsd/xslt/xsl/rng/xaml/axaml/csproj/fsproj/vbproj/props/targets/resx",
        r#"^\s*<\?xml\b"#;
    tree_sitter_xml::LANGUAGE_DTD, "dtd";
    tree_sitter_yaml, "yml/yaml", r#"^%YAML(?:\s|$)"#;
    tree_sitter_zig, "zig";
    tree_sitter_fsharp::LANGUAGE_FSHARP,
        "fs/fsx",
        r#"^#!.*\b(?:dotnet\s+fsi|fsi)\b"#;
    tree_sitter_fsharp::LANGUAGE_SIGNATURE, "fsi";
    tree_sitter_starlark,
        "bzl/star/bazel/BUILD/WORKSPACE",
        r#"^#!.*\bstarlark\b"#;
    tree_sitter_typescript::LANGUAGE_TYPESCRIPT, "ts/mts/cts";
    tree_sitter_typescript::LANGUAGE_TSX, "tsx";
    tree_sitter_swift, "swift", r#"^#!.*\bswift\b"#;
    tree_sitter_perl,
        "pl/pm/t/psgi",
        r#"^#!.*\bperl(?:[0-9]+(?:\.[0-9]+)*)?\b"#;
    tree_sitter_objc,
        "m/h/objc",
        content: r#"@(?:interface|implementation|protocol|class|property|end|autoreleasepool|selector|synthesize|dynamic|try|catch|finally|throw|synchronized)\b|(?m)^\s*#\s*import\b|\z"#;
    tree_sitter_sequel, "sql";
    tree_sitter_elixir, "ex/exs", r#"^#!.*\belixir\b"#;
    tree_sitter_erlang, "erl/hrl/escript", r#"^#!.*\bescript\b"#;
    tree_sitter_fortran, "f/for/ftn/f77/f90/f95/f03/f08/f18";
    tree_sitter_nix, "nix", r#"^#!.*\bnix-shell\b"#;
    tree_sitter_proto, "proto";
}

pub(crate) fn detect(path: &Path, source: &str) -> Option<&'static Language> {
    // Preserve detection by extension even with a non-UTF-8 filename stem.
    let filename = path
        .file_name()
        .and_then(OsStr::to_str)
        .or_else(|| path.extension().and_then(OsStr::to_str))
        .unwrap_or_default();
    let first_line = source
        .strip_prefix('\u{feff}')
        .unwrap_or(source)
        .lines()
        .next()
        .unwrap_or_default();
    // Filename matches outrank first-line matches; content breaks ties.
    RULES
        .iter()
        // max_by_key keeps the last equal maximum; reverse to preserve rule priority.
        .rev()
        .filter_map(|(language, file_types, first_line_rule, content)| {
            // A file type matches the whole name or a suffix after a dot.
            let filename_rank = file_types
                .split_terminator('/')
                .filter_map(|file_type| {
                    let (prefix, suffix) =
                        filename.split_at_checked(filename.len().checked_sub(file_type.len())?)?;
                    (suffix.eq_ignore_ascii_case(file_type)
                        && (prefix.is_empty() || prefix.ends_with('.')))
                    .then_some((file_type.len(), suffix == file_type))
                })
                .max();
            (filename_rank.is_some()
                || first_line_rule
                    .as_ref()
                    .is_some_and(|regex| regex.is_match(first_line)))
            .then(|| {
                (
                    (
                        filename_rank,
                        // An absent rule ties a zero-length match and beats a failed match.
                        content
                            .as_ref()
                            .map_or(Some(0), |regex| regex.find(source).map(|m| m.len())),
                    ),
                    language,
                )
            })
        })
        .max_by_key(|(rank, _)| *rank)
        .map(|(_, language)| language)
}
