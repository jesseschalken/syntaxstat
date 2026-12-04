# astsizediff

A Rust binary and Git diff driver that prints the number of syntax nodes added and removed. Parsing is done with [tree-sitter](https://tree-sitter.github.io/tree-sitter/) and file type detection with [linguist](https://crates.io/crates/linguist).

## Usage

Pass a single file to get the number of nodes.

```
$ astsizediff foo.py
834
```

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

Pass two files to get the number of nodes added and removed. Two nodes are considered the same if they have the same contents except for child nodes and their parents are the same. The children of matching nodes are aligned with a sequence diff, so inserting or removing a node does not change how its later siblings match.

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

Unsupported file types show `<unsupported>` instead of the count or nodes added/removed.

With two arguments, if one is a directory and the other is not, the file is treated as a virtual directory containing only that file for the purpose of comparison. Pass `--summary` to force the arguments to be compared as directories (even with one argument), or `--oneline` to force the single line output even for directories (this sums the values across files). Use `--net` to show the net addition/removal instead of separate addition and removal numbers.

When stdout is a terminal, remove counts are printed in red and added counts are printed in green. `0` (no removals or additions) or `<unsupported>` is printed without color.


## With `git difftool`

`git difftool --dir-diff` copies the changed files from each side into two temporary directories and runs the tool once with both, so `astsizediff` prints a line for each changed file along with the totals. Unchanged files are left out of the directories, so they don't appear in the output.

### One-off

Pass the command with `--extcmd` (`-x`):

```
$ git difftool -d -x astsizediff HEAD~2 HEAD
Cargo.lock  | +90 -6
Cargo.toml  | +9 -3
README.md   | +5 -3
src/main.rs | +1423 -406
4 changed files, +1527 -418 nodes total
```

### Configured with `git config`

Define a named diff tool:

```
$ git config --global difftool.astsizediff.cmd 'astsizediff "$LOCAL" "$REMOTE"'
```

Then select it with `--tool` (`-t`):

```
$ git difftool -d -t astsizediff HEAD~2
```

Or make it the default and drop `-t`:

```
$ git config --global diff.tool astsizediff
$ git difftool -d HEAD~2
```
