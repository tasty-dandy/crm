"""fire.py : quand une correction est demandée, et ce qui part."""

import contextlib
import importlib.util
import io
import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[1] / "deploy/tests/fire.py"
spec = importlib.util.spec_from_file_location("fire", SCRIPT)
fire = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fire)

ASKED = {"attempts": 1, "commit": "a", "time": 1_000}
ACCESS = {"CLAUDE_FIRE_URL": "https://api.anthropic.com/v1/x/fire", "CLAUDE_FIRE_TOKEN": "secret"}


class WhenToAsk(unittest.TestCase):
    def test_the_first_failure_asks(self) -> None:
        self.assertIsNone(fire.why_not({}, "a", False, 0))

    def test_the_same_commit_asks_once(self) -> None:
        self.assertIn("ce commit", fire.why_not(ASKED, "a", False, 9_999))

    def test_a_correction_under_way_is_waited_for(self) -> None:
        self.assertIn("en cours", fire.why_not(ASKED, "b", False, 1_100))
        self.assertIsNone(fire.why_not(ASKED, "b", False, 1_000 + fire.PATIENCE))

    def test_a_correction_that_was_not_enough_has_a_second_one_only(self) -> None:
        self.assertIsNone(fire.why_not(ASKED, "b", True, 1_100))
        self.assertIn("à la main", fire.why_not({**ASKED, "attempts": 2}, "c", True, 9_999))


class Sending(unittest.TestCase):
    def send(self, access, answer=None):
        said = io.StringIO()
        with (
            mock.patch.dict(os.environ, access, clear=True),
            mock.patch.object(fire.urllib.request, "urlopen") as call,
            contextlib.redirect_stdout(said),
        ):
            call.return_value.__enter__.return_value = io.BytesIO(json.dumps(answer).encode())
            return fire.send("rapport"), call, said.getvalue()

    def test_nothing_leaves_without_access(self) -> None:
        for access in ({}, {**ACCESS, "CLAUDE_FIRE_TOKEN": "[[CRM_TESTS_FIRE_TOKEN]]"},
                       {**ACCESS, "CLAUDE_FIRE_URL": "https://example.org/fire"}):
            found, call, _ = self.send(access)
            self.assertIsNone(found)
            call.assert_not_called()

    def test_the_report_leaves_and_the_token_stays_unsaid(self) -> None:
        found, call, said = self.send(ACCESS, {"claude_code_session_url": "https://claude.ai/s"})
        request = call.call_args.args[0]
        self.assertEqual(found, "https://claude.ai/s")
        self.assertEqual(json.loads(request.data), {"text": "rapport"})
        self.assertEqual(request.get_header("Authorization"), "Bearer secret")
        self.assertNotIn("secret", said)

    def test_a_report_is_counted_and_a_success_forgets(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            state, path = Path(folder, "state.json"), Path(folder, "report.md")
            path.write_text("rapport")
            with (
                mock.patch.object(fire, "STATE", state),
                mock.patch.object(fire, "git", return_value="abc"),
                mock.patch.object(fire, "send", return_value="https://claude.ai/s") as send,
                contextlib.redirect_stdout(io.StringIO()),
            ):
                fire.main("rapport", str(path))
                fire.main("rapport", str(path))
                self.assertEqual(send.call_count, 1)
                self.assertEqual(json.loads(state.read_text())["attempts"], 1)
                fire.main("vert")
                self.assertFalse(state.exists())


if __name__ == "__main__":
    unittest.main()
