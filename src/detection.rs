use std::path::Path;

use crate::detection_rules::{RULES, Rule};
use regex::Regex;
use tree_sitter::Language;

struct Candidate {
    file_types: &'static [&'static str],
    language: Language,
    first_line: Option<Regex>,
    content: Option<Regex>,
}

pub struct LanguageDetector {
    candidates: Vec<Candidate>,
}

impl LanguageDetector {
    pub fn bundled() -> Result<Self, String> {
        Self::from_rules(RULES)
    }

    fn from_rules(rules: &[Rule]) -> Result<Self, String> {
        let candidates = rules
            .iter()
            .map(|rule| {
                let compile_regex = |pattern: Option<&str>| {
                    pattern.map(Regex::new).transpose().map_err(|error| {
                        format!("invalid detection regex for '{}': {error}", rule.name)
                    })
                };
                Ok(Candidate {
                    file_types: rule.file_types,
                    language: rule.language.into(),
                    first_line: compile_regex(rule.first_line)?,
                    content: compile_regex(rule.content)?,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Self { candidates })
    }

    pub fn detect(&self, path: &Path, source: &str) -> Option<Language> {
        // Preserve detection by extension even with a non-UTF-8 filename stem.
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .or_else(|| path.extension().and_then(|extension| extension.to_str()));
        let first_line = source
            .strip_prefix('\u{feff}')
            .unwrap_or(source)
            .lines()
            .next()
            .unwrap_or("");
        // Filename matches outrank first-line matches; content breaks ties.
        self.candidates
            .iter()
            .filter_map(|candidate| {
                let filename_rank = filename.and_then(|name| candidate.filename_rank(name));
                if filename_rank.is_none()
                    && !candidate
                        .first_line
                        .as_ref()
                        .is_some_and(|regex| regex.is_match(first_line))
                {
                    return None;
                }
                let content_rank = candidate.content.as_ref().map_or(0, |regex| {
                    regex.find(source).map_or(-1, |m| m.len() as i128)
                });
                Some((
                    std::cmp::Reverse((filename_rank, content_rank)),
                    &candidate.language,
                ))
            })
            .min_by_key(|(rank, _)| *rank)
            .map(|(_, language)| language.clone())
    }
}

impl Candidate {
    fn filename_rank(&self, filename: &str) -> Option<(usize, bool)> {
        let lowercase = filename.to_ascii_lowercase();
        self.file_types
            .iter()
            .filter_map(|file_type| {
                let matches = |name: &str, suffix: &str| {
                    name == suffix
                        || name
                            .strip_suffix(suffix)
                            .is_some_and(|prefix| prefix.ends_with('.'))
                };
                let exact = matches(filename, file_type);
                (exact || matches(&lowercase, &file_type.to_ascii_lowercase()))
                    .then_some((file_type.len(), exact))
            })
            .max()
    }
}

#[cfg(test)]
mod tests {
    use super::LanguageDetector;
    use crate::detection_rules::{RULES, Rule};
    use crate::language::from_name;
    use std::path::Path;

    fn language(name: &str) -> tree_sitter::Language {
        from_name(name)
    }

    #[test]
    fn every_grammar_has_a_loadable_parser() {
        let mut parser = tree_sitter::Parser::new();
        for rule in RULES {
            parser
                .set_language(&rule.language.into())
                .unwrap_or_else(|error| panic!("{}: {error}", rule.name));
        }
    }

    #[test]
    fn first_line_rules_recognize_scripts_and_data_without_extensions() {
        let detector = LanguageDetector::bundled().unwrap();
        for (source, expected) in [
            ("#!/usr/bin/env python3\nx = 1\n", language("python")),
            ("#!/usr/bin/python3.13\nx = 1\n", language("python")),
            (
                "#!/usr/bin/env -S node --experimental-strip-types\n",
                language("javascript"),
            ),
            ("#!/usr/bin/env dotnet fsi\n", language("fsharp")),
            ("#!/usr/bin/env bb\n", language("clojure_orchard")),
            ("#!/usr/bin/env scala\n", language("scala")),
            ("#!/usr/bin/env kotlin\n", language("kotlin")),
            ("#!/usr/bin/env java --source 21\n", language("java")),
            ("#!/usr/bin/env ocaml\n", language("ocaml")),
            ("#!/usr/bin/env runghc\n", language("haskell")),
            ("#!/usr/bin/env starlark\n", language("starlark")),
            ("#!/usr/bin/env swift\n", language("swift")),
            ("#!/usr/bin/env dart\n", language("dart")),
            ("#!/usr/bin/perl5.40\n", language("perl")),
            ("#!/usr/bin/lua5.4\n", language("lua")),
            ("#!/usr/bin/env luajit\n", language("lua")),
            ("#!/usr/bin/env ruby\n", language("ruby")),
            ("#!/usr/bin/env php\n", language("php")),
            ("<?php\necho 1;\n", language("php")),
            ("#!/bin/bash\n", language("bash")),
            (
                "#!/usr/bin/env -S pwsh -NoProfile\n",
                language("powershell"),
            ),
            ("#!/usr/bin/env Rscript --vanilla\n", language("r")),
            ("#!/usr/bin/env julia\n", language("julia")),
            ("#!/usr/bin/env elixir\n", language("elixir")),
            ("#!/usr/bin/env escript\n", language("erlang")),
            ("#!/usr/bin/env octave-cli\n", language("matlab")),
            ("#!/usr/bin/env nix-shell\n", language("nix")),
            ("\u{feff}<?xml version=\"1.0\"?><root/>", language("xml")),
            ("%YAML 1.2\n---\nvalue: 1\n", language("yaml")),
        ] {
            assert_eq!(
                detector.detect(Path::new("script"), source),
                Some(expected),
                "{source}"
            );
        }
        assert_eq!(detector.detect(Path::new("script"), "fn main() {}"), None);
        assert_eq!(
            detector.detect(Path::new("script"), "\n#!/usr/bin/python3\n"),
            None
        );
    }

    #[test]
    fn filenames_take_priority_over_first_line_rules() {
        let detector = LanguageDetector::bundled().unwrap();
        assert_eq!(
            detector.detect(Path::new("code.rs"), "#!/usr/bin/python3\n"),
            Some(language("rust"))
        );
    }

    #[test]
    fn content_disambiguates_headers_and_preserves_case_conventions() {
        let detector = LanguageDetector::bundled().unwrap();
        for (filename, source, expected) in [
            ("code.h", "int value;", language("c")),
            ("code.h", "class Value {};", language("cpp")),
            ("code.h", "namespace sample {}", language("cpp")),
            ("code.h", "std::string value;", language("cpp")),
            ("code.h", "@interface Sample\n@end", language("objc")),
            (
                "code.h",
                "/* Documentation */\n@interface Sample\n@end",
                language("objc"),
            ),
            (
                "code.h",
                "#import <Foundation/Foundation.h>\n@class Sample;",
                language("objc"),
            ),
            ("code.H", "int value;", language("cpp")),
            ("code.C", "int value;", language("cpp")),
            ("code.c", "int value;", language("c")),
            ("CODE.RS", "", language("rust")),
        ] {
            assert_eq!(
                detector.detect(Path::new(filename), source),
                Some(expected),
                "{filename}: {source}"
            );
        }
    }

    #[test]
    fn distinguishes_objective_c_from_matlab_without_changing_other_extensions() {
        let detector = LanguageDetector::bundled().unwrap();
        for (filename, source, expected) in [
            (
                "sample.m",
                "@implementation Sample\n@end\n",
                language("objc"),
            ),
            (
                "sample.m",
                "#import <Foundation/Foundation.h>\n",
                language("objc"),
            ),
            (
                "sample.m",
                "/* Documentation */\n@implementation Sample\n- (void)update {\n  x = 1;\n}\n@end\n",
                language("objc"),
            ),
            (
                "sample.m",
                "function y = twice(x)\ny = x * 2;\nend\n",
                language("matlab"),
            ),
            ("sample.m", "x = 1;\n", language("matlab")),
            ("sample.m", "% Documentation\n", language("matlab")),
            ("sample.m", "int main(void) { return 0; }", language("objc")),
            ("sample.m", "", language("objc")),
            (
                "sample.c",
                "#import <Foundation/Foundation.h>\n",
                language("c"),
            ),
            ("sample.ml", "let x = 1", language("ocaml")),
            ("Makefile.am", "bin_PROGRAMS = sample\n", language("make")),
            ("CMakeLists.txt", "project(Sample)\n", language("cmake")),
        ] {
            assert_eq!(
                detector.detect(Path::new(filename), source),
                Some(expected),
                "{filename}"
            );
        }
        assert_eq!(
            detector.detect(Path::new("readme.txt"), "project(Sample)\n"),
            None
        );
    }

    #[test]
    fn catalog_includes_upstream_extensions() {
        let detector = LanguageDetector::bundled().unwrap();
        assert_eq!(
            detector.detect(Path::new("schema.rng"), ""),
            Some(language("xml"))
        );
        assert_eq!(
            detector.detect(Path::new("module.hs-boot"), ""),
            Some(language("haskell"))
        );
        assert_eq!(
            detector.detect(Path::new("schema.dtd"), ""),
            Some(language("dtd"))
        );
    }

    #[test]
    fn longer_filename_suffixes_take_priority() {
        let detector = LanguageDetector::from_rules(&[
            Rule {
                name: "python",
                language: tree_sitter_python::LANGUAGE,
                file_types: &["py"],
                first_line: None,
                content: None,
            },
            Rule {
                name: "javascript",
                language: tree_sitter_javascript::LANGUAGE,
                file_types: &["special.py"],
                first_line: None,
                content: None,
            },
        ])
        .unwrap();
        assert_eq!(
            detector.detect(Path::new("special.py"), ""),
            Some(language("javascript"))
        );
        assert_eq!(
            detector.detect(Path::new("other.py"), ""),
            Some(language("python"))
        );
        assert_eq!(
            detector.detect(Path::new("notspecial.py"), ""),
            Some(language("python"))
        );
    }

    #[test]
    fn content_match_length_and_catalog_order_break_ties() {
        let detector = LanguageDetector::from_rules(&[
            Rule {
                name: "python",
                language: tree_sitter_python::LANGUAGE,
                file_types: &["src"],
                first_line: None,
                content: Some("hello"),
            },
            Rule {
                name: "javascript",
                language: tree_sitter_javascript::LANGUAGE,
                file_types: &["src"],
                first_line: None,
                content: Some("hello world"),
            },
        ])
        .unwrap();
        assert_eq!(
            detector.detect(Path::new("code.src"), "hello world"),
            Some(language("javascript"))
        );
        assert_eq!(
            detector.detect(Path::new("code.src"), "hello"),
            Some(language("python"))
        );
        assert_eq!(
            detector.detect(Path::new("code.src"), "neither"),
            Some(language("python"))
        );
    }

    #[test]
    fn rejects_invalid_regexes() {
        assert!(
            LanguageDetector::from_rules(&[Rule {
                name: "python",
                language: tree_sitter_python::LANGUAGE,
                file_types: &[],
                first_line: Some("["),
                content: None,
            }])
            .err()
            .unwrap()
            .contains("invalid detection regex")
        );
    }
}
