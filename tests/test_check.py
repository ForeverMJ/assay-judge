import os
import tempfile
import unittest
from pathlib import Path

import tomllib

from assay.check import check, classify, markdown, summary

PROGRAM = """#!/bin/sh
# greets; any option is an error
case "$1" in -*) echo "greet: bad option $1" >&2; exit 2;; esac
echo hello > "${2:-/dev/null}"
echo hello
"""

TESTS = {
    # never looks at the program's result
    "vacuous": 'greet x || true\nexit 0',
    # only checks that it succeeds
    "status": 'greet x',
    # checks the output
    "stdout": '[ "$(greet x)" = hello ]',
    # only checks that an option is rejected: a crash would do
    "rejects": 'greet -q 2>/dev/null && exit 1; exit 0',
    # checks the exact code and the message
    "message": 'greet -q 2>err; [ $? = 2 ] && grep -q "bad option" err',
    # checks a written file
    "file": 'greet x out >/dev/null && [ "$(cat out)" = hello ]',
    # fails on the real program, so it is not checked further
    "broken": 'exit 1',
}


class CheckTests(unittest.TestCase):
    def test_classification(self):
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            prog = d / "greet"
            prog.write_text(PROGRAM)
            prog.chmod(0o755)
            other = d / "other" / "greet"
            other.parent.mkdir()
            other.write_text(PROGRAM.replace("hello", "hullo"))
            other.chmod(0o755)
            for name, body in TESTS.items():
                (d / f"{name}.sh").write_text(f'#!/bin/sh\nPATH="$1:$PATH"\ncd "$(mktemp -d)"\n{body}\n')
            config = dict(program=str(prog), tests=list(TESTS), repeat=1, python="/usr/bin/python3",
                          run=f"sh {d}/{{test}}.sh {{bin}}", timeout=20, variants={"other": str(other)})
            result = check(config, d / "out", jobs=4, progress=lambda m: None)
            rows = classify(result)
            self.assertEqual(rows["broken"]["baseline"], "fail")
            self.assertTrue(rows["vacuous"]["standins"]["exit 0"])
            self.assertTrue(rows["rejects"]["standins"]["exit 1"])
            self.assertFalse(any(rows["stdout"]["standins"].values()))
            self.assertEqual(rows["status"]["probes"]["stdout"], "ignored")
            self.assertEqual(rows["stdout"]["probes"]["stdout"], "noticed")
            self.assertEqual(rows["rejects"]["probes"]["crash"], "ignored")
            self.assertEqual(rows["message"]["probes"]["crash"], "noticed")
            self.assertEqual(rows["message"]["probes"]["exit-code"], "noticed")
            self.assertEqual(rows["rejects"]["probes"]["stderr"], "ignored")
            self.assertEqual(rows["message"]["probes"]["stderr"], "noticed")
            self.assertEqual(rows["stdout"]["probes"]["crash"], "not exercised")
            self.assertEqual(rows["file"]["probes"]["files"], "noticed")
            self.assertEqual(rows["status"]["probes"]["files"], "not exercised")
            self.assertFalse(rows["stdout"]["variants"]["other"])
            self.assertTrue(rows["status"]["variants"]["other"])
            report = markdown(result)
            self.assertIn("**1 test passes with every stand-in**", report)
            self.assertIn("rejects every stand-in", report)


class QuickstartTests(unittest.TestCase):
    def test_example_finds_what_its_comments_say(self):
        example = Path(__file__).resolve().parent.parent / "examples" / "quickstart"
        config = tomllib.loads((example / "checkup.toml").read_text()) | dict(base=str(example))
        with tempfile.TemporaryDirectory() as d:
            here = os.getcwd()
            os.chdir(d)                     # a relative --out, as in the GitHub Action
            try:
                s = summary(check(config, "out", jobs=4, progress=lambda m: None))
            finally:
                os.chdir(here)
        self.assertEqual(s["vacuous"], ["large-input"])
        self.assertEqual(sorted(s["matched_by_a_standin"]), ["counts-lines", "missing-file"])
        self.assertEqual(s["ignored"]["crash"], ["missing-file"])
        self.assertEqual(s["ignored"]["files"], ["writes-output-file"])
        self.assertEqual(sorted(s["verdict_changes"]), ["counts-repeats", "writes-output-file"])


if __name__ == "__main__":
    unittest.main()
