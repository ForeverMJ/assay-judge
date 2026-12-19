import shutil
import sys
import tempfile
import unittest
from pathlib import Path

from assay import python
from assay.mutate import generate, tokenize
from assay.report import markdown, summarize
from assay.run import JudgeError, audit, execute

C = """#include <stdio.h>
int clamp(int x) { if (x < 10) { return x; } return 10; }
int unseen(int x) { return x + 7; }
int main(void) { printf("%d %d\\n", clamp(3), clamp(99)); return unseen(0) == 12345; }
"""


class Mutation(unittest.TestCase):
    def changes(self, text):
        return {m.apply(text) for m in generate(text)}

    def test_leaves_comments_strings_and_attributes_alone(self):
        text = '#[repr(align(4))] /* 1 /* 2 */ < */ fn f() { g("a<b 1"); } // 3 == 4\nconst R: &str = r#"5 " 6"#;'
        for out in self.changes(text):
            for kept in ("#[repr(align(4))]", "/* 1 /* 2 */ < */", "// 3 == 4", 'r#"5 " 6"#'):
                self.assertIn(kept, out)

    def test_lifetime_is_not_a_char(self):
        self.assertEqual([t.kind for t in tokenize("'a 'x' b'\\n'")], ["life", "char", "char"])

    def test_deref_and_reference_are_not_binary(self):
        self.assertEqual([m.operator for m in generate("fn f() { g(*p, &q) }")], [])

    def test_boundary_constant_and_deletion(self):
        out = self.changes("fn f() { if a < 4 { *p = b; } }")
        for want in ("a <= 4", "a < 5", "a < 3", "!(a < 4)", "{  }"):
            self.assertTrue(any(want in o for o in out), want)

    def test_function_attribution(self):
        ms = generate("fn a() { x + 1 } fn b() { y - 1 }")
        self.assertEqual({m.function for m in ms}, {"a", "b"})


class PythonMutation(unittest.TestCase):
    def changes(self, text):
        out = [m.apply(text) for m in python.generate(text)]
        for o in out:
            compile(o, "m", "exec")
        return out

    def test_operators_keep_surrounding_brackets(self):
        out = self.changes("def f(a, b):\n    return (a + 1) * (b - 2) if (a) < (b) else 0\n")
        for want in ("(a - 1) * (b - 2)", "(a + 1) + (b - 2)", "(a) <= (b)", "(not ((a) < (b)))", "b - 3"):
            self.assertTrue(any(want in o for o in out), want)

    def test_leaves_strings_and_comments_alone(self):
        text = 'x = "a < 1"  # b == 2\ny = f"{x + 1}"\n'
        self.assertTrue(all('"a < 1"  # b == 2' in o or o.startswith("pass") for o in self.changes(text)))
        self.assertTrue(all('f"{x + 1}"' in o or o.endswith("pass\n") for o in self.changes(text)))

    def test_positions_after_non_ascii_text(self):
        self.assertIn('s = "判题器"; n = 2 - 3\n', self.changes('s = "判题器"; n = 2 + 3\n'))

    def test_deletion_and_attribution(self):
        text = "async def go(q):\n    q.count += 1\n    await q.put(1)\n"
        self.assertEqual({m.function for m in python.generate(text)}, {"go"})
        self.assertIn("async def go(q):\n    q.count += 1\n    pass\n", self.changes(text))

    def test_normalized_code_ignores_layout_only(self):
        self.assertEqual(python.normalize("a = 1\nb = 2"), python.normalize("a = 1\n\n# c\nb = 2"))
        self.assertNotEqual(python.normalize("a = 1"), python.normalize("a = True"))


@unittest.skipUnless(shutil.which("gcc"), "gcc required")
class EndToEnd(unittest.TestCase):
    def run_audit(self, expected):
        d = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, d)
        (d / "t.c").write_text(C)
        (d / "judge.sh").write_text(f'test "$("$1")" = "{expected}"')
        return audit(dict(source=str(d / "t.c"), build="gcc -O0 -w {source} -o {output}",
                          function_pattern=r"\bint\s+(\w+)\(",
                          judge=[dict(name="output", command=f"sh {d}/judge.sh {{output}}", timeout=5)]),
                     d / "out", jobs=4, progress=lambda m: None)

    def test_finds_the_function_the_judge_never_looks_at(self):
        s = summarize(self.run_audit("3 10"))
        self.assertEqual(s["functions"]["unseen"][0], 0)
        self.assertGreater(s["functions"]["clamp"][0], 0)
        self.assertIn("`unseen`", markdown(self.run_audit("3 10")))

    def test_retests_only_survivors(self):
        first = self.run_audit("3 10")
        d = Path(first["source"]).parent
        again = audit(dict(source=first["source"], build="gcc -O0 -w {source} -o {output}",
                           function_pattern=r"\bint\s+(\w+)\(",
                           judge=[dict(name="exit", command="{output}", timeout=5)]),
                      d / "again", survivors=d / "out", progress=lambda m: None)
        self.assertEqual({r["id"] for r in again["records"]}, {r["id"] for r in summarize(first)["survived"]})

    def test_survivor_that_does_not_rebuild_the_same_is_not_reported(self):
        d = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, d)
        (d / "t.c").write_text(C)
        (d / "judge.sh").write_text('test "$("$1")" = "3 10"')
        # the first build of each changed source carries stray bytes, as a stale build would
        (d / "build.sh").write_text(f'''gcc -O0 -w "$1" -o "$2" || exit 1
cmp -s "$1" {d}/t.c && exit 0
key={d}/seen-$(sha256sum "$1" | cut -c1-16)
[ -e "$key" ] || {{ touch "$key"; printf x >> "$2"; }}''')
        result = audit(dict(source=str(d / "t.c"), build=f"sh {d}/build.sh {{source}} {{output}}",
                            function_pattern=r"\bint\s+(\w+)\(",
                            judge=[dict(name="output", command=f"sh {d}/judge.sh {{output}}", timeout=5)]),
                       d / "out", jobs=4, progress=lambda m: None)
        statuses = {r["status"] for r in result["records"]}
        self.assertNotIn("survived", statuses)
        self.assertIn("unstable", statuses)
        self.assertEqual(summarize(result)["survived"], [])

    def test_runaway_memory_fails_only_its_own_command(self):
        code, log, _ = execute(f'{sys.executable} -c "x = bytearray(6 << 30)"', 30)
        self.assertEqual(code, 1)
        self.assertIn("MemoryError", log)

    def test_aborts_when_the_judge_rejects_the_original(self):
        with self.assertRaises(JudgeError):
            self.run_audit("wrong")



class SkipTests(unittest.TestCase):
    def test_cfg_test_module_is_not_mutated(self):
        from assay.mutate import generate
        src = "fn f(a: i32) -> i32 { a + 1 }\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert_eq!(super::f(1), 2); }\n}\n"
        lines = {m.line for m in generate(src)}
        self.assertTrue(lines)
        self.assertEqual(lines, {1})

if __name__ == "__main__":
    unittest.main()
