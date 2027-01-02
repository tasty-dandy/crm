"""deploy/komodo/*.toml : cohérence avec le compose, et aucun secret en clair."""

import re
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CHANNELS = ["dev", "uat"]
PREFIXES = {"dev": "CRM_(?!UAT_)", "uat": "CRM_UAT_"}
COMPOSE = (ROOT / "docker-compose.yml").read_text(encoding="utf-8")


def stack(channel: str) -> dict:
    text = (ROOT / "deploy/komodo" / f"{channel}.toml").read_text(encoding="utf-8")
    (only,) = tomllib.loads(text)["stack"]
    return only


def environment(channel: str) -> dict[str, str]:
    lines = stack(channel)["config"]["environment"].splitlines()
    pairs = [x.split("=", 1) for x in lines if x.strip() and not x.strip().startswith("#")]
    return {key.strip(): value.strip() for key, value in pairs}


class KomodoStack(unittest.TestCase):
    def test_compose_and_environment_agree(self) -> None:
        for channel in CHANNELS:
            with self.subTest(channel):
                provided = set(environment(channel))
                self.assertLessEqual(set(re.findall(r"\$\{([A-Z0-9_]+):\?", COMPOSE)), provided)
                # Une clé mal orthographiée serait ignorée en silence par compose.
                # COMPOSE_PROFILES est lue par compose lui-même.
                provided.discard("COMPOSE_PROFILES")
                self.assertLessEqual(provided, set(re.findall(r"\$\{([A-Z0-9_]+)", COMPOSE)))

    def test_only_dev_builds_its_image(self) -> None:
        dev, uat = stack("dev")["config"], stack("uat")["config"]
        self.assertEqual(uat["file_paths"], ["docker-compose.yml"])
        self.assertNotIn("run_build", uat)
        self.assertEqual(dev["file_paths"], ["docker-compose.yml", "docker-compose.build.yml"])
        self.assertTrue(dev["run_build"])
        # L'image n'existe que sur le serveur : la chercher ailleurs échouerait.
        for key in ["auto_pull", "poll_for_updates", "auto_update"]:
            self.assertFalse(dev[key], key)
        build = (ROOT / "docker-compose.build.yml").read_text(encoding="utf-8")
        self.assertNotIn("ghcr.io", build)

    def test_superset_only_starts_when_asked(self) -> None:
        service = COMPOSE.split("\n  superset:\n")[1].split("\nconfigs:")[0]
        self.assertIn("profiles: [reports]", service)
        # Une installation d'avant n'a pas ces variables : elles ne doivent rien bloquer.
        self.assertNotRegex(COMPOSE, r"\$\{(REPORTS_\w+|COMPOSE_PROFILES):\?")

    def test_a_new_installation_gives_superset_its_rights(self) -> None:
        # Sinon, il faudrait demander une commande d'administrateur à qui installe.
        self.assertRegex(COMPOSE, r"CREATE ROLE crm LOGIN .*\bCREATEROLE;")
        self.assertIn("REVOKE ALL ON DATABASE postgres, template1 FROM PUBLIC;", COMPOSE)

    def test_secrets_are_references(self) -> None:
        for channel, prefix in PREFIXES.items():
            for key, value in environment(channel).items():
                if re.search(r"PASSWORD|SECRET|TOKEN|_KEY", key):
                    with self.subTest(channel, key=key):
                        self.assertRegex(value, rf"^\[\[{prefix}[A-Z0-9_]+:(HEX|BASE64)-\d+\]\]$")

    def test_public_section_names_existing_keys(self) -> None:
        for channel in CHANNELS:
            with self.subTest(channel):
                public = stack(channel).get("public", {})
                self.assertLessEqual(set(public.values()), set(environment(channel)))

    def test_dev_and_uat_share_nothing_that_collides(self) -> None:
        dev, uat = environment("dev"), environment("uat")
        self.assertEqual(dev.keys(), uat.keys())
        for key, value in dev.items():
            if "[[" in value or value.startswith("/") or key.endswith("_PORT") or key == "IMAGE_TAG":
                with self.subTest(key):
                    self.assertNotEqual(value, uat[key])


if __name__ == "__main__":
    unittest.main()
