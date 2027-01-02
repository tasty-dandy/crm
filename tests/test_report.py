"""report.py : ce qu'il garde des journaux de cargo, de Playwright et du reste."""

import importlib.util
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "deploy/tests/report.py"
spec = importlib.util.spec_from_file_location("report", SCRIPT)
report = importlib.util.module_from_spec(spec)
spec.loader.exec_module(report)

RUST = """test lists::one ... FAILED
test lists::two ... FAILED

failures:

---- lists::one stdout ----

thread 'lists::one' panicked at crates/app/tests/api/lists.rs:1:5:
first reason

---- lists::two stdout ----

second reason


failures:
    lists::one
    lists::two

test result: FAILED. 0 passed; 2 failed; finished in 1.00s
"""

BROWSER = """  1) e2e/servers.spec.ts:19:1 › connecting ─────────

    \x1b[31mError: not found\x1b[39m

    attachment #1: screenshot (image/png) ─────────
    test-results/a.png

  1 failed
    e2e/servers.spec.ts:19:1 › connecting ─────────
  160 passed (8.7m)
"""


class Report(unittest.TestCase):
    def test_each_rust_failure_has_its_reason_only(self) -> None:
        found = dict(report.failures(RUST))
        self.assertEqual(list(found), ["lists::one", "lists::two"])
        self.assertIn("first reason", found["lists::one"])
        self.assertEqual(found["lists::two"], "second reason")

    def test_browser_failures_leave_colors_and_pictures(self) -> None:
        written = report.step_report("navigateur", BROWSER)
        self.assertIn("## navigateur : 1 en échec", written)
        self.assertIn("Error: not found", written)
        self.assertNotIn("\x1b", written)
        self.assertNotIn("attachment", written)
        self.assertNotIn("160 passed", written)

    def test_a_title_wider_than_the_screen_is_found(self) -> None:
        title = "e2e/imports.spec.ts:117:3 › a file fills the objects › " + "very long " * 8
        log = f"  1) {title}\n\n    Error: late\n\n{BROWSER.replace('  1)', '  2)')}"
        found = dict(report.failures(log))
        self.assertEqual(len(found), 2)
        self.assertEqual(found[title.strip()], "Error: late")

    def test_other_steps_show_the_end_of_their_log(self) -> None:
        log = "\n".join(f"line {i}" for i in range(200))
        written = report.step_report("clippy", log)
        self.assertIn("line 199", written)
        self.assertNotIn("line 100\n", written)

    def test_what_is_too_long_keeps_both_ends(self) -> None:
        short = report.shorten("a" * 5_000 + "b" * 5_000, 1_000)
        self.assertLess(len(short), 1_100)
        self.assertTrue(short.startswith("a") and short.endswith("b"))


if __name__ == "__main__":
    unittest.main()
