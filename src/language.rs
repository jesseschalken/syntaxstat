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
            _ => Err(format!(
                "unsupported language '{name}'; see --help for supported languages"
            )),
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
        ] {
            assert_eq!(SourceLanguage::from_name(name).unwrap(), language);
        }
    }
}
