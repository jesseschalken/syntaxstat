# Bundled Objective-C++ grammar

Upstream: https://github.com/VladimirMakaev/tree-sitter-objcpp

Pinned revision: `eeef22e310ea16e2156a398190e7a326341950f8` (MIT).

`grammar.js`, `LICENSE`, `src/scanner.c`, and
`src/tree_sitter/*.h` are copied unchanged from that revision.
`tree-sitter.json` retains only the upstream grammar name and detection fields.
`src/parser.c.gz` contains its unchanged generated `src/parser.c`, compressed
with gzip to avoid storing 53 MB of generated C in the repository. The
uncompressed parser's SHA-256 is:

```text
449b584d26b84fcc63bfabb4d8662381612a9211b23a1277324a902c780899a7
```

The Rust manifest, binding, and build script are local adapters for
`tree-sitter-language`. The build decompresses the parser into Cargo's output
directory and compiles it with the upstream scanner. No grammar generation,
Node installation, downloads, or system Objective-C toolchain is required.

When updating, copy these same files from a pinned upstream revision, gzip
the generated parser, record its hash here, and update `tree-sitter.json` with
the grammar name and detection fields from that revision. The project's
`build.rs` extracts this metadata automatically on the next build.
