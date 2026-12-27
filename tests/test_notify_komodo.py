"""notify_komodo.py : adresses refusées, et réponses d'un faux Komodo."""

import contextlib
import hashlib
import hmac
import http.server
import importlib.util
import io
import os
import threading
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[1] / ".github/scripts/notify_komodo.py"
spec = importlib.util.spec_from_file_location("notify_komodo", SCRIPT)
notify = importlib.util.module_from_spec(spec)
spec.loader.exec_module(notify)


class FakeKomodo(http.server.BaseHTTPRequestHandler):
    status = 200
    received: list = []

    def do_POST(self) -> None:
        body = self.rfile.read(int(self.headers["content-length"]))
        self.received.append((self.path, body, self.headers["x-hub-signature-256"]))
        self.send_response(self.status)
        self.send_header("location", "/ailleurs")
        self.end_headers()

    def log_message(self, *args) -> None:
        pass


class NotifyKomodo(unittest.TestCase):
    def run_main(self, url: str) -> tuple[int, str]:
        env = {
            "GITHUB_REF": "refs/heads/dev",
            "GITHUB_REPOSITORY": "tasty-dandy/crm",
            "KOMODO_URL": url,
            "KOMODO_DEV_WEBHOOK_SECRET": "essai",
            "no_proxy": "127.0.0.1",
        }
        out = io.StringIO()
        with mock.patch.dict(os.environ, env), contextlib.redirect_stdout(out):
            return notify.main(), out.getvalue()

    def against(self, status: int) -> tuple[int, str]:
        FakeKomodo.status = status
        FakeKomodo.received = []
        server = http.server.HTTPServer(("127.0.0.1", 0), FakeKomodo)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            # Le faux Komodo n'a pas de certificat : seul ce contrôle est écarté.
            with mock.patch.object(notify, "site_address", side_effect=lambda url: url):
                return self.run_main(f"http://127.0.0.1:{server.server_port}")
        finally:
            server.shutdown()
            server.server_close()

    def test_bad_addresses_are_explained_without_being_shown(self) -> None:
        for url in ["http://komodo.exemple.fr", "komodo.exemple.fr", "https://", "https://komodo exemple.fr"]:
            with self.subTest(url):
                code, out = self.run_main(url)
                self.assertEqual(code, 1)
                self.assertIn("KOMODO_URL", out)
                self.assertNotIn("exemple", out)

    def test_only_the_site_is_kept(self) -> None:
        site = "https://komodo.exemple.fr"
        for end in ["", "/", "/stacks/1#Webhooks", "/listener/github/stack/6b31/deploy", "?x=1"]:
            with self.subTest(end):
                self.assertEqual(notify.site_address(site + end), site)
        self.assertEqual(notify.site_address(f"{site}:9120/"), f"{site}:9120")

    def test_signed_request(self) -> None:
        code, _ = self.against(200)
        ((path, body, signature),) = FakeKomodo.received
        self.assertEqual(code, 0)
        self.assertEqual(path, "/listener/github/stack/crm-dev/deploy")
        self.assertEqual(signature, "sha256=" + hmac.new(b"essai", body, hashlib.sha256).hexdigest())

    def test_refusals_are_explained(self) -> None:
        for status, hint in [(302, "KOMODO_URL"), (405, "KOMODO_URL"), (401, "KOMODO_DEV_WEBHOOK_SECRET"), (400, "stack inconnue")]:
            with self.subTest(status):
                code, out = self.against(status)
                self.assertEqual(code, 1)
                self.assertIn(f"HTTP {status}", out)
                self.assertIn(hint, out)


if __name__ == "__main__":
    unittest.main()
