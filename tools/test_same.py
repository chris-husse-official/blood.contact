"""How tools/same.py starts the driver, with scripts in its place.

Run: python3 -I tools/test_same.py. It builds nothing.
"""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import same  # noqa: E402


class Driver(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        same.library_path.cache_clear()
        self.dir = Path(directory.name)
        sources = self.dir / "corpus/sources"
        (self.dir / "corpus/crates").mkdir(parents=True)
        sources.mkdir()
        (sources / "one.rs").write_text("")
        (sources / "one.how").write_text("one\n")

    def drive(self, script):
        """What is recorded of one source with this script as the driver."""
        driver = self.dir / "driver"
        driver.write_text(f"#!/bin/sh\n{script}\n")
        driver.chmod(0o755)
        with mock.patch.multiple(same, DRIVER=driver, RECORD=self.dir):
            same.drive(self.dir / "out")
        return (self.dir / "out/source-one").read_text()

    def test_it_finds_the_library_of_rustc(self):
        sysroot = subprocess.run(["rustc", "--print", "sysroot"], cwd=same.ROOT, capture_output=True, text=True, check=True).stdout.strip()
        with mock.patch.dict("os.environ", LD_LIBRARY_PATH="/more"):
            self.assertIn(f"path {sysroot}/lib:/more\n", self.drive('echo "path $LD_LIBRARY_PATH" >&2'))

    def test_a_refusal_is_a_result(self):
        self.assertEqual(self.drive('[ "$1" = --digest ] && exit 0; echo "error: no" >&2; exit 1'), "exit 1\nerror: no\n")

    def test_a_driver_that_does_not_start_is_an_error(self):
        with self.assertRaisesRegex(SystemExit, "(?s)start of the driver failed.*librustc_driver.so"):
            self.drive('echo "error while loading shared libraries: librustc_driver.so" >&2; exit 127')


if __name__ == "__main__":
    unittest.main()
