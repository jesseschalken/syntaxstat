# syntaxstat

An alternative to `diff --stat` and `sloccount` that counts syntax tokens excluding comments, instead of lines.

## Background

At some point you will need an answer to "How much code is it?" regarding a project or diff. This is usually answered by raw lines from `diff --stat` or lines excluding whitespace and comments with [sloccount](https://dwheeler.com/sloccount/).

`syntaxstat` provides a measure of code volume intended to better reflect the time required for human or AI to read and understand code or a diff, and the maintenance burden it imposes, unaffected by line wrapping or the length of names and keywords.

This provides a metric for humans and AI to track alongside type safety and test coverage to minimise code's maintenance burden and impact on human review. It is also useful as a tie-breaker to decide whether a particular abstraction or refactoring provides a benefit.

A token is roughly a leaf of the syntax tree: a name, operator, bracket or piece of a string. For example, `foo(a, b)` is 6 tokens.

Keep in mind [Goodhart's Law](https://en.wikipedia.org/wiki/Goodhart%27s_law) and that any metric can be gamed. In particular, minimising syntax tokens can reduce separation of concerns. In the extreme case the metric can be gamed by defining the entire program in a large string literal and a small interpreter, because the contents of a string are a single token (plus escapes).

Uses:

- [tree-sitter](https://tree-sitter.github.io/tree-sitter/) for parsing a large number of languages
- [linguist](https://crates.io/crates/linguist) for file type detection
- [ignore](https://crates.io/crates/ignore) to respect `.gitignore` rules
- [similar](https://crates.io/crates/similar) for the diff algorithm
- [rayon](https://crates.io/crates/rayon) for parallelism

## Installation

[Install cargo](https://doc.rust-lang.org/cargo/getting-started/installation.html) and then:

```
$ cargo install --locked syntaxstat
```

## Usage

Pass a single file to get the number of tokens.

```
$ syntaxstat foo.py
834
```

Or from stdin:

```
$ syntaxstat --filename foo.py < foo.py
834
```

The language is detected from the file name as well as the contents. Use `--filename` to give a name where there isn't one, as with stdin, or to override it.

Pass a directory to get a size for the whole tree along with the total.

```
$ syntaxstat my_project/
 Cargo.lock             | 76
 Cargo.toml             | 3
 README.md              | 42
 src/detection_rules.rs | 259
 src/main.rs            | 12
 5 files, 392 tokens total
```

Files ignored by Git are left out, as are any listed in `.ignore` or `.rgignore` files. `.gitignore` files only apply inside a Git repository.

Pass two files to get the number of tokens added and removed.

```
$ syntaxstat foo.py bar.py
+316 -255
```

Pass two directories to get the difference for each changed file, along with the totals:

```
$ syntaxstat my_project/ my_project2/
 Cargo.lock             | +38
 Cargo.toml             | -85
 README.md              | +641 -12
 src/detection_rules.rs | 0
 src/main.rs            | +12 -53
 5 changed files, +691 -150 tokens total
```

A moved file is shown as such without contributing to the count. Only unmodified files are detected as moved.

```
 src/util/mod.rs | moved from src/util.rs
 src/util.rs     | moved to src/util/mod.rs
```

Unsupported file types show `<unsupported>` and don't contribute to the count. Use `--list-languages` to list the supported languages.

Use `--summary` to force the directory style of output, even when arguments are files.

Use `--oneline` to force the single line output, even when arguments are directories. For directories, this is the total across all files.

Use `--net` to show the net increase/decrease instead of separate addition and removal numbers.

Use `git difftool -d -x syntaxstat` to use it as a `git` diff tool:

```
$ git difftool -d -x syntaxstat HEAD~2 HEAD
 Cargo.lock  | +90 -6
 Cargo.toml  | +9 -3
 README.md   | +5 -3
 src/main.rs | +1423 -406
 4 changed files, +1527 -418 tokens total
```

You can define this as an alias:

```
$ git config --global alias.syntaxstat 'difftool -d -x syntaxstat'
```

Then pass it the same arguments as `git diff`:

```
$ git syntaxstat HEAD~2
```
