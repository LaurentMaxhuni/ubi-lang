"""Compare Ubi with other languages. Runs inside the container, see README.md."""
import argparse, json, os, platform, re, select, shutil, signal, statistics, subprocess, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORK = Path("/tmp/bench")
LIMIT = 20  # seconds for one run or build
PROGRAMS = ["calls", "floats", "lists", "words", "records"]
# The same constant is replaced in every language's source.
SMALL = {"calls": ("42", "25"), "floats": ("1000\n", "100\n"), "lists": ("1000000", "20000"),
         "words": ("200000", "5000"), "records": ("5000", "50")}
EXPECTED = {"calls": "267914296", "floats": "254537", "lists": "979963", "words": "1009199", "records": "144915"}
EXPECTED_SMALL = {"calls": "75025", "floats": "0", "lists": "599601", "words": "1009005", "records": "1176"}
JS_MAIN = "import('./out/main.mjs').then(async m => console.log(await m.main()))"
PACKAGE = 'Package {\n    name: "bench"\n    version: "0.1.0"\n    entry: "bench.main"\n}\n'


class Lang:
    def __init__(self, name, ext, build, run, dev=None):
        self.name, self.ext, self.build, self.run, self.dev = name, ext, build, run, dev


LANGS = [
    Lang("Ubi native", "ubi", ["ubi", "build", "main.ubi", "--backend", "native", "--out-dir", "out"], ["out/ubi-app"]),
    Lang("Ubi JavaScript", "ubi", ["ubi", "build", "main.ubi", "--out-dir", "out"], ["node", "-e", JS_MAIN]),
    Lang("Ubi interpreter", "ubi", None, ["ubi", "run", "main.ubi", "--engine", "interpreter"]),
    Lang("Rust", "rs", ["rustc", "--edition=2021", "-O", "main.rs", "-o", "app"], ["./app"],
         ["rustc", "--edition=2021", "-Cincremental=inc", "main.rs", "-o", "app"]),
    # Ubi, Blood and Rattle stop on integer overflow. A Rust release build doesn't by default.
    Lang("Rust, overflow checks", "rs", ["rustc", "--edition=2021", "-O", "-Coverflow-checks=yes", "main.rs", "-o", "app"], ["./app"]),
    Lang("Go", "go", ["go", "build", "-o", "app", "main.go"], ["./app"]),
    Lang("Node", "js", None, ["node", "main.js"]),
    Lang("Blood", "blood", ["blood", "build", "-o", "app", "--release"], ["./app"], ["blood", "build", "-o", "app", "--dev"]),
    Lang("Rattle", "rs", ["rattle-run", "--build-only", "--release", "-o", "app", "main.rs"], ["./app"],
         ["rattle-run", "--build-only", "-o", "app", "main.rs"]),
]


def choose(text):
    """Pick languages from comma-separated names. One name has a comma in it, so try long names first."""
    chosen, rest = set(), text.strip()
    while rest:
        for name in sorted((lang.name for lang in LANGS), key=len, reverse=True):
            if rest == name or re.match(re.escape(name) + r"\s*,", rest):
                chosen.add(name)
                rest = rest[len(name):].lstrip(" ,")
                break
        else:
            raise SystemExit(f"Unknown language: {rest}\nChoose from: {'; '.join(lang.name for lang in LANGS)}")
    return [lang for lang in LANGS if lang.name in chosen]


def call(command, folder):
    """Return seconds, output and whether it finished."""
    with open(folder / "output.txt", "wb") as out:
        start = time.perf_counter()
        process = subprocess.Popen(command, cwd=folder, stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT,
                                   start_new_session=True)
        deadline = start + LIMIT
        while True:
            # Block for the exit, but give up at the limit.
            pid, status = wait(process.pid, deadline)
            if pid:
                break
            # A build or /usr/bin/time has children, which must stop too.
            os.killpg(process.pid, signal.SIGKILL)
            os.waitpid(process.pid, 0)
            process.returncode = -9
            return None, "", False
        seconds = time.perf_counter() - start
        process.returncode = os.waitstatus_to_exitcode(status)
    text = (folder / "output.txt").read_text(errors="replace")
    if process.returncode:
        raise SystemExit(f"{command} failed in {folder}:\n{text[-3000:]}")
    return seconds, text, True


def peak(command, folder):
    """Peak memory in MB, from a separate run so that it doesn't affect the timing."""
    _, _, done = call(["/usr/bin/time", "-f", "%M", "-o", "memory.txt", *command], folder)
    if not done:
        return None
    return round(int((folder / "memory.txt").read_text().split()[-1]) / 1024, 1)


def wait(pid, deadline):
    handle = os.pidfd_open(pid)
    try:
        ready, _, _ = select.select([handle], [], [], max(0, deadline - time.perf_counter()))
        return os.waitpid(pid, 0) if ready else (0, 0)
    finally:
        os.close(handle)


def stage(lang, name, source):
    folder = WORK / (lang.name.replace(" ", "-").lower() + "-" + name)
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    write(lang, folder, source)
    return folder


def write(lang, folder, source):
    (folder / f"main.{lang.ext}").write_text(source)
    if lang.ext == "blood":
        (folder / "package.blood").write_text(PACKAGE)


def source(lang, program, small):
    text = (HERE / "programs" / f"{program}.{lang.ext}").read_text()
    if small:
        old, new = SMALL[program]
        if old.endswith("\n"):  # only the size, not the divisors
            text, count = re.subn(r"(size\b[^\n]*?)1000\b", lambda m: m[1] + new.strip(), text, count=1)
        else:
            count = text.count(old)
            text = text.replace(old, new)
        assert count == 1, (lang.name, program, count)
    return text


def speed(langs, small, runs):
    results = {}
    for program in PROGRAMS:
        ready, answers, samples, memory = [], {}, {}, {}
        for lang in langs:
            if lang.name == "Ubi interpreter" and not small:
                continue
            folder = stage(lang, program, source(lang, program, small))
            if lang.build and not call(lang.build, folder)[2]:
                samples[lang.name] = None
                continue
            _, text, done = call(lang.run, folder)  # warm-up, also checks the answer
            if not done:
                samples[lang.name] = None
                continue
            answers[lang.name] = text.strip().splitlines()[-1]
            ready.append((lang, folder))
            samples[lang.name] = []
            memory[lang.name] = peak(lang.run, folder)
        wanted = (EXPECTED_SMALL if small else EXPECTED)[program]
        assert all(answer == wanted for answer in answers.values()), (program, answers)
        # Take turns, so a slow moment on the computer doesn't hit one language only.
        for turn in range(runs if ready else 0):
            for lang, folder in ready[turn % len(ready):] + ready[:turn % len(ready)]:
                seconds, _, done = call(lang.run, folder)
                if done:
                    samples[lang.name].append(seconds)
        results[program] = {name: None if not times else {
            "ms": round(statistics.median(times) * 1000, 1),
            "min_ms": round(min(times) * 1000, 1),
            "max_ms": round(max(times) * 1000, 1),
            "peak_mb": memory[name]} for name, times in samples.items()}
        print(program, "small" if small else "full", json.dumps(results[program]), file=sys.stderr, flush=True)
    return results


def large(ext, functions, edit):
    """A generated program with many small functions. `edit` changes one constant."""
    lines, last = [], functions - 1
    typed = {"ubi": ("fn work{0}(n: int) -> int {{", "    let a = (n * 7 + {1}) % 1009", "    let b = if a % 2 == 0 {{ a + 3 }} else {{ a * 2 }}", "    let c = a + b * 5", "    c % 1013", "}}"),
             "rs": ("fn work{0}(n: i32) -> i32 {{", "    let a = (n * 7 + {1}) % 1009;", "    let b = if a % 2 == 0 {{ a + 3 }} else {{ a * 2 }};", "    let c = a + b * 5;", "    c % 1013", "}}"),
             "blood": ("fn work{0}(n: i32) -> i32 {{", "    let a = (n * 7 + {1}) % 1009", "    let b = if a % 2 == 0 {{ a + 3 }} else {{ a * 2 }}", "    let c = a + b * 5", "    c % 1013", "}}"),
             "go": ("func work{0}(n int32) int32 {{", "\ta := (n*7 + {1}) % 1009", "\tb := a * 2", "\tif a%2 == 0 {{", "\t\tb = a + 3", "\t}}", "\tc := a + b*5", "\treturn c % 1013", "}}")}[ext]
    lines += {"go": ["package main", 'import "fmt"'], "blood": ["namespace bench"]}.get(ext, [])
    for index in range(functions):
        value = index + (edit if index == functions // 2 else 0)
        lines += [line.format(index, value) for line in typed]
    # Groups keep main small, and each function calls the one before it in its group.
    calls = [f"work{index}" for index in range(functions)]
    groups = [calls[i:i + 20] for i in range(0, functions, 20)]
    end = "" if ext in ("ubi", "blood", "go") else ";"
    let = {"ubi": "var n = n", "rs": "let mut n = n;", "blood": "let n = n + 0", "go": ""}[ext]
    head = {"ubi": "fn group{0}(start: int) -> int {{", "rs": "fn group{0}(start: i32) -> i32 {{", "blood": "fn group{0}(start: i32) -> i32 {{", "go": "func group{0}(start int32) int32 {{"}[ext]
    first = {"ubi": "    var n = start", "rs": "    let mut n = start;", "blood": "    let n: i32 = start", "go": "\tn := start"}[ext]
    for index, group in enumerate(groups):
        lines += [head.format(index), first] + [f"    n = {name}(n){end}" for name in group]
        lines += ["\treturn n" if ext == "go" else "    n", "}"]
    body = [f"    n = group{index}(n){end}" for index in range(len(groups))]
    if ext == "ubi":
        lines += ["export fn main() -> int {", "    var n = 1", *body, "    n", "}"]
    elif ext == "rs":
        lines += ["fn main() {", "    let mut n = 1;", *body, '    println!("{}", n);', "}"]
    elif ext == "go":
        lines += ["func main() {", "\tn := int32(1)", *body, "\tfmt.Println(n)", "}"]
    else:
        lines += ["pub fn main() needs { std.sys.Stdio } fails { std.sys.IoError } {", "    let n: i32 = 1", *body, '    std.sys.Stdio.write_out("${n}\\n")?', "}"]
    return "\n".join(lines) + "\n"


def builds(langs, edits):
    results = {}
    modes = [(lang, mode, command) for lang in langs
             for mode, command in (("release", lang.build), ("development", lang.dev)) if command]
    ubi = next((lang for lang in langs if lang.name == "Ubi native"), None)
    if ubi:
        modes.append((ubi, "check only", ["ubi", "check", "main.ubi"]))
    if not modes:
        return results  # none of the chosen languages has a build step
    for size, functions in (("small", 20), ("large", 2000)):
        results[size] = {"lines": {}}
        answers = {}
        for lang, mode, command in modes:
            name = f"{lang.name}, {mode}"
            folder = stage(lang, f"build-{size}-{mode[:3]}", large(lang.ext, functions, 0))
            results[size]["lines"][lang.ext] = large(lang.ext, functions, 0).count("\n")
            first, _, done = call(command, folder)
            if not done:
                results[size][name] = None
                continue
            times = []
            for edit in range(1, edits + 1):
                write(lang, folder, large(lang.ext, functions, edit))
                seconds, _, done = call(command, folder)
                if done:
                    times.append(seconds)
            row = {"first_ms": round(first * 1000), "edit_ms": round(statistics.median(times) * 1000) if times else None}
            if mode != "check only":
                _, text, done = call(lang.run, folder)
                if done:
                    answers[name] = text.strip().splitlines()[-1]
                artifact = folder / lang.run[0]
                if lang.name != "Ubi JavaScript":
                    row["size_kb"] = round(artifact.stat().st_size / 1024)
            results[size][name] = row
            print(size, name, json.dumps(row), file=sys.stderr, flush=True)
        assert len(set(answers.values())) <= 1, answers
    return results


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--only", choices=["speed", "small", "builds"], action="append")
    parser.add_argument("--runs", type=int, default=7)
    parser.add_argument("--langs", help="comma-separated names, for example: Ubi native,Rust")
    args = parser.parse_args()
    parts = args.only or ["speed", "small", "builds"]
    langs = choose(args.langs) if args.langs else LANGS
    versions = {name: subprocess.run(command, capture_output=True, text=True).stdout.strip().splitlines()[0]
                for name, command in {"Ubi": ["ubi", "--version"], "Rust": ["rustc", "--version"], "Go": ["go", "version"],
                                      "Node": ["node", "--version"], "Blood": ["blood", "--version"]}.items()}
    versions["Rattle"] = Path(os.environ["RATTLE_HOME"], "UPSTREAM_COMMIT").read_text().strip()[:9]
    cpu = re.search(r"model name\s*: (.*)", Path("/proc/cpuinfo").read_text())
    report = {"versions": versions, "cpu": cpu and cpu[1], "system": platform.release(), "runs": args.runs, "limit_s": LIMIT}
    # Fill each toolchain's own library cache before timing a build.
    for lang in langs:
        if lang.build:
            for command in filter(None, (lang.build, lang.dev)):
                call(command, stage(lang, "warm", source(lang, "calls", False)))
    if "speed" in parts:
        report["speed"] = speed(langs, False, args.runs)
    if "small" in parts:
        report["small"] = speed(langs, True, args.runs)
    if "builds" in parts:
        report["builds"] = builds(langs, 5)
    print(json.dumps(report, indent=1))


main()
