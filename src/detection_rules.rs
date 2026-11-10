use std::path::Path;
use tree_sitter::Language;

pub(crate) fn detect(path: &Path, source: &str) -> linguist::Result<Option<Language>> {
    let candidates = linguist::detect_language(path, Some(source))?;
    let Some(candidate) = candidates.first() else {
        return Ok(None);
    };
    let language = match candidate.name {
        "Shell" => tree_sitter_bash::LANGUAGE,
        "C" => tree_sitter_c::LANGUAGE,
        "C#" => tree_sitter_c_sharp::LANGUAGE,
        "C++" => tree_sitter_cpp::LANGUAGE,
        "Clojure" => tree_sitter_clojure_orchard::LANGUAGE,
        "CMake" => tree_sitter_cmake::LANGUAGE,
        "CSS" => tree_sitter_css::LANGUAGE,
        "Dart" => tree_sitter_dart::LANGUAGE,
        "Dockerfile" => tree_sitter_dockerfile_orchard::LANGUAGE,
        "Go" => tree_sitter_go::LANGUAGE,
        "Haskell" => tree_sitter_haskell::LANGUAGE,
        "HCL" => tree_sitter_hcl::LANGUAGE,
        "HTML" => tree_sitter_html::LANGUAGE,
        "Java" => tree_sitter_java::LANGUAGE,
        "JavaScript" => tree_sitter_javascript::LANGUAGE,
        "JSON" => tree_sitter_json::LANGUAGE,
        "Julia" => tree_sitter_julia::LANGUAGE,
        "Kotlin" => tree_sitter_kotlin_ng::LANGUAGE,
        "Lua" => tree_sitter_lua::LANGUAGE,
        "Makefile" => tree_sitter_make::LANGUAGE,
        "Markdown" => tree_sitter_md::LANGUAGE,
        "MATLAB" => tree_sitter_matlab::LANGUAGE,
        "OCaml" if path.extension().is_some_and(|ext| ext == "mli") => {
            tree_sitter_ocaml::LANGUAGE_OCAML_INTERFACE
        }
        "OCaml" => tree_sitter_ocaml::LANGUAGE_OCAML,
        "PHP" => tree_sitter_php::LANGUAGE_PHP,
        "PowerShell" => tree_sitter_powershell::LANGUAGE,
        "Python" => tree_sitter_python::LANGUAGE,
        "R" => tree_sitter_r::LANGUAGE,
        "Ruby" => tree_sitter_ruby::LANGUAGE,
        "Rust" => tree_sitter_rust::LANGUAGE,
        "Scala" => tree_sitter_scala::LANGUAGE,
        "Solidity" => tree_sitter_solidity::LANGUAGE,
        "TOML" => tree_sitter_toml_ng::LANGUAGE,
        "TOON" => tree_sitter_toon::LANGUAGE,
        "XML" => tree_sitter_xml::LANGUAGE_XML,
        "DTD" => tree_sitter_xml::LANGUAGE_DTD,
        "YAML" => tree_sitter_yaml::LANGUAGE,
        "Zig" => tree_sitter_zig::LANGUAGE,
        "F#" if path.extension().is_some_and(|ext| ext == "fsi") => {
            tree_sitter_fsharp::LANGUAGE_SIGNATURE
        }
        "F#" => tree_sitter_fsharp::LANGUAGE_FSHARP,
        "Starlark" => tree_sitter_starlark::LANGUAGE,
        "TypeScript" if path.extension().is_some_and(|ext| ext == "tsx") => {
            tree_sitter_typescript::LANGUAGE_TSX
        }
        "TypeScript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        "TSX" => tree_sitter_typescript::LANGUAGE_TSX,
        "Swift" => tree_sitter_swift::LANGUAGE,
        "Perl" => tree_sitter_perl::LANGUAGE,
        "Objective-C" => tree_sitter_objc::LANGUAGE,
        "SQL" => tree_sitter_sequel::LANGUAGE,
        "Elixir" => tree_sitter_elixir::LANGUAGE,
        "Erlang" => tree_sitter_erlang::LANGUAGE,
        "Fortran" | "Fortran Free Form" => tree_sitter_fortran::LANGUAGE,
        "Nix" => tree_sitter_nix::LANGUAGE,
        "Protocol Buffer" => tree_sitter_proto::LANGUAGE,
        _ => return Ok(None),
    };
    Ok(Some(language.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_languages_and_disambiguates_headers() {
        assert_eq!(
            detect(Path::new("main.rs"), "fn main() {} ").unwrap(),
            Some(tree_sitter_rust::LANGUAGE.into())
        );
        assert_eq!(
            detect(
                Path::new("widget.h"),
                "#include <iostream>\nclass Widget {};\n"
            )
            .unwrap(),
            Some(tree_sitter_cpp::LANGUAGE.into())
        );
        assert!(
            detect(Path::new("unknown.zzzz"), "hello")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn selects_interface_grammar() {
        assert_eq!(
            detect(Path::new("module.mli"), "val x : int").unwrap(),
            Some(tree_sitter_ocaml::LANGUAGE_OCAML_INTERFACE.into())
        );
    }
}
