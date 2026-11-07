use std::collections::BTreeMap;
use std::path::Path;

use regex::Regex;
use tree_sitter_loader::LanguageConfigurationJSON;

use crate::language::SourceLanguage;
use crate::metadata::{Grammar, LanguageMetadata};

include!(concat!(env!("OUT_DIR"), "/upstream_metadata.rs"));

fn parse_metadata(json: &str) -> Result<LanguageMetadata, String> {
    serde_json::from_str(json)
        .map_err(|error| format!("invalid bundled language metadata: {error}"))
}

fn merge_metadata(
    upstream: &[(&str, &str)],
    fallbacks: &str,
    overrides: &str,
) -> Result<Vec<Grammar>, String> {
    let mut grammars: Vec<Grammar> = Vec::new();
    for (filename, json) in upstream {
        for grammar in parse_metadata(json)
            .map_err(|error| format!("{filename}: {error}"))?
            .grammars
        {
            // A package may also describe parsers we do not bundle (DTD, OCaml types).
            let Ok(language) = SourceLanguage::from_name(&grammar.name) else {
                continue;
            };
            if grammars
                .iter()
                .any(|existing| SourceLanguage::from_name(&existing.name) == Ok(language))
            {
                return Err(format!(
                    "duplicate upstream metadata for '{}'",
                    grammar.name
                ));
            }
            grammars.push(grammar);
        }
    }
    for grammar in parse_metadata(fallbacks)?.grammars {
        let language = SourceLanguage::from_name(&grammar.name)?;
        if !grammars
            .iter()
            .any(|existing| SourceLanguage::from_name(&existing.name) == Ok(language))
        {
            grammars.push(grammar);
        }
    }
    let overrides: BTreeMap<String, LanguageConfigurationJSON> = serde_json::from_str(overrides)
        .map_err(|error| format!("invalid metadata overrides: {error}"))?;
    for (name, config) in overrides {
        let grammar = grammars
            .iter_mut()
            .find(|grammar| grammar.name == name)
            .ok_or_else(|| format!("metadata override has no bundled grammar: '{name}'"))?;
        if let Some(extra_types) = config.file_types {
            let types = grammar.file_types.get_or_insert_default();
            for file_type in extra_types {
                if !types.contains(&file_type) {
                    types.push(file_type);
                }
            }
        }
        if config.first_line_regex.is_some() {
            grammar.first_line_regex = config.first_line_regex;
        }
        if config.content_regex.is_some() {
            grammar.content_regex = config.content_regex;
        }
    }
    Ok(grammars)
}

struct Candidate {
    grammar: Grammar,
    language: SourceLanguage,
    first_line: Option<Regex>,
    content: Option<Regex>,
}

pub struct LanguageDetector {
    candidates: Vec<Candidate>,
}

impl LanguageDetector {
    pub fn bundled() -> Result<Self, String> {
        Self::from_grammars(merge_metadata(
            UPSTREAM_METADATA,
            include_str!("../metadata/fallbacks.json"),
            include_str!("../metadata/overrides.json"),
        )?)
    }

    #[cfg(test)]
    fn from_json(json: &str) -> Result<Self, String> {
        Self::from_grammars(parse_metadata(json)?.grammars)
    }

    fn from_grammars(grammars: Vec<Grammar>) -> Result<Self, String> {
        let candidates = grammars
            .into_iter()
            .map(|grammar| {
                let language = SourceLanguage::from_name(&grammar.name)?;
                let compile_regex = |pattern: &Option<String>| {
                    pattern
                        .as_deref()
                        .map(Regex::new)
                        .transpose()
                        .map_err(|error| {
                            format!("invalid detection regex for '{}': {error}", grammar.name)
                        })
                };
                let first_line = compile_regex(&grammar.first_line_regex)?;
                let content = compile_regex(&grammar.content_regex)?;
                Ok(Candidate {
                    grammar,
                    language,
                    first_line,
                    content,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Self { candidates })
    }

    pub fn detect(&self, path: &Path, source: &str) -> Option<SourceLanguage> {
        // Preserve detection by extension even with a non-UTF-8 filename stem.
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .or_else(|| path.extension().and_then(|extension| extension.to_str()));
        if let Some(filename) = filename {
            let rank = self
                .candidates
                .iter()
                .filter_map(|candidate| candidate.filename_rank(filename))
                .max();
            if let Some(rank) = rank {
                return select_by_content(
                    self.candidates
                        .iter()
                        .filter(|candidate| candidate.filename_rank(filename) == Some(rank)),
                    source,
                );
            }
        }
        // Content is read from the supplied file, not the logical Git path.
        let first_line = source
            .strip_prefix('\u{feff}')
            .unwrap_or(source)
            .lines()
            .next()
            .unwrap_or("");
        select_by_content(
            self.candidates.iter().filter(|candidate| {
                candidate
                    .first_line
                    .as_ref()
                    .is_some_and(|regex| regex.is_match(first_line))
            }),
            source,
        )
    }
}

impl Candidate {
    fn filename_rank(&self, filename: &str) -> Option<(usize, bool)> {
        let lowercase = filename.to_ascii_lowercase();
        self.grammar
            .file_types
            .as_ref()?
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

fn select_by_content<'a>(
    candidates: impl Iterator<Item = &'a Candidate>,
    source: &str,
) -> Option<SourceLanguage> {
    // Like the loader, prefer longer regex matches, then no regex, then a
    // nonmatching regex. Metadata order provides a deterministic final tie.
    let mut best = None;
    for candidate in candidates {
        let score = match &candidate.content {
            Some(regex) => regex
                .find(source)
                .map_or(-1, |matched| matched.len() as i128),
            None => 0,
        };
        if best.is_none_or(|(_, best_score)| score > best_score) {
            best = Some((candidate.language, score));
        }
    }
    best.map(|(language, _)| language)
}

#[cfg(test)]
mod tests {
    use super::{LanguageDetector, merge_metadata};
    use crate::language::SourceLanguage;
    use std::path::Path;

    #[test]
    fn first_line_rules_recognize_scripts_and_data_without_extensions() {
        let detector = LanguageDetector::bundled().unwrap();
        for (source, expected) in [
            ("#!/usr/bin/env python3\nx = 1\n", SourceLanguage::Python),
            ("#!/usr/bin/python3.13\nx = 1\n", SourceLanguage::Python),
            (
                "#!/usr/bin/env -S node --experimental-strip-types\n",
                SourceLanguage::JavaScript,
            ),
            ("#!/usr/bin/env dotnet fsi\n", SourceLanguage::FSharp),
            ("#!/usr/bin/env bb\n", SourceLanguage::Clojure),
            ("#!/usr/bin/env scala\n", SourceLanguage::Scala),
            ("#!/usr/bin/env kotlin\n", SourceLanguage::Kotlin),
            ("#!/usr/bin/env java --source 21\n", SourceLanguage::Java),
            ("#!/usr/bin/env ocaml\n", SourceLanguage::Ocaml),
            ("#!/usr/bin/env runghc\n", SourceLanguage::Haskell),
            ("#!/usr/bin/env starlark\n", SourceLanguage::Starlark),
            ("#!/usr/bin/env swift\n", SourceLanguage::Swift),
            ("#!/usr/bin/env dart\n", SourceLanguage::Dart),
            ("#!/usr/bin/perl5.40\n", SourceLanguage::Perl),
            ("#!/usr/bin/lua5.4\n", SourceLanguage::Lua),
            ("#!/usr/bin/env luajit\n", SourceLanguage::Lua),
            ("#!/usr/bin/env ruby\n", SourceLanguage::Ruby),
            ("#!/usr/bin/env php\n", SourceLanguage::Php),
            ("<?php\necho 1;\n", SourceLanguage::Php),
            ("#!/bin/bash\n", SourceLanguage::Bash),
            (
                "#!/usr/bin/env -S pwsh -NoProfile\n",
                SourceLanguage::PowerShell,
            ),
            ("#!/usr/bin/env Rscript --vanilla\n", SourceLanguage::R),
            ("#!/usr/bin/env julia\n", SourceLanguage::Julia),
            ("#!/usr/bin/env elixir\n", SourceLanguage::Elixir),
            ("#!/usr/bin/env escript\n", SourceLanguage::Erlang),
            ("#!/usr/bin/env octave-cli\n", SourceLanguage::Matlab),
            ("#!/usr/bin/env nix-shell\n", SourceLanguage::Nix),
            (
                "\u{feff}<?xml version=\"1.0\"?><root/>",
                SourceLanguage::Xml,
            ),
            ("%YAML 1.2\n---\nvalue: 1\n", SourceLanguage::Yaml),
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
            Some(SourceLanguage::Rust)
        );
    }

    #[test]
    fn content_disambiguates_headers_and_preserves_case_conventions() {
        let detector = LanguageDetector::bundled().unwrap();
        for (filename, source, expected) in [
            ("code.h", "int value;", SourceLanguage::C),
            ("code.h", "class Value {};", SourceLanguage::Cpp),
            ("code.h", "namespace sample {}", SourceLanguage::Cpp),
            ("code.h", "std::string value;", SourceLanguage::Cpp),
            (
                "code.h",
                "@interface Sample\n@end",
                SourceLanguage::ObjectiveC,
            ),
            (
                "code.h",
                "/* Documentation */\n@interface Sample\n@end",
                SourceLanguage::ObjectiveC,
            ),
            (
                "code.h",
                "#import <Foundation/Foundation.h>\n@class Sample;",
                SourceLanguage::ObjectiveC,
            ),
            (
                "code.h",
                "@interface Sample\n@end\nnamespace detail {}",
                SourceLanguage::ObjectiveCpp,
            ),
            (
                "code.h",
                "template<class T> class Box {};\n@interface Sample\n@end",
                SourceLanguage::ObjectiveCpp,
            ),
            (
                "code.h",
                "class Box {};\n@interface Sample\n@end",
                SourceLanguage::ObjectiveCpp,
            ),
            ("code.H", "int value;", SourceLanguage::Cpp),
            ("code.C", "int value;", SourceLanguage::Cpp),
            ("code.c", "int value;", SourceLanguage::C),
            ("CODE.RS", "", SourceLanguage::Rust),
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
                SourceLanguage::ObjectiveC,
            ),
            (
                "sample.m",
                "#import <Foundation/Foundation.h>\n",
                SourceLanguage::ObjectiveC,
            ),
            (
                "sample.m",
                "/* Documentation */\n@implementation Sample\n- (void)update {\n  x = 1;\n}\n@end\n",
                SourceLanguage::ObjectiveC,
            ),
            (
                "sample.m",
                "function y = twice(x)\ny = x * 2;\nend\n",
                SourceLanguage::Matlab,
            ),
            ("sample.m", "x = 1;\n", SourceLanguage::Matlab),
            ("sample.m", "% Documentation\n", SourceLanguage::Matlab),
            (
                "sample.m",
                "int main(void) { return 0; }",
                SourceLanguage::ObjectiveC,
            ),
            ("sample.m", "", SourceLanguage::ObjectiveC),
            ("sample.mm", "int x = 1;", SourceLanguage::ObjectiveCpp),
            (
                "sample.c",
                "#import <Foundation/Foundation.h>\n",
                SourceLanguage::C,
            ),
            ("sample.ml", "let x = 1", SourceLanguage::Ocaml),
            (
                "Makefile.am",
                "bin_PROGRAMS = sample\n",
                SourceLanguage::Make,
            ),
            ("CMakeLists.txt", "project(Sample)\n", SourceLanguage::CMake),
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

    fn metadata(grammars: serde_json::Value) -> String {
        serde_json::json!({ "grammars": grammars, "metadata": { "version": "0.1.0" } }).to_string()
    }

    #[test]
    fn upstream_rules_are_reused_and_overrides_add_only_extra_extensions() {
        let upstream = metadata(serde_json::json!([
            { "name": "python", "scope": "source.python", "file-types": ["upstream"], "first-line-regex": "^upstream-python" }
        ]));
        let fallbacks = metadata(serde_json::json!([]));
        let overrides = r#"{"python": {"file-types": ["extra", "upstream"]}}"#;
        let grammars =
            merge_metadata(&[("python.json", &upstream)], &fallbacks, overrides).unwrap();
        assert_eq!(
            grammars[0].file_types.as_deref().unwrap(),
            ["upstream", "extra"]
        );
        let detector = LanguageDetector::from_grammars(grammars).unwrap();
        for (filename, source) in [
            ("script.upstream", ""),
            ("script.extra", ""),
            ("script", "upstream-python"),
        ] {
            assert_eq!(
                detector.detect(Path::new(filename), source),
                Some(SourceLanguage::Python)
            );
        }
    }

    #[test]
    fn fallbacks_apply_only_when_the_upstream_grammar_is_absent() {
        let upstream = metadata(serde_json::json!([
            { "name": "python", "scope": "source.python", "file-types": ["new"] },
            { "name": "unbundled", "scope": "source.unbundled", "file-types": ["unbundled"] }
        ]));
        let fallbacks = metadata(serde_json::json!([
            { "name": "python", "scope": "source.python", "file-types": ["old"] },
            { "name": "typescript", "scope": "source.ts", "file-types": ["ts"] }
        ]));
        let detector = LanguageDetector::from_grammars(
            merge_metadata(&[("upstream.json", &upstream)], &fallbacks, "{}").unwrap(),
        )
        .unwrap();
        assert_eq!(
            detector.detect(Path::new("script.new"), ""),
            Some(SourceLanguage::Python)
        );
        assert_eq!(
            detector.detect(Path::new("script.ts"), ""),
            Some(SourceLanguage::TypeScript)
        );
        assert_eq!(detector.detect(Path::new("script.old"), ""), None);
        assert_eq!(detector.detect(Path::new("script.unbundled"), ""), None);
    }

    #[test]
    fn bundled_upstream_metadata_contributes_extensions_missing_from_old_catalog() {
        let detector = LanguageDetector::bundled().unwrap();
        assert_eq!(
            detector.detect(Path::new("schema.rng"), ""),
            Some(SourceLanguage::Xml)
        );
        assert_eq!(
            detector.detect(Path::new("module.hs-boot"), ""),
            Some(SourceLanguage::Haskell)
        );
        // The upstream XML package also describes DTD, which we do not bundle.
        assert_eq!(detector.detect(Path::new("schema.dtd"), ""), None);
    }

    #[test]
    fn overrides_cannot_silently_introduce_an_unbundled_parser() {
        let empty = metadata(serde_json::json!([]));
        assert!(
            merge_metadata(&[], &empty, r#"{"unbundled": {"file-types": ["unknown"]}}"#)
                .err()
                .unwrap()
                .contains("no bundled grammar")
        );
    }

    #[test]
    fn longer_filename_suffixes_take_priority() {
        let json = metadata(serde_json::json!([
            { "name": "python", "scope": "source.python", "file-types": ["py"] },
            { "name": "javascript", "scope": "source.js", "file-types": ["special.py"] }
        ]));
        let detector = LanguageDetector::from_json(&json).unwrap();
        assert_eq!(
            detector.detect(Path::new("special.py"), ""),
            Some(SourceLanguage::JavaScript)
        );
        assert_eq!(
            detector.detect(Path::new("other.py"), ""),
            Some(SourceLanguage::Python)
        );
        assert_eq!(
            detector.detect(Path::new("notspecial.py"), ""),
            Some(SourceLanguage::Python)
        );
    }

    #[test]
    fn content_match_length_and_catalog_order_break_ties() {
        let json = metadata(serde_json::json!([
            { "name": "python", "scope": "source.python", "file-types": ["src"], "content-regex": "hello" },
            { "name": "javascript", "scope": "source.js", "file-types": ["src"], "content-regex": "hello world" }
        ]));
        let detector = LanguageDetector::from_json(&json).unwrap();
        assert_eq!(
            detector.detect(Path::new("code.src"), "hello world"),
            Some(SourceLanguage::JavaScript)
        );
        assert_eq!(
            detector.detect(Path::new("code.src"), "hello"),
            Some(SourceLanguage::Python)
        );
        assert_eq!(
            detector.detect(Path::new("code.src"), "neither"),
            Some(SourceLanguage::Python)
        );
    }

    #[test]
    fn rejects_invalid_regexes_and_unbundled_grammar_names() {
        let json = metadata(serde_json::json!([
            { "name": "python", "scope": "source.python", "first-line-regex": "[" }
        ]));
        assert!(
            LanguageDetector::from_json(&json)
                .err()
                .unwrap()
                .contains("invalid detection regex")
        );
        let json = metadata(serde_json::json!([
            { "name": "unbundled", "scope": "source.unbundled" }
        ]));
        assert!(
            LanguageDetector::from_json(&json)
                .err()
                .unwrap()
                .contains("unsupported language")
        );
    }
}
