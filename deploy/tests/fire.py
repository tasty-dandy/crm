"""Envoie le rapport d'un passage raté à Claude Code, qui corrige.

fire.py rapport <fichier>   après un échec, dans le dépôt testé
fire.py vert                après un passage réussi : le compte repart de zéro
fire.py essai               vérifie l'envoi, sans rien faire corriger

Jamais plus de deux corrections de suite, ni deux à la fois. Un envoi raté ne
change pas le résultat des tests.
"""

import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

STATE = Path("/suivi/corrections.json")
ATTEMPTS = 2
# Passé ce délai, une correction qui n'est pas arrivée n'arrivera plus.
PATIENCE = 3600
MARK = "Correction-auto: oui"
TRIAL = "ESSAI : simple vérification du déclenchement. Rien à corriger, rien à pousser."


def why_not(state, commit, corrected, now):
    """La raison de ne pas demander de correction, ou None."""
    if not state:
        return None
    if state["commit"] == commit:
        return "déjà demandée pour ce commit"
    if state["attempts"] >= ATTEMPTS:
        return f"{ATTEMPTS} corrections n'ont pas suffi, à reprendre à la main"
    if not corrected and now - state["time"] < PATIENCE:
        return "une correction est déjà en cours"
    return None


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True).stdout.strip()


def send(text):
    """L'adresse de la session, ou None. Un seul essai : chaque appel en ouvre une."""
    url = os.environ.get("CLAUDE_FIRE_URL", "").strip()
    token = os.environ.get("CLAUDE_FIRE_TOKEN", "").strip()
    # Komodo laisse [[NOM]] tel quel tant que la variable n'existe pas.
    if not url.startswith("https://api.anthropic.com/") or not token or token.startswith("[["):
        print("Correction non demandée : adresse ou jeton absent dans Komodo")
        return None
    request = urllib.request.Request(
        url,
        data=json.dumps({"text": text}).encode(),
        headers={
            "Authorization": f"Bearer {token}",
            "anthropic-beta": "experimental-cc-routine-2026-04-01",
            "anthropic-version": "2023-06-01",
            "Content-Type": "application/json",
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as answer:
            session = json.load(answer).get("claude_code_session_url", "adresse inconnue")
    except urllib.error.HTTPError as error:
        print(f"Correction non demandée : HTTP {error.code}, {error.read(500).decode(errors='replace')}")
        return None
    except (OSError, ValueError) as error:
        print(f"Correction non demandée : {error}")
        return None
    print(f"Correction demandée : {session}")
    return session


def report(path):
    state = json.loads(STATE.read_text()) if STATE.exists() else {}
    commit = git("rev-parse", "HEAD")
    corrected = bool(state) and MARK in git("log", "--format=%B", f"{state['commit']}..HEAD")
    reason = why_not(state, commit, corrected, time.time())
    if reason:
        print(f"Correction non demandée : {reason}")
    elif send(Path(path).read_text()):
        attempts = state.get("attempts", 0) + 1
        STATE.write_text(json.dumps({"attempts": attempts, "commit": commit, "time": time.time()}))


def main(action, *args):
    if action == "rapport":
        report(*args)
    elif action == "vert":
        STATE.unlink(missing_ok=True)
    elif action == "essai":
        sys.exit(0 if send(TRIAL) else 1)
    else:
        sys.exit(f"action inconnue : {action}")


if __name__ == "__main__":
    main(*sys.argv[1:])
