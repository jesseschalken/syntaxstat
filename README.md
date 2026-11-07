# astsizediff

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

The binary is `target/release/astsizediff` (`.exe` on Windows). `cargo install`
puts it in Cargo's bin directory; make sure that directory is on `PATH`.

## Configure as a Git diff driver

In the repository where you want to use it:

```sh
git config diff.astsizediff.command 'astsizediff --'
git config diff.astsizediff.trustExitCode false
```

If you previously configured the `ast-count` driver, reinstall the renamed
binary and update existing `.gitattributes` entries to `diff=astsizediff`.
Alternatively, keep those entries and run
`git config diff.ast-count.command 'astsizediff --'` in that repository.

Add the desired patterns to that repository's `.gitattributes`, for example:

```gitattributes
*.rs   diff=astsizediff
*.py   diff=astsizediff
*.js   diff=astsizediff
*.jsx  diff=astsizediff
*.ts   diff=astsizediff
*.tsx  diff=astsizediff
*.json diff=astsizediff
*.c    diff=astsizediff
*.h    diff=astsizediff
*.cpp  diff=astsizediff
*.hpp  diff=astsizediff
*.go   diff=astsizediff
*.fs   diff=astsizediff
*.fsx  diff=astsizediff
*.fsi  diff=astsizediff
*.cs   diff=astsizediff
*.clj  diff=astsizediff
*.cljs diff=astsizediff
*.cljc diff=astsizediff
*.edn  diff=astsizediff
*.scala diff=astsizediff
*.kt   diff=astsizediff
*.kts  diff=astsizediff
*.java diff=astsizediff
*.xml  diff=astsizediff
*.dtd  diff=astsizediff
*.yaml diff=astsizediff
*.yml  diff=astsizediff
*.toon diff=astsizediff
*.ml   diff=astsizediff
*.mli  diff=astsizediff
*.hs   diff=astsizediff
*.bzl  diff=astsizediff
*.star diff=astsizediff
*.bazel diff=astsizediff
BUILD diff=astsizediff
WORKSPACE diff=astsizediff
*.swift diff=astsizediff
*.dart diff=astsizediff
*.pl diff=astsizediff
*.pm diff=astsizediff
*.m diff=astsizediff
*.cmake diff=astsizediff
CMakeLists.txt diff=astsizediff
*.mk diff=astsizediff
*.mak diff=astsizediff
Makefile diff=astsizediff
GNUmakefile diff=astsizediff
*.lua diff=astsizediff
*.rb diff=astsizediff
Gemfile diff=astsizediff
Rakefile diff=astsizediff
*.php diff=astsizediff
*.sh diff=astsizediff
*.bash diff=astsizediff
*.ps1 diff=astsizediff
*.psm1 diff=astsizediff
*.psd1 diff=astsizediff
*.html diff=astsizediff
*.css diff=astsizediff
*.sql diff=astsizediff
*.r diff=astsizediff
*.R diff=astsizediff
*.jl diff=astsizediff
*.ex diff=astsizediff
*.exs diff=astsizediff
*.erl diff=astsizediff
*.hrl diff=astsizediff
*.zig diff=astsizediff
*.toml diff=astsizediff
Dockerfile diff=astsizediff
Containerfile diff=astsizediff
*.f diff=astsizediff
*.f90 diff=astsizediff
*.F90 diff=astsizediff
*.hcl diff=astsizediff
*.tf diff=astsizediff
*.tfvars diff=astsizediff
*.nix diff=astsizediff
*.sol diff=astsizediff
*.proto diff=astsizediff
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
the `OVERRIDES` constant in `src/detection_rules.rs`; rebuild after editing it.

## Compare files directly

```sh
astsizediff before.rs after.rs
astsizediff /dev/null added.rs
astsizediff deleted.rs /dev/null
```

The binary accepts input paths or Git's external diff arguments, with no command
flags. Use `--` before filenames starting with a dash.
If only one side can be identified, its grammar is used for both.
If neither side can be identified, it prints `~unsupported file type~` to
stdout and exits with 0, so Git continues processing the remaining files.

## Use with git difftool

For individual files, without saving any Git configuration:

```sh
git difftool --no-prompt --trust-exit-code --extcmd='astsizediff --' -- '*.rs'
```

For one report covering all changed files:

```sh
git difftool --dir-diff --trust-exit-code --extcmd=astsizediff
```

Add `--cached` to compare staged changes, or revisions such as `HEAD~1 HEAD`
to compare commits. In directory mode, `--extcmd` must name the executable
directly, without appended arguments or inner shell quotes. For example, from
this project's directory on Windows:

```powershell
git difftool --dir-diff --trust-exit-code --extcmd=./target/release/astsizediff.exe
```

An absolute executable path containing spaces can be passed as
`--extcmd='C:/path with spaces/astsizediff.exe'`. If you installed an earlier
version with `cargo install`, reinstall it to use directory mode.

## Directory reports

The binary automatically selects directory mode when both arguments are
directories, so it also works directly:

```sh
astsizediff before-directory after-directory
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
| `dtd` | `.dtd` |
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

PHP includes its PHP/HTML grammar; shell scripts use the Bash grammar. SQL uses
the `tree-sitter-sequel` grammar, and Terraform files use the HCL parser.
Embedded JavaScript/CSS in HTML and shell commands in build files are not
parsed separately.

The grammars are compiled into the binary; no parser downloads are needed at
runtime. TOON uses the [tree-sitter-toon grammar](https://github.com/3swordman/tree-sitter-toon)
for Token-Oriented Object Notation. TOON has no comment syntax; comment-like
text in string values is counted as data.

## Language detection

During compilation, `build.rs` extracts `tree-sitter.json` from the grammar
packages selected by `Cargo.lock`. The generated metadata contains only `grammars` with `name`,
`file-types`, `first-line-regex`, and `content-regex` fields. Optional fields are
omitted when absent. Detection rules retain their upstream values and order;
package metadata, scopes, query paths, and binding settings are discarded.

The metadata comes from three places:

- The grammar dependencies' `tree-sitter.json` files: extracted and reduced
  into Cargo's `OUT_DIR`, then embedded in the binary. No snapshots are saved
  in the source tree.
- `FALLBACKS` in `src/detection_rules.rs`: rules for packages that omit `tree-sitter.json`,
  including F#, Starlark, TypeScript, Swift, Perl, Objective-C, SQL, Elixir,
  Erlang, Fortran, Nix, and Protocol Buffers. A fallback is used only when its
  grammar has no upstream entry.
- `OVERRIDES` in `src/detection_rules.rs`: extra filename aliases and detection hints.
  Rules are typed Rust constants. File types are added to
  upstream lists; regex overrides replace the corresponding upstream rule.

Upstream parser entries include PHP-only and OCaml type expressions, which have
no filename rules in their metadata. Parser functions remain linked into the binary;
no `Loader` is constructed, and no grammars are discovered, compiled, or loaded
from disk at runtime. `build.rs` uses `cargo metadata --locked --offline` to
locate the direct grammar dependencies already downloaded by Cargo, including
aliased packages and local paths. It reads their metadata without network access.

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
customizable through `OVERRIDES` in `src/detection_rules.rs`. Arbitrary source text without a
matching filename or first line is not classified.

Shared `.h` headers also select Objective-C for `@interface`, `@protocol`,
`@class`, or `#import` hints. `.m` defaults to Objective-C; MATLAB function/class definitions,
percent comments, assignments, and common script forms select MATLAB instead.
These rules are heuristics and can be customized in `src/detection_rules.rs`.
Objective-C++ (`.mm`) is unsupported. Whole build filenames such as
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
```

Tests cover exact counts and signed deltas, language grammars, error cases,
metadata filename/first-line/content selection, recursive directory reports,
and real Git driver and `git difftool --dir-diff` invocations. Git must be
installed to run the integration tests.

Metadata extraction runs automatically during builds. Changing `Cargo.toml`,
`Cargo.lock`, or a dependency's metadata triggers regeneration. No manual
refresh command is needed. For an offline build, run `cargo fetch --locked`
while online first if dependencies are not cached.

Grammar dependencies may use Cargo aliases (Perl uses `ts-parser-perl` under
the `tree-sitter-perl` alias) or local paths; extraction includes both.

Edit `OVERRIDES` in `src/detection_rules.rs` for project-specific aliases or
detection hints; keep `FALLBACKS` only for missing upstream entries. Use
`Rule::new(name).files(&[...]).first_line(regex).content(regex)` to define rules,
omitting methods for fields that need no change. Rebuild to embed changes.
A new grammar name must also map to a bundled parser in `src/language.rs`;
metadata alone does not add a parser or trigger downloads.
