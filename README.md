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
*.swift diff=ast-count
*.dart diff=ast-count
*.pl diff=ast-count
*.pm diff=ast-count
*.m diff=ast-count
*.mm diff=ast-count
*.cmake diff=ast-count
CMakeLists.txt diff=ast-count
*.mk diff=ast-count
*.mak diff=ast-count
Makefile diff=ast-count
GNUmakefile diff=ast-count
*.lua diff=ast-count
*.rb diff=ast-count
Gemfile diff=ast-count
Rakefile diff=ast-count
*.php diff=ast-count
*.sh diff=ast-count
*.bash diff=ast-count
*.ps1 diff=ast-count
*.psm1 diff=ast-count
*.psd1 diff=ast-count
*.html diff=ast-count
*.css diff=ast-count
*.sql diff=ast-count
*.r diff=ast-count
*.R diff=ast-count
*.jl diff=ast-count
*.ex diff=ast-count
*.exs diff=ast-count
*.erl diff=ast-count
*.hrl diff=ast-count
*.zig diff=ast-count
*.toml diff=ast-count
Dockerfile diff=ast-count
Containerfile diff=ast-count
*.f diff=ast-count
*.f90 diff=ast-count
*.F90 diff=ast-count
*.hcl diff=ast-count
*.tf diff=ast-count
*.tfvars diff=ast-count
*.nix diff=ast-count
*.sol diff=ast-count
*.proto diff=ast-count
```

Then use `git diff` as usual, or `git diff --cached` for staged changes.
Use `git log --ext-diff -p` to enable the driver in history. The configuration
uses [Git's external diff driver protocol](https://git-scm.com/docs/gitattributes#_defining_an_external_diff_driver);
the binary accepts its seven arguments and the nine-argument rename form.
It detects the language from the repository path and reads content hints from
Git's supplied files, because its temporary filenames may have no useful
extension. Renames across supported file types use the corresponding grammar
for each side.

Extensionless scripts can be identified by an interpreter shebang on their
first line. Custom naming conventions and detection hints can be added to
`metadata/overrides.json`; rebuild the binary after editing metadata.

## Compare files directly

```sh
git-ast-count before.rs after.rs
git-ast-count /dev/null added.rs
git-ast-count deleted.rs /dev/null
```

The binary accepts input paths or Git's external diff arguments, with no command
flags. Use `--` before filenames starting with a dash.
If only one side can be identified, its grammar is used for both.
If neither side can be identified, it prints `~unsupported file type~` to
stdout and exits with 0, so Git continues processing the remaining files.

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
Limit Git's pathspec to the languages you want to count, or update detection
metadata for additional filename conventions.

Traversal includes nested and hidden directories without applying ignore rules.
File symlinks are followed, including the worktree links created by Git's
`--symlinks` mode. Directory symlinks are not traversed. Broken symlinks,
unreadable files, and filesystem entries such as devices or FIFOs produce an
error, with no partial report. Successful directory comparisons exit with 0.

## Supported grammars

| Language | Detected extensions / filenames |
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
| `fsharp` (F#) | `.fs`, `.fsx` |
| `fsharp-signature` | `.fsi` |
| `csharp` (C#) | `.cs`, `.csx` |
| `clojure` | `.clj`, `.cljs`, `.cljc`, `.edn`, `.bb` |
| `scala` | `.scala`, `.sc`, `.sbt` |
| `kotlin` | `.kt`, `.kts` |
| `java` | `.java` |
| `xml` | `.xml`, `.xsd`, `.xsl`, `.xslt`, `.svg`, `.rng`, `.xaml`, `.axaml`, `.csproj`, `.fsproj`, `.vbproj`, `.props`, `.targets`, `.resx` |
| `yaml` | `.yaml`, `.yml` |
| `toon` | `.toon` |
| `ocaml` | `.ml` |
| `ocaml-interface` | `.mli` |
| `haskell` | `.hs`, `.hs-boot` |
| `starlark` | `.bzl`, `.star`, `.bazel`; `BUILD`, `WORKSPACE` |
| `swift` | `.swift` (including `Package.swift`) |
| `dart` | `.dart` |
| `perl` | `.pl`, `.pm`, `.t`, `.psgi` |
| `objc` (Objective-C) | `.m`, `.h`, `.objc`; content distinguishes shared extensions |
| `objcpp` (Objective-C++) | `.mm`; `.h` with both Objective-C and C++ hints |
| `cmake` | `.cmake`, `.cmake.in`; `CMakeLists.txt` |
| `make` (Makefile) | `.mk`, `.mak`, `.dsp`; `Makefile`, `makefile`, `MAKEFILE`, `GNUmakefile`, `Makefile.am`, `Makefile.in` |
| `lua` | `.lua` |
| `ruby` | `.rb`, `.rake`, `.gemspec`; `Gemfile`, `Rakefile`, `Guardfile`, `Vagrantfile`, `Brewfile` |
| `php` | `.php`, `.php3`, `.php4`, `.php5`, `.php7`, `.php8`, `.phtml` |
| `bash` (shell) | `.sh`, `.bash`, `.ebuild`, `.eclass`; `.bashrc`, `.bash_profile`, `.bash_login`, `.bash_logout`, `.profile` |
| `powershell` | `.ps1`, `.psm1`, `.psd1` |
| `html` | `.html`, `.htm`, `.xhtml` |
| `css` | `.css` |
| `sql` | `.sql` |
| `r` | `.r`, `.R` |
| `julia` | `.jl` |
| `elixir` | `.ex`, `.exs` |
| `erlang` | `.erl`, `.hrl`, `.escript` |
| `zig` | `.zig` |
| `toml` | `.toml` |
| `dockerfile` | `.dockerfile`, `.docker`, `.container`; `Dockerfile`, `Containerfile` |
| `fortran` | `.f`, `.for`, `.ftn`, `.f77`, `.f90`, `.f95`, `.f03`, `.f08`, `.f18` |
| `matlab` | `.m` with MATLAB hints; Octave shebangs |
| `hcl` | `.hcl` |
| `terraform` (using the HCL parser) | `.tf`, `.tfvars` |
| `nix` | `.nix` |
| `solidity` | `.sol` |
| `proto` (Protocol Buffers) | `.proto` |

Extensions are case insensitive except `.C` and `.H`, which select C++.
Files without a supported filename or matching first-line rule print
`~unsupported file type~` in single-file mode or appear as skipped in directory
reports. Both cases exit successfully. Extend the detection metadata to add
filename conventions for a bundled grammar.

F# signatures and OCaml interfaces select their dedicated grammar automatically.
Starlark uses its own grammar, including for `BUILD.bazel`,
`WORKSPACE.bazel`, and `MODULE.bazel`.

Objective-C++ uses a dedicated grammar that handles mixed Objective-C and C++,
including message sends, templates, and namespaces. Its pinned MIT-licensed
sources and local Rust bindings live in
[`vendor/tree-sitter-objcpp`](vendor/tree-sitter-objcpp/README.md). The generated
C parser is stored compressed and unpacked during compilation. Building it
requires only the same Rust and C/C++ toolchain used by the other grammars.

PHP includes its PHP/HTML grammar; shell scripts use the Bash grammar. SQL uses
the `tree-sitter-sequel` grammar, and Terraform files use the HCL parser.
Embedded JavaScript/CSS in HTML and shell commands in build files are not
parsed separately.

The grammars are compiled into the binary; no parser downloads are needed at
runtime. TOON uses the [tree-sitter-toon grammar](https://github.com/3swordman/tree-sitter-toon)
for Token-Oriented Object Notation. TOON has no comment syntax; comment-like
text in string values is counted as data.

## Language detection

The binary embeds reduced `tree-sitter.json` snapshots from the grammar packages
selected by `Cargo.lock`. Each snapshot contains only `grammars` with `name`,
`file-types`, `first-line-regex`, and `content-regex` fields. Optional fields are
omitted when absent. Detection rules retain their upstream values and order;
package metadata, scopes, query paths, and binding settings are discarded.

The metadata lives in three places:

- `metadata/upstream/`: reduced detection metadata from the bundled grammar packages.
  `metadata/sources.json` records the package versions and repositories.
- `metadata/fallbacks.json`: rules for packages that omit `tree-sitter.json`,
  including F#, Starlark, TypeScript, Swift, Perl, Objective-C, SQL, Elixir,
  Erlang, Fortran, Nix, and Protocol Buffers. A fallback is used only when its
  grammar has no upstream entry.
- `metadata/overrides.json`: extra filename aliases and detection hints, parsed
  using the loader's `LanguageConfigurationJSON` type. File types are added to
  upstream lists; regex overrides replace the corresponding upstream rule.

Upstream entries for parsers we do not bundle, such as DTD, PHP-only, and OCaml type
expressions, are ignored. Parser functions remain linked into the binary;
no `Loader` is constructed, and no grammars are discovered, compiled, or loaded
from disk at runtime. `build.rs` embeds the vendored files without accessing the
Cargo registry or network.

Selection uses this order:

1. Match the logical filename against `file-types`, preferring the longest
   dot-separated suffix or whole filename, then an exact-case match.
2. If multiple grammars match, apply their `content-regex` rules. Prefer a
   longer regex match, then a grammar without a content rule, then a rule that
   did not match. Equal scores use catalog order.
3. If the filename is unrecognized, try `first-line-regex` rules. These recognize
   supported interpreter shebangs, XML declarations, and YAML version directives.

For example, an extensionless script beginning with `#!/usr/bin/env python3`
selects Python. A `.h` header defaults to C, with C++ selected when content
matches `namespace`, `template`, `class`, or `std::`. These are heuristics,
customizable through `metadata/overrides.json`. Arbitrary source text without a
matching filename or first line is not classified.

Shared `.h` headers also select Objective-C for `@interface`, `@protocol`,
`@class`, or `#import` hints, and Objective-C++ when Objective-C and C++ hints
occur together. `.m` defaults to Objective-C; MATLAB function/class definitions,
percent comments, assignments, and common script forms select MATLAB instead.
These rules are heuristics and can be customized in `metadata/overrides.json`.
The `.mm` extension always selects Objective-C++. Whole build filenames such as
`CMakeLists.txt`, `Makefile`, and `Gemfile` work in nested directories too.

When used by Git, filename rules use the original repository names, and content
rules use the actual before/after files. Neither content detection nor parsing
opens the logical repository path. Each side is identified independently, with
the other side's grammar as fallback when needed (including additions/deletions).

## Counting rules

- Exclude comment nodes and their entire subtrees, including documentation
  comments (such as Rust docs, Java/Kotlin/C# docs, and Haskell Haddock) and XML
  comments. Clojure `#_` reader-discard forms and XML prologs containing only
  comments are also excluded, along with Perl POD documentation, Dart doc
  comments, Swift multiline comments, and CMake bracket comments. Clojure
  `(comment ...)` remains a macro call and is counted as code. SQL `COMMENT ON`
  statements and Elixir `@doc`/`@moduledoc` attributes are code, not comments.
- Count all other nodes exposed by tree-sitter, including the root, named nodes,
  and anonymous nodes such as punctuation and keywords. This is a concrete
  syntax tree count, rather than a count of only AST named nodes.
- Count error and missing nodes produced by tree-sitter's error recovery, so
  incomplete source can still be compared. Counts depend on grammar versions
  and their syntax coverage. The current F# grammar recovers some nested block
  comments as errors; the PowerShell grammar recovers empty and comment-only
  files as errors. Recovery nodes can affect the count even when comments are
  excluded.
- A missing side (`/dev/null`, including on Windows) has zero nodes. An existing
  empty file still has its grammar's root node.
- Ordinary formatting changes generally preserve counts. Equal counts do not
  imply equivalent code; renaming identifiers and many other edits can print `+0`.
  Some grammars expose significant newlines: adding a final newline to a
  comment-only MATLAB file can add a node.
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
dependencies, extracts the detection fields from their `tree-sitter.json` files, updates
`metadata/sources.json`, and removes obsolete vendored JSON files. It does not
download anything; run `cargo fetch --locked` first if dependencies are not
cached. Its `--check` mode verifies the reduced snapshots against the locked packages
without modifying files. Commit the refreshed files with `Cargo.lock`.

Grammar dependencies may use Cargo aliases (Perl uses `ts-parser-perl` under
the `tree-sitter-perl` alias) or local paths (Objective-C++); the updater
includes both. Local Objective-C++ source updates must follow its vendor README.

Edit `metadata/overrides.json` for project-specific aliases or detection hints;
keep fallbacks only for missing upstream entries. Rebuild to embed changes.
A new grammar name must also map to a bundled parser in `src/language.rs`;
metadata alone does not add a parser or trigger downloads.
