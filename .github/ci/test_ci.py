"""The scripts of the pipeline, each in a temporary folder with small stand-ins for what it calls.

Run from the root: python3 -I .github/ci/test_ci.py. It builds nothing.
"""
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CI = ROOT / ".github/ci"
# Nothing of this machine: no pair of a compiler, no settings of git. Git takes a submodule from a folder only if asked.
ENV = {name: value for name, value in os.environ.items() if not name.startswith(("BLOOD_", "GIT_"))} | {
    "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_CONFIG_SYSTEM": "/dev/null",
    "GIT_CONFIG_COUNT": "3", "GIT_CONFIG_KEY_0": "protocol.file.allow", "GIT_CONFIG_VALUE_0": "always",
    "GIT_CONFIG_KEY_1": "user.name", "GIT_CONFIG_VALUE_1": "test", "GIT_CONFIG_KEY_2": "user.email", "GIT_CONFIG_VALUE_2": "test@localhost",
}


class Case(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)
        self.repo = self.root / "repo"
        self.repo.mkdir()
        self.env = ENV | {"PATH": f"{self.root / 'path'}:{ENV['PATH']}", "HOME": str(self.root / "home"), "LOG": str(self.root / "log")}

    def file(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        path.chmod(0o755)

    def run_in(self, folder, *command, **more):
        return subprocess.run(command, cwd=folder, env=self.env, capture_output=True, text=True, **more)

    def git(self, folder, *words):
        ran = self.run_in(folder, "git", *words)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        return ran.stdout.strip()

    def commit(self, folder):
        self.git(folder, "init", "-q", "-b", "main")
        self.git(folder, "add", "-A")
        self.git(folder, "commit", "-qm", "test")


class Jobs(Case):
    def jobs(self, ports="lru\nweb\n", parts="kinds 0/8\nwasm\n"):
        self.file("path/just", f"#!/bin/sh\n[ \"$*\" = ports ] && printf '{ports}'\n")
        self.file("repo/omc/bin/verify", f"#!/bin/sh\n[ \"$*\" = --list ] && printf '{parts}'\n")
        return self.run_in(self.repo, "python3", "-I", CI / "jobs.py")

    def test_jobs_of_this_repository(self):
        ran = self.run_in(ROOT, "python3", "-I", CI / "jobs.py")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(len(ran.stdout.splitlines()), 1)
        jobs = json.loads(ran.stdout)
        parts = self.run_in(ROOT, "omc/bin/verify", "--list").stdout.splitlines()
        ports = self.run_in(ROOT, "just", "ports").stdout.splitlines()
        imports = [path.name for path in ROOT.glob("tests/imports/*") if path.is_dir()]
        self.assertTrue(parts and ports)
        want = [("check", "just check")]
        want += [(f"verify: {part}", f"omc/bin/verify --part {part}") for part in parts]
        want += [(f"crate: {name}", f"just port {name}") for name in ports]
        want += [(f"crate: {name}", f"just import {name}") for name in imports]
        self.assertEqual(sorted((job["name"], job["command"]) for job in jobs), sorted(want))
        self.assertEqual({tuple(job) for job in jobs}, {("name", "command")})
        self.assertEqual(len({job["name"] for job in jobs}), len(jobs))
        # A matrix has no more.
        self.assertLess(len(jobs), 256)

    def test_no_crates_is_an_error(self):
        ran = self.jobs(ports="")
        self.assertEqual((ran.returncode, ran.stdout), (1, ""))
        self.assertIn("`just ports` lists nothing", ran.stderr)

    def test_no_parts_is_an_error(self):
        ran = self.jobs(parts="")
        self.assertEqual((ran.returncode, ran.stdout), (1, ""))
        self.assertIn("`omc/bin/verify --list` lists nothing", ran.stderr)

    def test_imported_crates_have_jobs(self):
        self.file("repo/tests/imports/jiff/package.blood", "")
        self.file("repo/tests/imports/README.md", "")
        ran = self.jobs()
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertEqual(json.loads(ran.stdout)[-1], {"name": "crate: jiff", "command": "just import jiff"})
        self.file("repo/tests/imports/lru/package.blood", "")
        ran = self.jobs()
        self.assertEqual((ran.returncode, ran.stdout), (1, ""))
        self.assertIn("`lru`", ran.stderr)

    def test_other_names_are_refused(self):
        for name in ["a b", "a;b", "$(a)", "ä"]:
            with self.subTest(name):
                ran = self.jobs(ports=f"lru\n{name}\n")
                self.assertEqual((ran.returncode, ran.stdout), (1, ""))
                self.assertIn(f"`{name}`", ran.stderr)
        self.file("repo/tests/imports/a b/package.blood", "")
        self.assertIn("`a b`", self.jobs().stderr)


class Run(Case):
    def setUp(self):
        super().setUp()
        self.file("fork/a", "a\n")
        self.commit(self.root / "fork")
        self.file("repo/ratchet.tests", "one\n")
        self.file("repo/.gitignore", "logs/\n")
        self.git(self.repo, "init", "-q")
        self.git(self.repo, "submodule", "--quiet", "add", self.root / "fork", "blood-fork")
        self.commit(self.repo)

    def ran(self, text):
        self.file("command", "#!/usr/bin/env bash\n" + text)
        return self.run_in(self.repo, CI / "run.sh", f"{self.root / 'command'} more words")

    def test_unchanged_tree(self):
        ran = self.ran('echo "$# $*"')
        self.assertEqual((ran.returncode, ran.stdout), (0, "2 more words\n"), ran.stderr)

    def test_changed_tree_is_refused(self):
        ran = self.ran("echo two >> ratchet.tests")
        self.assertEqual(ran.returncode, 1)
        self.assertIn(" M ratchet.tests", ran.stdout)
        self.assertIn("\n+two\n", ran.stdout)

    def test_new_file_is_refused(self):
        ran = self.ran("echo > new.tests")
        self.assertEqual(ran.returncode, 1)
        self.assertIn("?? new.tests", ran.stdout)

    def test_submodule_and_ignored_files_do_not_count(self):
        ran = self.ran("mkdir logs; echo > logs/a; echo b >> blood-fork/a; echo > blood-fork/b; git -C blood-fork commit -qam b")
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)

    def test_failed_command_keeps_its_exit(self):
        ran = self.ran("echo two >> ratchet.tests; exit 7")
        self.assertEqual(ran.returncode, 7)
        self.assertEqual(ran.stdout.splitlines()[-1], f"To repeat it: {self.root / 'command'} more words")


class Compiler(Case):
    """`compiler.sh` with a fork whose installer and whose `just blood` are stand-ins."""

    def setUp(self):
        super().setUp()
        self.file("fork/tools/install/install.sh", 'echo "install $*" >> "$LOG"\n')
        self.commit(self.root / "fork")
        self.file("repo/omc/bin/blood.sh", (ROOT / "omc/bin/blood.sh").read_text())
        self.git(self.repo, "init", "-q")
        self.git(self.repo, "submodule", "--quiet", "add", f"file://{self.root / 'fork'}", "blood-fork")
        self.commit(self.repo)
        self.made = self.root / "clone/logs/compiler.tar.zst"

    def compiler(self, just):
        """Runs it in a fresh clone, as on GitHub."""
        self.file("path/just", '#!/bin/sh\necho "just $*" >> "$LOG"\n' + just)
        self.git(self.root, "clone", "-q", self.repo, "clone")
        return self.run_in(self.root / "clone", CI / "compiler.sh")

    def test_pair_is_packed(self):
        ran = self.compiler("""
printf '#!/bin/sh\\necho "the compiler: $*"\\n' > "$BLOOD_COMPILER"; chmod +x "$BLOOD_COMPILER"
mkdir "$BLOOD_STD_STORE"; echo > "$BLOOD_STD_STORE/sysroot.k2"; touch -d 2026-01-01T00:00:00.123456789Z "$BLOOD_STD_STORE/sysroot.k2"
""")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("the compiler: --version", ran.stdout)
        version = re.search(r"install\.sh --version (\S+)", (ROOT / "omc/bin/blood.sh").read_text())[1]
        self.assertEqual((self.root / "log").read_text(), f"install --version {version}\njust blood\n")
        self.assertEqual([path.name for path in self.made.parent.glob("compiler*")], [self.made.name])
        out = self.root / "out"
        out.mkdir()
        self.assertEqual(self.run_in(out, "tar", "--zstd", "-xf", self.made).returncode, 0)
        self.assertTrue(os.access(out / "blood-ci", os.X_OK))
        self.assertEqual((out / "std-ci/sysroot.k2").stat().st_mtime_ns % 10**9, 123456789)

    def test_half_a_pair_is_not_packed(self):
        for just in ['echo > "$BLOOD_COMPILER"; exit 1', 'echo "exit 0" > "$BLOOD_COMPILER"; chmod +x "$BLOOD_COMPILER"']:
            with self.subTest(just):
                self.assertNotEqual(self.compiler(just).returncode, 0)
                self.assertFalse(self.made.exists())
                shutil.rmtree(self.root / "clone")

    def test_commit_that_nobody_has_pushed(self):
        self.git(self.repo / "blood-fork", "commit", "-q", "--allow-empty", "-m", "here only")
        commit = self.git(self.repo / "blood-fork", "rev-parse", "HEAD")
        self.git(self.repo, "commit", "-qam", "fork")
        ran = self.compiler("exit 1")
        self.assertEqual(ran.returncode, 1)
        self.assertIn(f"blood-fork is at {commit}, which is not on GitHub. Push it to blood-rustc first.", ran.stderr)
        self.assertFalse((self.root / "log").exists())

    def test_another_failure_to_fetch_is_not_called_that(self):
        (self.root / "fork").rename(self.root / "gone")
        ran = self.compiler("exit 1")
        self.assertNotEqual(ran.returncode, 0)
        self.assertNotIn("not on GitHub", ran.stderr)


class AllGreen(Case):
    def green(self, needs):
        return self.run_in(self.root, "python3", "-I", CI / "all-green.py", input=json.dumps(needs))

    def test_all_green(self):
        good = {"list": {"result": "success", "outputs": {"jobs": "[]"}}, "run": {"result": "success", "outputs": {}}}
        ran = self.green(good)
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        for result in ["failure", "cancelled", "skipped", "", "other"]:
            with self.subTest(result):
                ran = self.green(good | {"run": {"result": result}})
                self.assertEqual((ran.returncode, ran.stdout), (1, f"run: {result}\n"))
        ran = self.green(good | {"run": {}})
        self.assertEqual((ran.returncode, ran.stdout), (1, "run: no result\n"))
        ran = self.green({})
        self.assertEqual((ran.returncode, ran.stdout), (1, "no job has run\n"))


class Workflow(unittest.TestCase):
    def test_workflow_is_safe(self):
        files = [path for folder in ["workflows", "actions"] for path in (ROOT / ".github" / folder).rglob("*.y*ml")]
        names = {path.relative_to(ROOT / ".github").as_posix() for path in files}
        self.assertLessEqual({"workflows/pull-request.yml", "actions/setup/action.yml"}, names)
        for path in files:
            with self.subTest(path.name):
                text = path.read_text()
                for used in re.findall(r"\buses:\s*(\S+)", text):
                    if not used.startswith("./"):
                        self.assertRegex(used, r"^[\w./-]+@[0-9a-f]{40}$")
                self.assertNotIn("pull_request_target", text)
                self.assertNotIn("continue-on-error", text)

    def test_all_green_needs_every_job(self):
        text = (ROOT / ".github/workflows/pull-request.yml").read_text()
        jobs = re.findall(r"^  ([\w-]+):$", text.split("\njobs:\n")[1], re.M)
        last = text.split("\n  all-green:\n")[1]
        self.assertIn("    name: all green\n", last)
        self.assertIn("    if: always()\n", last)
        needs = re.search(r"^    needs: \[(.*)\]$", last, re.M)[1].split(", ")
        self.assertEqual(sorted([*needs, "all-green"]), sorted(jobs))
        self.assertEqual(text.count("actions/checkout@"), text.count("persist-credentials: false"))


if __name__ == "__main__":
    unittest.main()
