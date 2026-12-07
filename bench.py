#!/usr/bin/env python3
# Type check with: uvx pyrefly check -p strict bench.py
# Lint and format with: uvx ruff check --fix bench.py && uvx ruff format bench.py
"""Runs syntaxstat on large Git repositories and reports how long it takes.

The repositories are cloned into bench-repos/ the first time, which needs about 13 GB, and reused
after that. Delete a repository's directory to download its latest version.

This needs Python 3.12. Files are already cached by the time of the fastest run, so the first run on
new files, such as those of a real `git difftool`, can be slower.

    python bench.py                  # everything
    python bench.py rails symfony    # only these repositories
"""

import argparse
import dataclasses
import io
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from collections import Counter
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent
EXE = (
    ROOT
    / "target"
    / "release"
    / ("syntaxstat.exe" if os.name == "nt" else "syntaxstat")
)

REPOS = {
    url.split("/")[1]: url
    for url in [
        "rails/rails",
        "facebook/react-native",
        "symfony/symfony",
        "flutter/flutter",
        "home-assistant/core",
        "swiftlang/swift",
        "grafana/grafana",
        "godotengine/godot",
        "NixOS/nixpkgs",
        "kubernetes/kubernetes",
        "rust-lang/rust",
        "microsoft/vscode",
        "elastic/elasticsearch",
        "torvalds/linux",
        "llvm/llvm-project",
        "dotnet/runtime",  # Slow because of one deeply nested XML file.
    ]
}

DEPTH = 50
# How many commits back to compare HEAD with.
COMMITS = [1, 10, DEPTH - 1]


@dataclasses.dataclass
class Result:
    """What was measured by running syntaxstat."""

    wall: float
    cpu: float
    memory: int
    files: int
    unsupported: int
    # How many unsupported files there are of each type.
    types: dict[str, int]
    total: str


def usage(process: subprocess.Popen[bytes]) -> tuple[float, int]:
    """Waits for a process, and returns its CPU time in seconds and peak memory in bytes."""
    if sys.platform == "win32":
        import ctypes
        from ctypes import wintypes

        class MemoryCounters(ctypes.Structure):
            _fields_ = [
                ("size", wintypes.DWORD),
                ("page_faults", wintypes.DWORD),
                ("peak", ctypes.c_size_t),
                ("others", ctypes.c_size_t * 7),
            ]

        kernel32 = ctypes.windll.kernel32
        # The number is PROCESS_QUERY_LIMITED_INFORMATION.
        handle = wintypes.HANDLE(kernel32.OpenProcess(0x1000, False, process.pid))
        process.wait()
        times = [wintypes.FILETIME() for _ in range(4)]
        memory = MemoryCounters(size=ctypes.sizeof(MemoryCounters))
        kernel32.GetProcessTimes(handle, *map(ctypes.byref, times))
        kernel32.K32GetProcessMemoryInfo(handle, ctypes.byref(memory), memory.size)
        kernel32.CloseHandle(handle)
        # The last two are the kernel and user time, in units of 100 ns.
        cpu = sum((t.dwHighDateTime << 32) + t.dwLowDateTime for t in times[2:]) / 1e7
        return cpu, memory.peak
    else:
        _, status, used = os.wait4(process.pid, 0)
        process.returncode = os.waitstatus_to_exitcode(status)
        # This is in bytes on macOS and kilobytes elsewhere.
        unit = 1 if sys.platform == "darwin" else 1024
        return used.ru_utime + used.ru_stime, used.ru_maxrss * unit


def run(paths: list[str], timeout: float) -> Result | str:
    """Runs syntaxstat, and returns an error message if it fails."""
    with tempfile.TemporaryFile() as stdout, tempfile.TemporaryFile() as stderr:
        start = time.perf_counter()
        process = subprocess.Popen([str(EXE), *paths], stdout=stdout, stderr=stderr)
        timer = threading.Timer(timeout, process.kill)
        timer.start()
        cpu, memory = usage(process)
        wall = time.perf_counter() - start
        timer.cancel()
        stdout.seek(0)
        stderr.seek(0)
        output = stdout.read().decode(errors="replace").splitlines()
        error = stderr.read().decode(errors="replace").strip()

    if process.returncode != 0:
        return (
            f"timed out after {timeout:g} s" if wall >= timeout else error or "failed"
        )

    rows = [line.strip().rsplit(" | ", 1) for line in output[:-1]]
    unsupported = [
        Path(name.rstrip()) for name, value in rows if value == "<unsupported>"
    ]
    return Result(
        wall=wall,
        cpu=cpu,
        memory=memory,
        files=len(rows),
        unsupported=len(unsupported),
        # `dataclasses.asdict` can't copy a `Counter`.
        types=dict(Counter(path.suffix or path.name for path in unsupported)),
        total=output[-1].split(", ", 1)[-1].removesuffix(" tokens total").strip(),
    )


def measure(paths: list[str], runs: int, timeout: float) -> Result | str:
    """Runs syntaxstat several times, and returns the result of the fastest run."""
    results: list[Result] = []
    for _ in range(runs):
        result = run(paths, timeout)
        if isinstance(result, str):
            return result
        results.append(result)
    return min(results, key=lambda result: result.wall)


def clone(name: str, directory: Path) -> str | None:
    """Clones a repository unless it is already there, and returns an error message if it fails."""
    target = directory / name
    # This file exists until the clone is finished, so that an interrupted one is not reused. Windows
    # can't rename a directory while another program, such as a virus scanner, is reading its files.
    incomplete = directory / f"{name}.incomplete"
    if target.exists() and not incomplete.exists():
        return None
    incomplete.touch()
    shutil.rmtree(target, onexc=make_writable)
    print(f"Cloning {REPOS[name]}...", flush=True)
    options = ["core.longpaths=true", "core.autocrlf=false", "core.symlinks=false"]
    result = subprocess.run(
        ["git", "clone", "--quiet", f"--depth={DEPTH}", "--single-branch"]
        + [f"--config={option}" for option in options]
        + [f"https://github.com/{REPOS[name]}.git", target],
        check=False,
        stderr=subprocess.PIPE,
        text=True,
        errors="replace",
    )
    if result.returncode != 0:
        return result.stderr.strip() or "git clone failed"
    incomplete.unlink()
    return None


def make_writable(
    function: Callable[[str], object], path: str, error: BaseException
) -> None:
    """Lets shutil.rmtree delete Git's read-only files on Windows."""
    if not isinstance(error, FileNotFoundError):
        os.chmod(path, 0o700)
        function(path)


def measure_diff(repo: Path, commits: int, runs: int, timeout: float) -> Result | str:
    """Measures what `git difftool -d -x syntaxstat` runs, without the time Git itself takes."""
    with tempfile.TemporaryDirectory() as temporary:
        result = Path(temporary) / "result.json"
        command = [sys.executable, Path(__file__).resolve(), "--runs", runs]
        command += ["--timeout", timeout, "--measure", result]
        # Git runs this in a shell, even on Windows.
        command = shlex.join(str(part).replace("\\", "/") for part in command)
        git = subprocess.run(
            ["git", "-c", f'difftool.bench.cmd={command} "$LOCAL" "$REMOTE"']
            + [
                "difftool",
                "--dir-diff",
                "--no-prompt",
                "--tool=bench",
                f"HEAD~{commits}",
                "HEAD",
            ],
            check=False,
            cwd=repo,
            capture_output=True,
            text=True,
            errors="replace",
        )
        if not result.exists():
            return git.stderr.strip() or "git difftool did not run syntaxstat"
        measured = json.loads(result.read_text())
        return measured if isinstance(measured, str) else Result(**measured)


def report(name: str, result: Result | str, limit: float) -> None:
    if isinstance(result, str):
        print(f"{name:24} FAILED: {result[:200]}", flush=True)
        return
    print(
        f"{name:24} {result.wall:7.2f} s{'*' if result.wall > limit else ' '}"
        f" {result.cpu / result.wall:5.1f} {result.memory / 2**30:6.2f} GB"
        f" {result.files:8,} {result.unsupported:11,}  {result.total}",
        flush=True,
    )


def main() -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument(
        "repos", nargs="*", metavar="REPO", help=f"any of: {', '.join(REPOS)}"
    )
    parser.add_argument(
        "--dir", type=Path, default=ROOT / "bench-repos", help="where to clone to"
    )
    parser.add_argument(
        "--runs", type=int, default=2, help="keep the fastest of this many runs [2]"
    )
    parser.add_argument(
        "--timeout", type=float, default=300, help="seconds allowed per run [300]"
    )
    parser.add_argument(
        "--limit", type=float, default=2, help="mark slower runs with a * [2]"
    )
    parser.add_argument(
        "--no-diffs", action="store_true", help="only count whole repositories"
    )
    # Git runs the script again with this to measure a diff.
    parser.add_argument(
        "--measure", nargs=3, metavar=("RESULT", "OLD", "NEW"), help=argparse.SUPPRESS
    )
    args = parser.parse_args()

    if args.measure:
        output, *paths = args.measure
        result = measure(paths, args.runs, args.timeout)
        data = result if isinstance(result, str) else dataclasses.asdict(result)
        Path(output).write_text(json.dumps(data))
        return 0

    if args.runs < 1:
        parser.error("--runs must be at least 1")
    if unknown := set(args.repos) - set(REPOS):
        parser.error(f"unknown repositories: {', '.join(sorted(unknown))}")
    names = [name for name in REPOS if not args.repos or name in args.repos]

    subprocess.run(["cargo", "build", "--release", "--locked"], cwd=ROOT, check=True)

    directory: Path = args.dir.resolve()
    directory.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(4) as pool:
        errors = dict(zip(names, pool.map(clone, names, [directory] * len(names))))

    failed = 0
    types: Counter[str] = Counter()
    print(
        f"\n{os.cpu_count()} threads available, fastest of {args.runs} runs, * over {args.limit:g} s"
    )
    print(
        f"\n{'':24} {'time':>9}  {'cores':>5} {'memory':>9} {'files':>8} {'unsupported':>11}  tokens"
    )
    for name in names:
        error = errors[name]
        result = error or measure([str(directory / name)], args.runs, args.timeout)
        report(name, result, args.limit)
        if isinstance(result, str):
            failed += 1
        else:
            types.update(result.types)

        if error or args.no_diffs:
            continue
        for commits in COMMITS:
            result = measure_diff(directory / name, commits, args.runs, args.timeout)
            report(
                f"  last {commits} commit{'s' if commits > 1 else ''}",
                result,
                args.limit,
            )
            failed += isinstance(result, str)

    print("\nMost common unsupported files:")
    for suffix, count in types.most_common(20):
        print(f"{count:8,} {suffix}")

    if failed:
        print(f"\n{failed} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    if isinstance(sys.stdout, io.TextIOWrapper):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
