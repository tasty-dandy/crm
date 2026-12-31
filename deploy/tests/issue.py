"""Ouvre une issue avec le rapport d'un passage raté. Elle réveille Claude, qui corrige.

issue.py rapport <fichier>  après un échec, dans le dépôt testé
issue.py vert               après un passage réussi : ferme les issues d'ici
issue.py essai              vérifie le déclenchement, sans rien faire corriger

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
REPOSITORY = "tasty-dandy/crm"
# La tâche programmée de Claude Code n'écoute que cette étiquette. Sur un dépôt
# public, seul un membre peut la poser : un inconnu ne réveille personne.
LABEL = "tests-en-echec"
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


def call(method, path, content):
    """La réponse de GitHub, ou None. Un seul essai : chaque issue réveille Claude."""
    token = os.environ.get("ISSUE_TOKEN", "").strip()
    # Komodo laisse [[NOM]] tel quel tant que la variable n'existe pas.
    if not token or token.startswith("[["):
        print("GitHub non prévenu : jeton absent dans Komodo")
        return None
    request = urllib.request.Request(
        f"https://api.github.com/repos/{REPOSITORY}/issues{path}",
        data=json.dumps(content).encode(),
        method=method,
        headers={
            "Authorization": f"Bearer {token}",
            "Accept": "application/vnd.github+json",
            "Content-Type": "application/json",
            "User-Agent": "crm-tests",
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as answer:
            return json.load(answer)
    except urllib.error.HTTPError as error:
        print(f"GitHub a refusé : HTTP {error.code}, {error.read(300).decode(errors='replace')}")
    except (OSError, ValueError) as error:
        print(f"GitHub injoignable : {error}")
    return None


def open_issue(title, text):
    """Le numéro de l'issue, ou None."""
    made = call("POST", "", {"title": title, "body": text, "labels": [LABEL]})
    if made is None:
        return None
    print(f"Correction demandée : {made['html_url']}")
    return made["number"]


def load():
    return json.loads(STATE.read_text()) if STATE.exists() else {}


def report(path):
    state = load()
    commit = git("rev-parse", "HEAD")
    corrected = bool(state) and MARK in git("log", "--format=%B", f"{state['commit']}..HEAD")
    reason = why_not(state, commit, corrected, time.time())
    if reason:
        print(f"Correction non demandée : {reason}")
        return
    number = open_issue(f"Tests en échec sur dev ({commit[:7]})", Path(path).read_text())
    if number:
        issues = [*state.get("issues", []), number]
        asked = {"attempts": len(issues), "commit": commit, "time": time.time(), "issues": issues}
        STATE.write_text(json.dumps(asked))


def green():
    """Tout passe : les issues ouvertes d'ici sont closes, le compte repart de zéro."""
    for number in load().get("issues", []):
        call("PATCH", f"/{number}", {"state": "closed", "state_reason": "completed"})
    STATE.unlink(missing_ok=True)


def main(action, *args):
    if action == "rapport":
        report(*args)
    elif action == "vert":
        green()
    elif action == "essai":
        sys.exit(0 if open_issue("Essai du déclenchement", TRIAL) else 1)
    else:
        sys.exit(f"action inconnue : {action}")


if __name__ == "__main__":
    main(*sys.argv[1:])
