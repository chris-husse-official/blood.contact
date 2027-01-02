#!/usr/bin/env python3
"""Whether a change of the driver or of the renderer changes anything that they make: for work on their structure.

  tools/same.py record   what they make now, from every bridge crate, every source that the driver's tests compile, and every
                         example in rust/missing, into .cache/same/want. Some minutes, once. What a run that stopped
                         has recorded stays: remove .cache/same to begin again
  tools/same.py driver   builds the driver and compares: wrappers, views, and every word of every refusal. Seconds
  tools/same.py blood    builds the renderer and compares the Blood source of every view. Seconds

Byte for byte. What differs is shown, and both versions stay. Worktrees can share one record: SAME_RECORD names its directory.
"""
import concurrent.futures as futures
import functools, os, shutil, subprocess, sys, tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HOME = ROOT / ".cache/same"
RECORD = Path(os.environ.get("SAME_RECORD", HOME))
DRIVER = ROOT / "target/release/blood-rustc"
WORKERS = int(os.environ.get("SAME_JOBS", "6"))


def run(*command, **more):
    return subprocess.run([str(c) for c in command], capture_output=True, text=True, **more)


def need(done, what):
    if done.returncode:
        sys.exit(f"{what} failed:\n{done.stdout[-3000:]}{done.stderr[-6000:]}")


def build_driver():
    need(run("cargo", "build", "--release", "--quiet", "-p", "blood-rustc", cwd=ROOT), "the build of the driver")


@functools.cache
def library_path():
    """Where the driver finds its library of rustc, as `cargo-blood` tells it."""
    found = run("rustc", "--print", "sysroot", cwd=ROOT)
    need(found, "rustc --print sysroot")
    more = os.environ.get("LD_LIBRARY_PATH")
    return {"LD_LIBRARY_PATH": f"{found.stdout.strip()}/lib" + (f":{more}" if more else "")}


def build_renderer():
    """With the compiler in BLOOD_COMPILER, which is not the one of the change: it only has to compile it."""
    compiler = os.environ.get("BLOOD_COMPILER") or sys.exit("same: BLOOD_COMPILER and BLOOD_STD_STORE have to name a pair")
    out = HOME / "render"
    need(run(compiler, "build", "--dev", "render_views.main", "-o", out, "--db", HOME / "render-db", cwd=ROOT / "blood-fork"),
         "the build of the renderer")
    return out


def crates():
    for manifest in sorted(ROOT.glob("*/bridge/Cargo.toml")):
        yield manifest.parent.parent.name, manifest.parent, [], manifest.parent / "target"
    for manifest in sorted((ROOT / "conformance").glob("*/Cargo.toml")):
        if "blood::" in "".join(f.read_text() for f in manifest.parent.rglob("*.rs")) and manifest.parent.name != "target":
            name = tomllib.loads(manifest.read_text())["package"]["name"]
            yield "c-" + name, ROOT / "conformance", ["-p", name], ROOT / "conformance/target/bridges" / name


def describe(out: Path, args: list, here: str):
    """One run of the driver up to where it would build. All that it says and writes, without the paths of this run."""
    made = out.with_suffix(".made")
    shutil.rmtree(made, ignore_errors=True)
    made.mkdir(parents=True)
    done = run(DRIVER, *(a.replace("<out>", str(made)) for a in args), cwd=here, env=os.environ | {"BLOOD_DUMP": f"only:{made}"} | library_path() | cargo_env(here))
    text = [f"exit {done.returncode}\n", done.stderr.replace(str(made), "<out>")]
    for file in sorted(made.iterdir()):
        text.append(f"\n==== {file.name.split('.', 1)[1]}\n{file.read_text()}")
    out.write_text("".join(text))
    shutil.rmtree(made)


def cargo_env(here):
    return {"CARGO_MANIFEST_DIR": here}


def jobs(corpus: Path):
    for file in sorted((corpus / "crates").glob("*.args")):
        here, _, *args = file.read_text().split("\n")
        yield "crate-" + file.stem, ["rustc", *args], here
    sources = corpus / "sources"
    for file in sorted(f for f in sources.iterdir() if f.suffix == ".rs"):
        krate, options = (sources / f"{file.stem}.how").read_text().split("\n")
        options = [o for o in options.split("\x1f") if o]
        edition = [] if any(o.startswith("--edition") for o in options) else ["--edition=2024"]
        yield "source-" + file.stem, ["rustc", *edition, "--crate-type=staticlib", "--cfg", 'blood_driver="test"', "--crate-name",
                                      krate, "--out-dir", "<out>", *options, file.name], str(sources)


def drive(out: Path):
    # A refusal is a result, and so is a crash. A driver that does not start would give the same error every time.
    need(run(DRIVER, "--digest", __file__, env=os.environ | library_path()), "the start of the driver")
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    with futures.ThreadPoolExecutor(WORKERS) as pool:
        list(pool.map(lambda job: describe(out / job[0], job[1], job[2]), jobs(RECORD / "corpus")))


def render(out: Path, renderer: Path):
    """Renders the views of `want`, so that the two sides can change at the same time."""
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    views = []
    for file in sorted((RECORD / "want/driver").iterdir()):
        _, found, view = file.read_text().partition("\n==== view.json\n")
        if found:
            path = out / f"{file.name}.view"
            path.write_text(view.partition("\n==== ")[0])
            views.append(path)
    need(run(renderer, *views), "the renderer")
    for path in views:
        path.unlink()


def compare(kind: str):
    want, got = RECORD / "want" / kind, HOME / "got" / kind
    names = sorted({f.name for f in want.iterdir()} | {f.name for f in got.iterdir()})
    read = lambda f: f.read_text() if f.exists() else None
    wrong = [n for n in names if read(want / n) != read(got / n)]
    for name in wrong[:5]:
        print("\n".join(run("diff", "-u", want / name, got / name).stdout.split("\n")[:30]))
    print(f"same: {len(names) - len(wrong)} of {len(names)} are the same ({kind})" + (f"; not {', '.join(wrong[:20])}" if wrong else ""))
    return not wrong


def record():
    corpus = HOME / "corpus"
    (corpus / "crates").mkdir(parents=True, exist_ok=True)
    build_driver()
    if not (corpus / "sources").exists():
        raw = HOME / "raw"
        shutil.rmtree(raw, ignore_errors=True)
        raw.mkdir()
        need(run("cargo", "test", "--release", "-p", "blood-rustc", cwd=ROOT, env=os.environ | {"BLOOD_RECORD": str(raw)}), "the driver's tests")
        for file in list(raw.iterdir()):
            krate, options, source = file.read_text().split("\n", 2)
            file.with_suffix(".rs").write_text(source)
            file.with_suffix(".how").write_text(f"{krate}\n{options}")
            file.unlink()
        raw.rename(corpus / "sources")

    def crate(job):
        name, directory, select, target = job
        if (corpus / "crates" / f"{name}.args").exists():
            return
        dump = HOME / "dump" / name
        shutil.rmtree(dump, ignore_errors=True)
        dump.mkdir(parents=True)
        # The directory that `just` uses: the dependencies are built there, and the recorded arguments say where.
        env = os.environ | {"BLOOD_DUMP": str(dump), "CARGO_TARGET_DIR": str(target)}
        need(run(ROOT / "target/release/cargo-blood", "blood", "build", *select, "--out", HOME / "out" / name, cwd=directory, env=env), name)
        args, = dump.glob("*.args")
        shutil.copy(args, corpus / "crates" / f"{name}.args")
        shutil.rmtree(HOME / "out" / name)
        print(f"recorded {name}", flush=True)

    with futures.ThreadPoolExecutor(3) as pool:
        list(pool.map(crate, crates()))
    drive(HOME / "want/driver")
    render(HOME / "want/blood", build_renderer())
    for kind in ["driver", "blood"]:
        print(f"{kind}: {len(list((HOME / 'want' / kind).iterdir()))} files")


def main():
    match sys.argv[1:]:
        case ["record"]:
            record()
        case ["driver"]:
            build_driver()
            drive(HOME / "got/driver")
            sys.exit(not compare("driver"))
        case ["blood"]:
            render(HOME / "got/blood", build_renderer())
            sys.exit(not compare("blood"))
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main()
