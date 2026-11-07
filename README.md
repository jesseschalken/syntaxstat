# git-ast-count

A Rust binary and Git diff driver that parses both versions of a file with
tree-sitter and prints **after node count minus before node count**:

```text
+12
```

Decreases print `-12`; equal counts print `+0`. Single-file comparisons produce
one line. Comparing two directories produces a per-file report and total.

## Build and install

Install Rust and a C/C++ build toolchain (the tree-sitter runtime and grammars
compile native code). On Windows, use the Visual Studio C++ Build Tools with
the MSVC Rust toolchain.

```sh
cargo build --release --locked
cargo install --path . --locked
```

The binary is `target/release/git-ast-count` (`.exe` on Windows). `cargo install`
puts it in Cargo's bin directory; make sure that directory is on `PATH`.

## Configure as a Git diff driver

In the repository where you want to use it:

```sh
git config diff.ast-count.command 'git-ast-count --'
git config diff.ast-count.trustExitCode false
```

Add the desired patterns to that repository's `.gitattributes`, for example:

```gitattributes
*.rs   diff=ast-count
*.py   diff=ast-count
*.js   diff=ast-count
*.jsx  diff=ast-count
*.ts   diff=ast-count
*.tsx  diff=ast-count
*.json diff=ast-count
*.c    diff=ast-count
*.h    diff=ast-count
*.cpp  diff=ast-count
*.hpp  diff=ast-count
*.go   diff=ast-count
*.fs   diff=ast-count
*.fsx  diff=ast-count
*.fsi  diff=ast-count
*.cs   diff=ast-count
*.clj  diff=ast-count
*.cljs diff=ast-count
*.cljc diff=ast-count
*.edn  diff=ast-count
*.scala diff=ast-count
*.kt   diff=ast-count
*.kts  diff=ast-count
*.java diff=ast-count
*.xml  diff=ast-count
*.yaml diff=ast-count
*.yml  diff=ast-count
*.toon diff=ast-count
*.ml   diff=ast-count
*.mli  diff=ast-count
*.hs   diff=ast-count
*.bzl  diff=ast-count
*.star diff=ast-count
*.bazel diff=ast-count
BUILD diff=ast-count
WORKSPACE diff=ast-count
```

Then use `git diff` as usual, or `git diff --cached` for staged changes.
Use `git log --ext-diff -p` to enable the driver in history. The configuration
uses [Git's external diff driver protocol](https://git-scm.com/docs/gitattributes#_defining_an_external_diff_driver);
the binary accepts its seven arguments and the nine-argument rename form.
It detects the language from the repository path and reads content hints from
Git's supplied files, because its temporary filenames may have no useful
extension. Renames across supported file types use the corresponding grammar
for each side.

For files without a recognizable filename or first line, or to override
ambiguous headers, configure an explicit grammar:

```sh
git config diff.ast-python.command 'git-ast-count --language python --'
```

```gitattributes
scripts/my-script diff=ast-python
```

## Compare files directly

```sh
git-ast-count before.rs after.rs
git-ast-count --language rust before.txt after.txt
git-ast-count /dev/null added.rs
git-ast-count deleted.rs /dev/null
git-ast-count --help
```

Options go before the filenames. Use `--` before filenames starting with a dash.
If only one side can be identified, its grammar is used for both.

## Use with git difftool

For individual files, without saving any Git configuration:

```sh
git difftool --no-prompt --trust-exit-code --extcmd='git-ast-count --' -- '*.rs'
```

For one report covering all changed files:

```sh
git difftool --dir-diff --trust-exit-code --extcmd=git-ast-count
```

Add `--cached` to compare staged changes, or revisions such as `HEAD~1 HEAD`
to compare commits. In directory mode, `--extcmd` must name the executable
directly, without appended arguments or inner shell quotes. For example, from
this project's directory on Windows:

```powershell
git difftool --dir-diff --trust-exit-code --extcmd=./target/release/git-ast-count.exe
```

An absolute executable path containing spaces can be passed as
`--extcmd='C:/path with spaces/git-ast-count.exe'`. If you installed an earlier
version with `cargo install`, reinstall it to use directory mode.

## Directory reports

The binary automatically selects directory mode when both arguments are
directories, so it also works directly:

```sh
git-ast-count before-directory after-directory
git-ast-count --language rust before-directory after-directory
```

Example output:

```text
 added.json   | +5
 changed.json | +2
 deleted.json | -5
 readme.md    | skipped (unsupported language)
 same.rs      | +0
 5 files changed, +2 nodes total (1 skipped)
```

Files are matched by relative path and listed in sorted order. Byte-identical
files are omitted. Content changes with equal node counts, including comment
edits, are listed with `+0`. Added and deleted files use zero nodes for the
missing side, including when an existing file is empty. Renames appear as a
deletion and an addition; no rename detection is performed.

Changed unsupported files, files containing NUL bytes, and files that are not
UTF-8 are listed as skipped. The total is the sum of the reported signed node
deltas and excludes skipped files. The file count includes every listed path.
Use `--language` to override detection for all text files in a direct directory
comparison, or limit Git's pathspec to the languages you want to count.

Traversal includes nested and hidden directories without applying ignore rules.
File symlinks are followed, including the worktree links created by Git's
`--symlinks` mode. Directory symlinks are not traversed. Broken symlinks,
unreadable files, and filesystem entries such as devices or FIFOs produce an
error, with no partial report. Successful directory comparisons exit with 0.

## Supported grammars

| Language (`--language`) | Detected extensions / filenames |
| --- | --- |
| `rust` | `.rs` |
| `python` | `.py`, `.pyi`, `.pyw` |
| `javascript` (including JSX) | `.js`, `.jsx`, `.mjs`, `.cjs` |
| `typescript` | `.ts`, `.mts`, `.cts` |
| `tsx` | `.tsx` |
| `json` | `.json` |
| `c` | `.c`, `.h` |
| `cpp` | `.cc`, `.cpp`, `.cxx`, `.c++`, `.hh`, `.hpp`, `.hxx`, `.h++`, `.C`, `.H` |
| `go` | `.go` |
| `fsharp` (also `f#`) | `.fs`, `.fsx` |
| `fsharp-signature` | `.fsi` |
| `csharp` (also `c#`) | `.cs`, `.csx` |
| `clojure` | `.clj`, `.cljs`, `.cljc`, `.edn`, `.bb` |
| `scala` | `.scala`, `.sc`, `.sbt` |
| `kotlin` | `.kt`, `.kts` |
| `java` | `.java` |
| `xml` | `.xml`, `.xsd`, `.xsl`, `.xslt`, `.svg`, `.rng`, `.xaml`, `.axaml`, `.csproj`, `.fsproj`, `.vbproj`, `.props`, `.targets`, `.resx` |
| `yaml` (also `yml`) | `.yaml`, `.yml` |
| `toon` | `.toon` |
| `ocaml` | `.ml` |
| `ocaml-interface` | `.mli` |
| `haskell` | `.hs`, `.hs-boot` |
| `starlark` | `.bzl`, `.star`, `.bazel`; `BUILD`, `WORKSPACE` |

Extensions are case insensitive except `.C` and `.H`, which select C++.
Files without a supported filename or matching first-line rule produce an
error; apply attributes only to supported files or select a grammar explicitly.

F# signatures and OCaml interfaces select their dedicated grammar automatically.
Use `--language fsharp-signature` or `--language ocaml-interface` to select these
grammars explicitly. Starlark uses its own grammar, including for `BUILD.bazel`,
`WORKSPACE.bazel`, and `MODULE.bazel`.

The grammars are compiled into the binary; no parser downloads are needed at
runtime. TOON uses the [tree-sitter-toon grammar](https://github.com/3swordman/tree-sitter-toon)
for Token-Oriented Object Notation. TOON has no comment syntax; comment-like
text in string values is counted as data.

## Language detection

The binary embeds upstream `tree-sitter.json` files copied unchanged from the
grammar packages selected by `Cargo.lock`. It deserializes those files using
`tree-sitter-loader`'s `TreeSitterJSON` and `Grammar` types, retaining upstream
`file-types`, `first-line-regex`, and `content-regex` rules.

The metadata lives in three places:

- `metadata/upstream/`: unmodified metadata from 17 grammar packages.
  `metadata/sources.json` records the package versions and repositories.
- `metadata/fallbacks.json`: rules for F#, Starlark, and TypeScript, whose current
  packages omit `tree-sitter.json`. A fallback is used only when its grammar
  has no upstream entry.
- `metadata/overrides.json`: extra filename aliases and detection hints, parsed
  using the loader's `LanguageConfigurationJSON` type. File types are added to
  upstream lists; regex overrides replace the corresponding upstream rule.

Upstream entries for parsers we do not bundle, such as DTD and OCaml type
expressions, are ignored. Parser functions remain linked into the binary;
no `Loader` is constructed, and no grammars are discovered, compiled, or loaded
from disk at runtime. `build.rs` embeds the vendored files without accessing the
Cargo registry or network.

Selection uses this order:

1. An explicit `--language` selects the grammar for both files.
2. Match the logical filename against `file-types`, preferring the longest
   dot-separated suffix or whole filename, then an exact-case match.
3. If multiple grammars match, apply their `content-regex` rules. Prefer a
   longer regex match, then a grammar without a content rule, then a rule that
   did not match. Equal scores use catalog order.
4. If the filename is unrecognized, try `first-line-regex` rules. These recognize
   supported interpreter shebangs, XML declarations, and YAML version directives.

For example, an extensionless script beginning with `#!/usr/bin/env python3`
selects Python. A `.h` header defaults to C, with C++ selected when content
matches `namespace`, `template`, `class`, or `std::`. These are heuristics;
`--language` provides a deterministic override. Arbitrary source text without
a matching filename or first line is not classified.

When used by Git, filename rules use the original repository names, and content
rules use the actual before/after files. Neither content detection nor parsing
opens the logical repository path. Each side is identified independently, with
the other side's grammar as fallback when needed (including additions/deletions).

## Counting rules

- Exclude comment nodes and their entire subtrees, including documentation
  comments (such as Rust docs, Java/Kotlin/C# docs, and Haskell Haddock) and XML
  comments. Clojure `#_` reader-discard forms and XML prologs containing only
  comments are also excluded. Clojure `(comment ...)` remains a macro call and
  is counted as code.
- Count all other nodes exposed by tree-sitter, including the root, named nodes,
  and anonymous nodes such as punctuation and keywords. This is a concrete
  syntax tree count, rather than a count of only AST named nodes.
- Count error and missing nodes produced by tree-sitter's error recovery, so
  incomplete source can still be compared. Counts depend on grammar versions
  and their syntax coverage. The current F# grammar recovers some nested block
  comments as errors, which can affect the count.
- A missing side (`/dev/null`, including on Windows) has zero nodes. An existing
  empty file still has its grammar's root node.
- Ordinary formatting changes generally preserve counts. Equal counts do not
  imply equivalent code; renaming identifiers and many other edits can print `+0`.
- Files must contain UTF-8 source. Files are parsed independently; embedded
  language injections and macro expansion are not performed.
- Traversal uses a tree cursor, with no recursive Rust calls.

Successful comparisons exit with **0**, even for nonzero deltas, as required
by Git's default external diff behavior. Errors exit with **2** and write only
to stderr. Keep `trustExitCode` false; this program does not implement the
optional equality-based exit-code convention. Unmerged paths are rejected
because Git supplies no before/after pair for them.

This output is a metric for human inspection and cannot be applied as a patch.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --all-targets --locked
cargo run --example update_metadata --locked -- --check
```

Tests cover exact counts and signed deltas, language grammars, error cases,
metadata filename/first-line/content selection, recursive directory reports,
and real Git driver and `git difftool --dir-diff` invocations. Git must be
installed to run the integration tests.

After changing grammar dependency versions, refresh their metadata:

```sh
cargo run --example update_metadata --locked
```

The updater uses `cargo metadata --locked --offline` to find the direct grammar
dependencies, copies their `tree-sitter.json` files byte for byte, updates
`metadata/sources.json`, and removes obsolete vendored JSON files. It does not
download anything; run `cargo fetch --locked` first if dependencies are not
cached. Its `--check` mode verifies the snapshots against the locked packages
without modifying files. Commit the refreshed files with `Cargo.lock`.

Edit `metadata/overrides.json` for project-specific aliases or detection hints;
keep fallbacks only for missing upstream entries. Rebuild to embed changes.
A new grammar name must also map to a bundled parser in `src/language.rs`;
metadata alone does not add a parser or trigger downloads.
