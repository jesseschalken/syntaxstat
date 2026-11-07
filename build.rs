use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let upstream = root.join("metadata/upstream");
    println!("cargo:rerun-if-changed=metadata/upstream");
    let mut files: Vec<_> = fs::read_dir(&upstream)
        .expect("cannot read vendored grammar metadata")
        .map(|entry| entry.expect("cannot read metadata entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    files.sort();
    let mut generated = String::from("const UPSTREAM_METADATA: &[(&str, &str)] = &[\n");
    for path in files {
        println!("cargo:rerun-if-changed={}", path.display());
        let filename = path.file_name().unwrap().to_str().unwrap();
        generated.push_str(&format!(
            "    ({filename:?}, include_str!({:?})),\n",
            path.to_str().unwrap()
        ));
    }
    generated.push_str("];\n");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("upstream_metadata.rs");
    fs::write(output, generated).expect("cannot write embedded metadata index");
}
