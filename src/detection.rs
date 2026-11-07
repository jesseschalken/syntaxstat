use std::path::Path;

use crate::detection_rules::RULES;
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
        let candidates = RULES
            .iter()
            .map(|(language, file_types, first_line, content)| {
                let compile_regex = |pattern: Option<&str>| {
                    pattern
                        .map(Regex::new)
                        .transpose()
                        .map_err(|error| format!("invalid detection regex: {error}"))
                };
                Ok(Candidate {
                    file_types,
                    language: (*language).into(),
                    first_line: compile_regex(*first_line)?,
                    content: compile_regex(*content)?,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Self { candidates })
    }

    pub fn detect(&self, path: &Path, source: &str) -> Option<&Language> {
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
            .map(|(_, language)| language)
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
