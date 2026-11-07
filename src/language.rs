use tree_sitter::Language;

pub fn from_name(name: &str) -> Language {
    match name {
        "rust" => tree_sitter_rust::LANGUAGE,
        "python" => tree_sitter_python::LANGUAGE,
        "javascript" => tree_sitter_javascript::LANGUAGE,
        "typescript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX,
        "json" => tree_sitter_json::LANGUAGE,
        "c" => tree_sitter_c::LANGUAGE,
        "cpp" => tree_sitter_cpp::LANGUAGE,
        "go" => tree_sitter_go::LANGUAGE,
        "fsharp" => tree_sitter_fsharp::LANGUAGE_FSHARP,
        "fsharp_signature" => tree_sitter_fsharp::LANGUAGE_SIGNATURE,
        "c-sharp" => tree_sitter_c_sharp::LANGUAGE,
        "clojure_orchard" => tree_sitter_clojure_orchard::LANGUAGE,
        "scala" => tree_sitter_scala::LANGUAGE,
        "kotlin" => tree_sitter_kotlin_ng::LANGUAGE,
        "java" => tree_sitter_java::LANGUAGE,
        "xml" => tree_sitter_xml::LANGUAGE_XML,
        "dtd" => tree_sitter_xml::LANGUAGE_DTD,
        "yaml" => tree_sitter_yaml::LANGUAGE,
        "toon" => tree_sitter_toon::LANGUAGE,
        "ocaml" => tree_sitter_ocaml::LANGUAGE_OCAML,
        "ocaml_interface" => tree_sitter_ocaml::LANGUAGE_OCAML_INTERFACE,
        "ocaml_type" => tree_sitter_ocaml::LANGUAGE_OCAML_TYPE,
        "haskell" => tree_sitter_haskell::LANGUAGE,
        "starlark" => tree_sitter_starlark::LANGUAGE,
        "swift" => tree_sitter_swift::LANGUAGE,
        "dart" => tree_sitter_dart::LANGUAGE,
        "perl" => tree_sitter_perl::LANGUAGE,
        "objc" => tree_sitter_objc::LANGUAGE,
        "cmake" => tree_sitter_cmake::LANGUAGE,
        "make" => tree_sitter_make::LANGUAGE,
        "lua" => tree_sitter_lua::LANGUAGE,
        "ruby" => tree_sitter_ruby::LANGUAGE,
        "php" => tree_sitter_php::LANGUAGE_PHP,
        "php_only" => tree_sitter_php::LANGUAGE_PHP_ONLY,
        "bash" => tree_sitter_bash::LANGUAGE,
        "powershell" => tree_sitter_powershell::LANGUAGE,
        "html" => tree_sitter_html::LANGUAGE,
        "css" => tree_sitter_css::LANGUAGE,
        "sql" => tree_sitter_sequel::LANGUAGE,
        "r" => tree_sitter_r::LANGUAGE,
        "julia" => tree_sitter_julia::LANGUAGE,
        "elixir" => tree_sitter_elixir::LANGUAGE,
        "erlang" => tree_sitter_erlang::LANGUAGE,
        "zig" => tree_sitter_zig::LANGUAGE,
        "toml" => tree_sitter_toml_ng::LANGUAGE,
        "dockerfile_orchard" => tree_sitter_dockerfile_orchard::LANGUAGE,
        "fortran" => tree_sitter_fortran::LANGUAGE,
        "matlab" => tree_sitter_matlab::LANGUAGE,
        "hcl" => tree_sitter_hcl::LANGUAGE,
        "terraform" => tree_sitter_hcl::LANGUAGE,
        "nix" => tree_sitter_nix::LANGUAGE,
        "solidity" => tree_sitter_solidity::LANGUAGE,
        "proto" => tree_sitter_proto::LANGUAGE,
        _ => panic!("unsupported grammar '{name}'"),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::from_name;
    use crate::detection::LanguageDetector;
    use std::path::Path;

    fn language(name: &str) -> tree_sitter::Language {
        from_name(name)
    }

    #[test]
    fn shared_parser_grammar_names() {
        assert_eq!(language("hcl"), language("terraform"));
    }

    #[test]
    #[should_panic(expected = "unsupported grammar 'csharp'")]
    fn unknown_grammar_names_panic() {
        from_name("csharp");
    }
    use tree_sitter::Parser;

    #[test]
    fn supported_grammars_parse_representative_source_without_errors() {
        let detector = LanguageDetector::bundled().unwrap();
        for (filename, source) in [
            ("sample.rs", "fn main() { let x = 1; }"),
            ("sample.py", "def double(x):\n    return x * 2\n"),
            ("sample.jsx", "const view = <div>Hello</div>;"),
            ("sample.ts", "const x: number = 1;"),
            ("sample.tsx", "const view = <div>Hello</div>;"),
            ("sample.json", "[1, 2]"),
            ("sample.dtd", "<!ELEMENT greeting (#PCDATA)>"),
            ("sample.c", "int main(void) { return 0; }"),
            (
                "sample.cpp",
                "template<class T> T twice(T x) { return x + x; }",
            ),
            ("sample.go", "package main\nfunc main() {}\n"),
            ("sample.fs", "module Sample\nlet double x = x * 2\n"),
            ("sample.fsx", "let x = 1\n"),
            (
                "commented.fs",
                "// Leading\nmodule Sample\n(* Block *)\n/// Docs\nlet x = 1 // Trailing\n",
            ),
            ("sample.fsi", "module Sample\nval double: int -> int\n"),
            (
                "sample.cs",
                "class Sample { int Double(int x) { return x * 2; } }",
            ),
            ("sample.clj", "(defn double [x] (* x 2))\n"),
            ("sample.cljs", "(def x 1)\n"),
            ("sample.cljc", "(def x #?(:clj 1 :cljs 2))\n"),
            ("sample.edn", "{:name \"sample\" :values [1 2]}\n"),
            ("sample.scala", "object Sample { val x = 1 }\n"),
            ("sample.kt", "fun double(x: Int): Int { return x * 2 }\n"),
            (
                "sample.java",
                "class Sample { int twice(int x) { return x * 2; } }",
            ),
            (
                "sample.xml",
                "<?xml version=\"1.0\"?><root><item id=\"1\"/></root>",
            ),
            ("sample.yaml", "name: sample\nvalues:\n  - 1\n  - 2\n"),
            ("sample.toon", "name: sample\nvalues[2]: 1,2\n"),
            ("table.toon", "users[2]{id,name}:\n  1,Ada\n  2,Bob\n"),
            ("sample.ml", "let double x = x * 2\n"),
            ("sample.mli", "val double : int -> int\n"),
            ("sample.hs", "module Sample where\ndouble x = x * 2\n"),
            (
                "sample.bzl",
                "load(\"//tools:defs.bzl\", \"rule\")\nx = [1, 2]\n",
            ),
            (
                "BUILD",
                "filegroup(name = \"sample\", srcs = [\"sample.txt\"])\n",
            ),
            (
                "sample.swift",
                "func twice(_ x: Int) -> Int { return x * 2 }\n",
            ),
            ("sample.dart", "int twice(int x) => x * 2;\n"),
            ("sample.pl", "use strict;\nmy $x = 1;\nprint $x;\n"),
            (
                "sample.m",
                "@interface Sample\n- (int)twice:(int)x;\n@end\n",
            ),
            (
                "CMakeLists.txt",
                "cmake_minimum_required(VERSION 3.20)\nproject(Sample)\nadd_executable(sample main.c)\n",
            ),
            ("Makefile", "CC = cc\nall: main.c\n\t$(CC) main.c -o main\n"),
            (
                "sample.lua",
                "local function twice(x)\n  return x * 2\nend\n",
            ),
            ("sample.rb", "def twice(x)\n  x * 2\nend\n"),
            (
                "sample.php",
                "<?php\nfunction twice(int $x): int { return $x * 2; }\n",
            ),
            ("sample.sh", "twice() { echo $(( $1 * 2 )); }\n"),
            ("sample.ps1", "function Double($x) { return $x * 2 }\n"),
            (
                "sample.html",
                "<!DOCTYPE html><html><body><p>Hello</p></body></html>",
            ),
            ("sample.css", "body { color: red; margin: 0; }\n"),
            ("sample.sql", "SELECT id, name FROM users WHERE id > 1;\n"),
            ("sample.R", "twice <- function(x) { x * 2 }\n"),
            ("sample.jl", "function twice(x)\n  return x * 2\nend\n"),
            (
                "sample.ex",
                "defmodule Sample do\n  def twice(x), do: x * 2\nend\n",
            ),
            (
                "sample.erl",
                "-module(sample).\n-export([twice/1]).\ntwice(X) -> X * 2.\n",
            ),
            ("sample.zig", "pub fn twice(x: i32) i32 { return x * 2; }\n"),
            (
                "sample.toml",
                "[package]\nname = \"sample\"\nversion = \"1.0\"\n",
            ),
            (
                "Dockerfile",
                "FROM alpine:3.20\nRUN echo hello\nCMD [\"sh\"]\n",
            ),
            (
                "sample.f90",
                "program sample\n  implicit none\n  integer :: x\n  x = 1\nend program sample\n",
            ),
            ("matrix.m", "function y = twice(x)\n  y = x * 2;\nend\n"),
            ("sample.hcl", "service \"web\" {\n  port = 8080\n}\n"),
            ("sample.tf", "resource \"null_resource\" \"sample\" {}\n"),
            ("sample.nix", "{ pkgs }: { value = 1; }\n"),
            (
                "sample.sol",
                "pragma solidity ^0.8.0;\ncontract Sample { uint public x = 1; }\n",
            ),
            (
                "sample.proto",
                "syntax = \"proto3\";\nmessage Sample { string name = 1; }\n",
            ),
        ] {
            let language = detector.detect(Path::new(filename), source).unwrap();
            let mut parser = Parser::new();
            parser.set_language(&language).unwrap();
            let tree = parser.parse(source, None).unwrap();
            assert!(
                !tree.root_node().has_error(),
                "{filename}: {}",
                tree.root_node().to_sexp()
            );
        }
    }

    #[test]
    fn detects_language_variants_and_build_filenames() {
        let detector = LanguageDetector::bundled().unwrap();
        for (language, filenames) in [
            (language("fsharp"), &["code.fs", "script.fsx"][..]),
            (language("fsharp_signature"), &["code.fsi"][..]),
            (language("c-sharp"), &["code.cs", "script.csx"][..]),
            (
                language("clojure_orchard"),
                &[
                    "code.clj",
                    "code.cljs",
                    "code.cljc",
                    "data.edn",
                    "script.bb",
                ][..],
            ),
            (
                language("scala"),
                &["code.scala", "script.sc", "build.sbt"][..],
            ),
            (language("kotlin"), &["code.kt", "build.gradle.kts"][..]),
            (language("java"), &["code.java"][..]),
            (
                language("xml"),
                &[
                    "data.xml",
                    "schema.xsd",
                    "style.xsl",
                    "style.xslt",
                    "image.svg",
                    "View.xaml",
                    "View.axaml",
                    "App.csproj",
                    "App.fsproj",
                    "App.vbproj",
                    "build.props",
                    "build.targets",
                    "strings.resx",
                ][..],
            ),
            (
                language("yaml"),
                &["data.yaml", "data.yml", "DATA.YAML"][..],
            ),
            (language("toon"), &["data.toon"][..]),
            (language("ocaml"), &["code.ml"][..]),
            (language("ocaml_interface"), &["code.mli"][..]),
            (language("haskell"), &["code.hs"][..]),
            (
                language("starlark"),
                &[
                    "defs.bzl",
                    "code.star",
                    "BUILD",
                    "BUILD.bazel",
                    "WORKSPACE",
                    "WORKSPACE.bazel",
                    "MODULE.bazel",
                    "REPO.bazel",
                ][..],
            ),
            (language("swift"), &["app.swift", "Package.swift"][..]),
            (language("dart"), &["app.dart"][..]),
            (
                language("perl"),
                &["app.pl", "Module.pm", "test.t", "app.psgi"][..],
            ),
            (language("objc"), &["app.objc"][..]),
            (
                language("cmake"),
                &["CMakeLists.txt", "FindLib.cmake", "config.cmake.in"][..],
            ),
            (
                language("make"),
                &[
                    "Makefile",
                    "makefile",
                    "GNUmakefile",
                    "rules.mk",
                    "rules.mak",
                    "Makefile.am",
                    "Makefile.in",
                ][..],
            ),
            (language("lua"), &["app.lua"][..]),
            (
                language("ruby"),
                &[
                    "app.rb",
                    "rules.rake",
                    "library.gemspec",
                    "Gemfile",
                    "Rakefile",
                    "Guardfile",
                    "Vagrantfile",
                    "Brewfile",
                ][..],
            ),
            (language("php"), &["app.php", "app.php8", "view.phtml"][..]),
            (
                language("bash"),
                &["app.sh", "app.bash", ".bashrc", ".bash_profile", ".profile"][..],
            ),
            (
                language("powershell"),
                &["app.ps1", "Module.psm1", "Module.psd1"][..],
            ),
            (
                language("html"),
                &["page.html", "page.htm", "page.xhtml"][..],
            ),
            (language("css"), &["style.css"][..]),
            (language("sql"), &["query.sql"][..]),
            (language("r"), &["app.R", "app.r"][..]),
            (language("julia"), &["app.jl"][..]),
            (language("elixir"), &["app.ex", "mix.exs"][..]),
            (
                language("erlang"),
                &["app.erl", "app.hrl", "app.escript"][..],
            ),
            (language("zig"), &["app.zig"][..]),
            (language("toml"), &["Cargo.toml"][..]),
            (
                language("dockerfile_orchard"),
                &["Dockerfile", "Containerfile", "build.dockerfile"][..],
            ),
            (
                language("fortran"),
                &[
                    "app.f", "app.for", "app.ftn", "app.f77", "app.f90", "app.F90", "app.f95",
                    "app.f03", "app.f08", "app.f18",
                ][..],
            ),
            (language("hcl"), &["service.hcl"][..]),
            (language("terraform"), &["main.tf", "vars.tfvars"][..]),
            (language("nix"), &["default.nix"][..]),
            (language("solidity"), &["app.sol"][..]),
            (language("proto"), &["app.proto"][..]),
        ] {
            for filename in filenames {
                assert_eq!(
                    detector.detect(&Path::new("directory").join(filename), ""),
                    Some(language.clone()),
                    "{filename}"
                );
            }
        }
    }
}
