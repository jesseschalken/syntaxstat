use serde::{Deserialize, Serialize};

/// The subset of tree-sitter.json used for language detection.
#[derive(Deserialize, Serialize)]
pub struct LanguageMetadata {
    pub grammars: Vec<Grammar>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Grammar {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_types: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_line_regex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_regex: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::LanguageMetadata;
    use serde_json::json;

    #[test]
    fn retains_detection_rules_and_discards_unused_upstream_fields() {
        let upstream = json!({
            "$schema": "https://example.invalid/schema.json",
            "metadata": {"version": "1.0.0", "license": "MIT"},
            "bindings": {"rust": true},
            "grammars": [
                {
                    "name": "python", "scope": "source.python", "path": ".",
                    "file-types": ["py", "pyi"],
                    "first-line-regex": "^#!.*python",
                    "content-regex": "import",
                    "highlights": "queries/highlights.scm",
                    "injection-regex": "python"
                },
                {"name": "tsx", "scope": "source.tsx"}
            ]
        });
        let metadata: LanguageMetadata = serde_json::from_value(upstream).unwrap();
        let reduced = serde_json::to_value(metadata).unwrap();
        assert_eq!(
            reduced,
            json!({"grammars": [
                {
                    "name": "python", "file-types": ["py", "pyi"],
                    "first-line-regex": "^#!.*python", "content-regex": "import"
                },
                {"name": "tsx"}
            ]})
        );
        let reparsed: LanguageMetadata = serde_json::from_value(reduced.clone()).unwrap();
        assert_eq!(serde_json::to_value(reparsed).unwrap(), reduced);
    }
}
