"""issue.py : quand une correction est demandée, et ce qui part vers GitHub."""

import contextlib
import importlib.util
import io
import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[1] / "deploy/tests/issue.py"
spec = importlib.util.spec_from_file_location("issue", SCRIPT)
issue = importlib.util.module_from_spec(spec)
spec.loader.exec_module(issue)

ASKED = {"attempts": 1, "commit": "a", "time": 1_000}


class WhenToAsk(unittest.TestCase):
    def test_the_first_failure_asks(self) -> None:
        self.assertIsNone(issue.why_not({}, "a", False, 0))

    def test_the_same_commit_asks_once(self) -> None:
        self.assertIn("ce commit", issue.why_not(ASKED, "a", False, 9_999))

    def test_a_correction_under_way_is_waited_for(self) -> None:
        self.assertIn("en cours", issue.why_not(ASKED, "b", False, 1_100))
        self.assertIsNone(issue.why_not(ASKED, "b", False, 1_000 + issue.PATIENCE))

    def test_a_correction_that_was_not_enough_has_a_second_one_only(self) -> None:
        self.assertIsNone(issue.why_not(ASKED, "b", True, 1_100))
        self.assertIn("à la main", issue.why_not({**ASKED, "attempts": 2}, "c", True, 9_999))


class Telling(unittest.TestCase):
    def tell(self, token, act, answer=None):
        said = io.StringIO()
        with (
            mock.patch.dict(os.environ, {"ISSUE_TOKEN": token}, clear=True),
            mock.patch.object(issue.urllib.request, "urlopen") as call,
            contextlib.redirect_stdout(said),
        ):
            call.return_value.__enter__.side_effect = lambda: io.BytesIO(json.dumps(answer).encode())
            return act(), [made.args[0] for made in call.call_args_list], said.getvalue()

    def test_nothing_leaves_without_a_token(self) -> None:
        for token in ("", "[[CRM_TESTS_GITHUB_TOKEN]]"):
            found, requests, _ = self.tell(token, lambda: issue.open_issue("t", "rapport"))
            self.assertIsNone(found)
            self.assertEqual(requests, [])

    def test_the_issue_has_its_label_and_the_token_stays_unsaid(self) -> None:
        answer = {"number": 7, "html_url": "https://github.com/x/issues/7"}
        found, [request], said = self.tell("secret", lambda: issue.open_issue("t", "rapport"), answer)
        self.assertEqual(found, 7)
        self.assertEqual(
            json.loads(request.data),
            {"title": "t", "body": "rapport", "labels": ["tests-en-echec"]},
        )
        self.assertNotIn("secret", said)

    def test_a_report_opens_one_issue_that_a_success_closes(self) -> None:
        answer = {"number": 7, "html_url": "https://github.com/x/issues/7"}
        with tempfile.TemporaryDirectory() as folder:
            state, path = Path(folder, "state.json"), Path(folder, "report.md")
            path.write_text("rapport")
            with (
                mock.patch.object(issue, "STATE", state),
                mock.patch.object(issue, "git", return_value="abc"),
            ):
                ask = lambda: issue.main("rapport", str(path))  # noqa: E731
                self.assertEqual(len(self.tell("secret", ask, answer)[1]), 1)
                self.assertEqual(self.tell("secret", ask, answer)[1], [])
                self.assertEqual(json.loads(state.read_text())["issues"], [7])
                _, [closing], _ = self.tell("secret", lambda: issue.main("vert"), {})
                self.assertEqual(closing.get_method(), "PATCH")
                self.assertTrue(closing.full_url.endswith("/issues/7"))
                self.assertFalse(state.exists())


if __name__ == "__main__":
    unittest.main()
