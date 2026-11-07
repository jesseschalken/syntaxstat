use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
#[path = "src/metadata.rs"]
mod metadata;
use metadata::LanguageMetadata;

fn generate() -> Result<(), Box<dyn Error>> {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let manifest = root.join("Cargo.toml");
    let output = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(&root)
        .args([
            "metadata",
            "--locked",
            "--offline",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(&manifest)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let catalog: Value = serde_json::from_slice(&output.stdout)?;
    let packages = catalog["packages"]
        .as_array()
        .ok_or("missing Cargo packages")?;
    let package = packages
        .iter()
        .find(|package| {
            package["manifest_path"]
                .as_str()
                .is_some_and(|path| Path::new(path) == manifest)
        })
        .ok_or("missing project package")?;
    let node = catalog["resolve"]["nodes"]
        .as_array()
        .ok_or("missing Cargo nodes")?
        .iter()
        .find(|node| node["id"] == package["id"])
        .ok_or("missing project dependencies")?;
    let dependencies = node["deps"]
        .as_array()
        .ok_or("missing Cargo dependencies")?;
    println!("cargo:rerun-if-changed={}", manifest.display());
    let workspace = catalog["workspace_root"]
        .as_str()
        .ok_or("missing Cargo workspace")?;
    println!(
        "cargo:rerun-if-changed={}",
        Path::new(workspace).join("Cargo.lock").display()
    );
    println!("cargo:rerun-if-changed=src/metadata.rs");
    let mut files = BTreeMap::new();
    for dependency in dependencies {
        if !dependency["name"]
            .as_str()
            .is_some_and(|alias| alias.starts_with("tree_sitter_"))
        {
            continue;
        }
        let package = packages
            .iter()
            .find(|package| package["id"] == dependency["pkg"])
            .ok_or("dependency package not found")?;
        let name = package["name"].as_str().ok_or("missing package name")?;
        if matches!(
            name,
            "tree-sitter-loader" | "tree-sitter-tags" | "tree-sitter-language"
        ) {
            continue;
        }
        let manifest = Path::new(
            package["manifest_path"]
                .as_str()
                .ok_or("missing manifest path")?,
        );
        let directory = manifest.parent().ok_or("missing package directory")?;
        let source = directory.join("tree-sitter.json");
        // Watch missing files' directories so adding local metadata replaces
        // the fallback on the next build.
        let watched = if source.is_file() {
            source.as_path()
        } else {
            directory
        };
        println!("cargo:rerun-if-changed={}", watched.display());
        if source.is_file() {
            let metadata: LanguageMetadata = serde_json::from_slice(&fs::read(&source)?)
                .map_err(|error| format!("{}: {error}", source.display()))?;
            files.insert(format!("{name}.json"), serde_json::to_string(&metadata)?);
        }
    }
    if files.is_empty() {
        return Err("no grammar metadata found in the locked dependencies".into());
    }
    // Embed reduced JSON directly, without absolute dependency paths.
    let mut generated = String::from("const UPSTREAM_METADATA: &[(&str, &str)] = &[\n");
    for (name, json) in files {
        generated.push_str(&format!("    ({name:?}, {json:?}),\n"));
    }
    generated.push_str("];\n");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("upstream_metadata.rs");
    fs::write(output, generated)?;
    Ok(())
}

fn main() {
    generate().expect("cannot extract grammar detection metadata");
}
