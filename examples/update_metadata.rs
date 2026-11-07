//! Refresh vendored metadata from the direct grammar dependencies in Cargo.lock.
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use serde_json::{Value, json};
#[path = "../src/metadata.rs"]
mod metadata;
use metadata::LanguageMetadata;

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let check = match args.as_slice() {
        [] => false,
        [arg] if arg == "--check" => true,
        _ => return Err("usage: cargo run --example update_metadata --locked -- [--check]".into()),
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).canonicalize()?;
    let output = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(&root)
        .args(["metadata", "--locked", "--offline", "--format-version", "1"])
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let metadata: Value = serde_json::from_slice(&output.stdout)?;
    let packages = metadata["packages"]
        .as_array()
        .ok_or("missing Cargo packages")?;
    let root_id = metadata["resolve"]["root"]
        .as_str()
        .ok_or("missing root package")?;
    let root_node = metadata["resolve"]["nodes"]
        .as_array()
        .ok_or("missing Cargo nodes")?
        .iter()
        .find(|node| node["id"].as_str() == Some(root_id))
        .ok_or("missing root node")?;
    let dependencies = root_node["deps"]
        .as_array()
        .ok_or("missing root dependencies")?;

    let mut files = BTreeMap::new();
    let mut sources = BTreeMap::new();
    for dependency in dependencies {
        let package = packages
            .iter()
            .find(|package| package["id"] == dependency["pkg"])
            .ok_or("dependency package not found")?;
        let name = package["name"].as_str().ok_or("missing package name")?;
        let is_grammar = dependency["name"]
            .as_str()
            .is_some_and(|alias| alias.starts_with("tree_sitter_"));
        if !is_grammar
            || matches!(
                name,
                "tree-sitter-loader" | "tree-sitter-tags" | "tree-sitter-language"
            )
        {
            continue;
        }
        let manifest = PathBuf::from(
            package["manifest_path"]
                .as_str()
                .ok_or("missing manifest path")?,
        );
        let source = manifest
            .parent()
            .ok_or("missing package directory")?
            .join("tree-sitter.json");
        let vendored = if source.is_file() {
            let bytes = fs::read(&source)?;
            let metadata: LanguageMetadata = serde_json::from_slice(&bytes)?;
            let bytes = format!("{}\n", serde_json::to_string_pretty(&metadata)?).into_bytes();
            let filename = format!("{name}.json");
            files.insert(filename.clone(), bytes);
            Some(format!("upstream/{filename}"))
        } else {
            None
        };
        sources.insert(
            name.to_owned(),
            json!({
                "version": package["version"],
                "repository": package["repository"],
                "metadata": vendored,
                "original": vendored.as_ref().map(|_| "tree-sitter.json"),
            }),
        );
    }
    if files.is_empty() {
        return Err("no upstream grammar metadata found".into());
    }
    let metadata_dir = root.join("metadata");
    let upstream_dir = metadata_dir.join("upstream");
    if !check {
        fs::create_dir_all(&upstream_dir)?;
    }
    if !metadata_dir.canonicalize()?.starts_with(&root)
        || !upstream_dir.canonicalize()?.starts_with(&root)
    {
        return Err("metadata output directories must remain inside this project".into());
    }
    let sources = format!("{}\n", serde_json::to_string_pretty(&sources)?).into_bytes();
    let mut expected: Vec<_> = files
        .iter()
        .map(|(name, bytes)| (upstream_dir.join(name), bytes.as_slice()))
        .collect();
    expected.push((metadata_dir.join("sources.json"), &sources));
    for (path, bytes) in expected {
        if check {
            if fs::read(&path).ok().as_deref() != Some(bytes) {
                return Err(format!(
                    "{} is stale; run cargo run --example update_metadata --locked",
                    path.display()
                )
                .into());
            }
        } else {
            fs::write(path, bytes)?;
        }
    }
    // Remove only obsolete generated JSON files in our verified output directory.
    for entry in fs::read_dir(&upstream_dir)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| !files.contains_key(name))
        {
            if check {
                return Err(format!("obsolete upstream metadata: {}", path.display()).into());
            }
            fs::remove_file(path)?;
        }
    }
    println!(
        "{} {} upstream metadata files",
        if check { "Verified" } else { "Updated" },
        files.len()
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("update_metadata: {error}");
            ExitCode::FAILURE
        }
    }
}
