# astsizediff

A Rust binary and Git diff driver that prints the number of syntax nodes added and removed. Parsing is done with [tree-sitter](https://tree-sitter.github.io/tree-sitter/) and file type detection with [linguist](https://crates.io/crates/linguist).

## Usage

Pass a single file to get the number of nodes.

```
$ astsizediff foo.py
834
```

A node only counts if it owns some text that isn't part of a child node, so nodes that just group other nodes are free. For example, in TypeScript `foo(a,b)` is 6 nodes and `foo(a)(b)` is 7. A node whose own text is split up by its children counts once for each piece. Comments are not counted.

Or parse from stdin.

```
$ astsizediff < foo.py
834
```

Pass a directory to get a size for the whole tree along with the total.

```
$ astsizediff my_project/
Cargo.lock             | 76
Cargo.toml             | 3
README.md              | 42
src/detection_rules.rs | 259
src/main.rs            | 12
5 files, 392 nodes total
```

Directories are walked with the [ignore](https://crates.io/crates/ignore) crate's defaults, except that hidden files are included. In a Git working tree, files ignored by Git (through `.gitignore`, `.git/info/exclude` or your global ignore file) are left out. Files listed in `.ignore` and `.rgignore` files are also left out, and so is any `.git` directory.

Pass two files to get the number of nodes added and removed. Each file is split into the pieces of text owned by its nodes, and the two lists are compared with a sequence diff. Nesting is ignored, so wrapping code in an `if` only counts the `if` itself, and so is whitespace between nodes, except inside strings and other literal text.

```
$ astsizediff foo.py bar.py
+316 -255
```

Pass two directories to get the difference for each different file, along with the totals:

```
$ astsizediff my_project/ my_project2/
Cargo.lock             | +38
Cargo.toml             | -85
README.md              | +641 -12
src/detection_rules.rs | 0
src/main.rs            | +12 -53
5 changed files, +7824 -942 nodes total
```

A file that was moved without changing its contents shows where it went instead of a count, and adds nothing to the totals. The old and new paths each get a line and each count as a changed file.

```
src/util/mod.rs | moved from src/util.rs
src/util.rs     | moved to src/util/mod.rs
```

Unsupported file types show `<unsupported>` instead of the count or nodes added/removed.

With two arguments, if one is a directory and the other is not, the file is treated as a virtual directory containing only that file for the purpose of comparison. Pass `--summary` to force the arguments to be compared as directories (even with one argument), or `--oneline` to force the single line output even for directories (this sums the values across files). Use `--net` to show the net addition/removal instead of separate addition and removal numbers.

When stdout is a terminal, remove counts are printed in red and added counts are printed in green. `0` (no removals or additions) or `<unsupported>` is printed without color.


## With `git difftool`

### One-off

```
$ git difftool -d -x astsizediff HEAD~2 HEAD
Cargo.lock  | +90 -6
Cargo.toml  | +9 -3
README.md   | +5 -3
src/main.rs | +1423 -406
4 changed files, +1527 -418 nodes total
```

### As a Git alias

```
$ git config --global alias.astsizediff 'difftool -d -x astsizediff'
```

Then pass it the same arguments as `git diff`:

```
$ git astsizediff HEAD~2
```
