use tree_sitter::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceLanguage {
    Rust,
    Python,
    JavaScript,
    TypeScript,
    Tsx,
    Json,
    C,
    Cpp,
    Go,
    FSharp,
    FSharpSignature,
    CSharp,
    Clojure,
    Scala,
    Kotlin,
    Java,
    Xml,
    Yaml,
    Toon,
    Ocaml,
    OcamlInterface,
    Haskell,
    Starlark,
    Swift,
    Dart,
    Perl,
    ObjectiveC,
    ObjectiveCpp,
    CMake,
    Make,
    Lua,
    Ruby,
    Php,
    Bash,
    PowerShell,
    Html,
    Css,
    Sql,
    R,
    Julia,
    Elixir,
    Erlang,
    Zig,
    Toml,
    Dockerfile,
    Fortran,
    Matlab,
    Hcl,
    Terraform,
    Nix,
    Solidity,
    Protobuf,
}

impl SourceLanguage {
    pub fn from_name(name: &str) -> Result<Self, String> {
        match name.to_ascii_lowercase().as_str() {
            "rust" | "rs" => Ok(Self::Rust),
            "python" | "py" => Ok(Self::Python),
            "javascript" | "js" | "jsx" => Ok(Self::JavaScript),
            "typescript" | "ts" => Ok(Self::TypeScript),
            "tsx" => Ok(Self::Tsx),
            "json" => Ok(Self::Json),
            "c" => Ok(Self::C),
            "cpp" | "c++" => Ok(Self::Cpp),
            "go" => Ok(Self::Go),
            "fsharp" | "f#" | "f-sharp" => Ok(Self::FSharp),
            "fsharp-signature" | "fsharp_signature" | "fsi" => Ok(Self::FSharpSignature),
            "csharp" | "c#" | "c-sharp" | "cs" => Ok(Self::CSharp),
            "clojure" | "clojure_orchard" | "clj" => Ok(Self::Clojure),
            "scala" => Ok(Self::Scala),
            "kotlin" | "kt" => Ok(Self::Kotlin),
            "java" => Ok(Self::Java),
            "xml" => Ok(Self::Xml),
            "yaml" | "yml" => Ok(Self::Yaml),
            "toon" => Ok(Self::Toon),
            "ocaml" | "ml" => Ok(Self::Ocaml),
            "ocaml-interface" | "ocaml_interface" | "mli" => Ok(Self::OcamlInterface),
            "haskell" | "hs" => Ok(Self::Haskell),
            "starlark" | "bzl" => Ok(Self::Starlark),
            "swift" => Ok(Self::Swift),
            "dart" => Ok(Self::Dart),
            "perl" | "pl" => Ok(Self::Perl),
            "objc" | "objective-c" | "objective_c" => Ok(Self::ObjectiveC),
            "objcpp" | "objective-c++" | "objective-cpp" | "objective_cpp" => {
                Ok(Self::ObjectiveCpp)
            }
            "cmake" => Ok(Self::CMake),
            "make" | "makefile" => Ok(Self::Make),
            "lua" => Ok(Self::Lua),
            "ruby" | "rb" => Ok(Self::Ruby),
            "php" => Ok(Self::Php),
            "bash" | "shell" | "sh" => Ok(Self::Bash),
            "powershell" | "pwsh" | "ps1" => Ok(Self::PowerShell),
            "html" | "htm" => Ok(Self::Html),
            "css" => Ok(Self::Css),
            "sql" | "sequel" => Ok(Self::Sql),
            "r" | "rscript" => Ok(Self::R),
            "julia" | "jl" => Ok(Self::Julia),
            "elixir" | "ex" => Ok(Self::Elixir),
            "erlang" | "erl" => Ok(Self::Erlang),
            "zig" => Ok(Self::Zig),
            "toml" => Ok(Self::Toml),
            "dockerfile" | "dockerfile_orchard" | "containerfile" => Ok(Self::Dockerfile),
            "fortran" => Ok(Self::Fortran),
            "matlab" | "octave" => Ok(Self::Matlab),
            "hcl" => Ok(Self::Hcl),
            "terraform" | "tf" => Ok(Self::Terraform),
            "nix" => Ok(Self::Nix),
            "solidity" | "sol" => Ok(Self::Solidity),
            "proto" | "protobuf" => Ok(Self::Protobuf),
            _ => Err(format!("unsupported language '{name}'")),
        }
    }

    pub fn grammar(self) -> Language {
        match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::Python => tree_sitter_python::LANGUAGE.into(),
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Self::Json => tree_sitter_json::LANGUAGE.into(),
            Self::C => tree_sitter_c::LANGUAGE.into(),
            Self::Cpp => tree_sitter_cpp::LANGUAGE.into(),
            Self::Go => tree_sitter_go::LANGUAGE.into(),
            Self::FSharp => tree_sitter_fsharp::LANGUAGE_FSHARP.into(),
            Self::FSharpSignature => tree_sitter_fsharp::LANGUAGE_SIGNATURE.into(),
            Self::CSharp => tree_sitter_c_sharp::LANGUAGE.into(),
            Self::Clojure => tree_sitter_clojure_orchard::LANGUAGE.into(),
            Self::Scala => tree_sitter_scala::LANGUAGE.into(),
            Self::Kotlin => tree_sitter_kotlin_ng::LANGUAGE.into(),
            Self::Java => tree_sitter_java::LANGUAGE.into(),
            Self::Xml => tree_sitter_xml::LANGUAGE_XML.into(),
            Self::Yaml => tree_sitter_yaml::LANGUAGE.into(),
            Self::Toon => tree_sitter_toon::LANGUAGE.into(),
            Self::Ocaml => tree_sitter_ocaml::LANGUAGE_OCAML.into(),
            Self::OcamlInterface => tree_sitter_ocaml::LANGUAGE_OCAML_INTERFACE.into(),
            Self::Haskell => tree_sitter_haskell::LANGUAGE.into(),
            Self::Starlark => tree_sitter_starlark::LANGUAGE.into(),
            Self::Swift => tree_sitter_swift::LANGUAGE.into(),
            Self::Dart => tree_sitter_dart::LANGUAGE.into(),
            Self::Perl => tree_sitter_perl::LANGUAGE.into(),
            Self::ObjectiveC => tree_sitter_objc::LANGUAGE.into(),
            Self::ObjectiveCpp => tree_sitter_objcpp::LANGUAGE.into(),
            Self::CMake => tree_sitter_cmake::LANGUAGE.into(),
            Self::Make => tree_sitter_make::LANGUAGE.into(),
            Self::Lua => tree_sitter_lua::LANGUAGE.into(),
            Self::Ruby => tree_sitter_ruby::LANGUAGE.into(),
            Self::Php => tree_sitter_php::LANGUAGE_PHP.into(),
            Self::Bash => tree_sitter_bash::LANGUAGE.into(),
            Self::PowerShell => tree_sitter_powershell::LANGUAGE.into(),
            Self::Html => tree_sitter_html::LANGUAGE.into(),
            Self::Css => tree_sitter_css::LANGUAGE.into(),
            Self::Sql => tree_sitter_sequel::LANGUAGE.into(),
            Self::R => tree_sitter_r::LANGUAGE.into(),
            Self::Julia => tree_sitter_julia::LANGUAGE.into(),
            Self::Elixir => tree_sitter_elixir::LANGUAGE.into(),
            Self::Erlang => tree_sitter_erlang::LANGUAGE.into(),
            Self::Zig => tree_sitter_zig::LANGUAGE.into(),
            Self::Toml => tree_sitter_toml_ng::LANGUAGE.into(),
            Self::Dockerfile => tree_sitter_dockerfile_orchard::LANGUAGE.into(),
            Self::Fortran => tree_sitter_fortran::LANGUAGE.into(),
            Self::Matlab => tree_sitter_matlab::LANGUAGE.into(),
            Self::Hcl | Self::Terraform => tree_sitter_hcl::LANGUAGE.into(),
            Self::Nix => tree_sitter_nix::LANGUAGE.into(),
            Self::Solidity => tree_sitter_solidity::LANGUAGE.into(),
            Self::Protobuf => tree_sitter_proto::LANGUAGE.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SourceLanguage;
    use crate::detection::LanguageDetector;
    use std::path::Path;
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
                "sample.mm",
                "#import <Foundation/Foundation.h>\n#include <vector>\n@implementation Sample\n- (int)size { std::vector<int> xs = {1, 2}; return (int)xs.size(); }\n@end\n",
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
            parser.set_language(&language.grammar()).unwrap();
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
            (SourceLanguage::FSharp, &["code.fs", "script.fsx"][..]),
            (SourceLanguage::FSharpSignature, &["code.fsi"][..]),
            (SourceLanguage::CSharp, &["code.cs", "script.csx"][..]),
            (
                SourceLanguage::Clojure,
                &[
                    "code.clj",
                    "code.cljs",
                    "code.cljc",
                    "data.edn",
                    "script.bb",
                ][..],
            ),
            (
                SourceLanguage::Scala,
                &["code.scala", "script.sc", "build.sbt"][..],
            ),
            (SourceLanguage::Kotlin, &["code.kt", "build.gradle.kts"][..]),
            (SourceLanguage::Java, &["code.java"][..]),
            (
                SourceLanguage::Xml,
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
                SourceLanguage::Yaml,
                &["data.yaml", "data.yml", "DATA.YAML"][..],
            ),
            (SourceLanguage::Toon, &["data.toon"][..]),
            (SourceLanguage::Ocaml, &["code.ml"][..]),
            (SourceLanguage::OcamlInterface, &["code.mli"][..]),
            (SourceLanguage::Haskell, &["code.hs"][..]),
            (
                SourceLanguage::Starlark,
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
            (SourceLanguage::Swift, &["app.swift", "Package.swift"][..]),
            (SourceLanguage::Dart, &["app.dart"][..]),
            (
                SourceLanguage::Perl,
                &["app.pl", "Module.pm", "test.t", "app.psgi"][..],
            ),
            (SourceLanguage::ObjectiveC, &["app.objc"][..]),
            (SourceLanguage::ObjectiveCpp, &["app.mm"][..]),
            (
                SourceLanguage::CMake,
                &["CMakeLists.txt", "FindLib.cmake", "config.cmake.in"][..],
            ),
            (
                SourceLanguage::Make,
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
            (SourceLanguage::Lua, &["app.lua"][..]),
            (
                SourceLanguage::Ruby,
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
            (
                SourceLanguage::Php,
                &["app.php", "app.php8", "view.phtml"][..],
            ),
            (
                SourceLanguage::Bash,
                &["app.sh", "app.bash", ".bashrc", ".bash_profile", ".profile"][..],
            ),
            (
                SourceLanguage::PowerShell,
                &["app.ps1", "Module.psm1", "Module.psd1"][..],
            ),
            (
                SourceLanguage::Html,
                &["page.html", "page.htm", "page.xhtml"][..],
            ),
            (SourceLanguage::Css, &["style.css"][..]),
            (SourceLanguage::Sql, &["query.sql"][..]),
            (SourceLanguage::R, &["app.R", "app.r"][..]),
            (SourceLanguage::Julia, &["app.jl"][..]),
            (SourceLanguage::Elixir, &["app.ex", "mix.exs"][..]),
            (
                SourceLanguage::Erlang,
                &["app.erl", "app.hrl", "app.escript"][..],
            ),
            (SourceLanguage::Zig, &["app.zig"][..]),
            (SourceLanguage::Toml, &["Cargo.toml"][..]),
            (
                SourceLanguage::Dockerfile,
                &["Dockerfile", "Containerfile", "build.dockerfile"][..],
            ),
            (
                SourceLanguage::Fortran,
                &[
                    "app.f", "app.for", "app.ftn", "app.f77", "app.f90", "app.F90", "app.f95",
                    "app.f03", "app.f08", "app.f18",
                ][..],
            ),
            (SourceLanguage::Hcl, &["service.hcl"][..]),
            (SourceLanguage::Terraform, &["main.tf", "vars.tfvars"][..]),
            (SourceLanguage::Nix, &["default.nix"][..]),
            (SourceLanguage::Solidity, &["app.sol"][..]),
            (SourceLanguage::Protobuf, &["app.proto"][..]),
        ] {
            for filename in filenames {
                assert_eq!(
                    detector.detect(&Path::new("directory").join(filename), ""),
                    Some(language),
                    "{filename}"
                );
            }
        }
    }

    #[test]
    fn accepts_language_names_and_aliases() {
        for (name, language) in [
            ("F#", SourceLanguage::FSharp),
            ("fsharp", SourceLanguage::FSharp),
            ("fsharp-signature", SourceLanguage::FSharpSignature),
            ("C#", SourceLanguage::CSharp),
            ("csharp", SourceLanguage::CSharp),
            ("Clojure", SourceLanguage::Clojure),
            ("Scala", SourceLanguage::Scala),
            ("Kotlin", SourceLanguage::Kotlin),
            ("Java", SourceLanguage::Java),
            ("XML", SourceLanguage::Xml),
            ("JSON", SourceLanguage::Json),
            ("Yaml", SourceLanguage::Yaml),
            ("yml", SourceLanguage::Yaml),
            ("TOON", SourceLanguage::Toon),
            ("Ocaml", SourceLanguage::Ocaml),
            ("ocaml-interface", SourceLanguage::OcamlInterface),
            ("Haskell", SourceLanguage::Haskell),
            ("Starlark", SourceLanguage::Starlark),
            ("Swift", SourceLanguage::Swift),
            ("Dart", SourceLanguage::Dart),
            ("Perl", SourceLanguage::Perl),
            ("Objective-C", SourceLanguage::ObjectiveC),
            ("objc", SourceLanguage::ObjectiveC),
            ("Objective-C++", SourceLanguage::ObjectiveCpp),
            ("objcpp", SourceLanguage::ObjectiveCpp),
            ("CMake", SourceLanguage::CMake),
            ("Makefile", SourceLanguage::Make),
            ("Lua", SourceLanguage::Lua),
            ("Ruby", SourceLanguage::Ruby),
            ("PHP", SourceLanguage::Php),
            ("shell", SourceLanguage::Bash),
            ("Bash", SourceLanguage::Bash),
            ("PowerShell", SourceLanguage::PowerShell),
            ("pwsh", SourceLanguage::PowerShell),
            ("HTML", SourceLanguage::Html),
            ("CSS", SourceLanguage::Css),
            ("SQL", SourceLanguage::Sql),
            ("R", SourceLanguage::R),
            ("Julia", SourceLanguage::Julia),
            ("Elixir", SourceLanguage::Elixir),
            ("Erlang", SourceLanguage::Erlang),
            ("Zig", SourceLanguage::Zig),
            ("TOML", SourceLanguage::Toml),
            ("Dockerfile", SourceLanguage::Dockerfile),
            ("Fortran", SourceLanguage::Fortran),
            ("MATLAB", SourceLanguage::Matlab),
            ("HCL", SourceLanguage::Hcl),
            ("Terraform", SourceLanguage::Terraform),
            ("Nix", SourceLanguage::Nix),
            ("Solidity", SourceLanguage::Solidity),
            ("Protobuf", SourceLanguage::Protobuf),
        ] {
            assert_eq!(SourceLanguage::from_name(name).unwrap(), language);
        }
    }
}
