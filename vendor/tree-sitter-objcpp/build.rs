use std::env;
use std::fs::File;
use std::io;
use std::path::PathBuf;

fn main() {
    // Keep the 53 MB generated parser compressed in source control. Compilation
    // uses the exact upstream bytes and requires neither Node nor network access.
    let parser = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("parser.c");
    let mut compressed = flate2::read::GzDecoder::new(File::open("src/parser.c.gz").unwrap());
    io::copy(&mut compressed, &mut File::create(&parser).unwrap())
        .expect("cannot unpack bundled Objective-C++ parser");
    cc::Build::new()
        .include("src")
        .file(parser)
        .file("src/scanner.c")
        .warnings(false)
        .flag_if_supported("/bigobj")
        .compile("tree-sitter-objcpp");
    for path in ["src/parser.c.gz", "src/scanner.c", "src/tree_sitter"] {
        println!("cargo:rerun-if-changed={path}");
    }
}
