use std::path::Path;

use crate::detection_rules::RULES;
use tree_sitter::Language;

pub fn detect(path: &Path, source: &str) -> Option<&'static Language> {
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
    RULES
        .iter()
        .filter_map(|candidate| {
            // A file type matches the whole name or a suffix after a dot.
            let filename_rank = filename.and_then(|filename| {
                candidate
                    .file_types
                    .iter()
                    .filter_map(|file_type| {
                        let start = filename.len().checked_sub(file_type.len())?;
                        let suffix = filename.get(start..)?;
                        (suffix.eq_ignore_ascii_case(file_type)
                            && (start == 0 || filename.as_bytes()[start - 1] == b'.'))
                            .then_some((file_type.len(), suffix == *file_type))
                    })
                    .max()
            });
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
