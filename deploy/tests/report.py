"""Écrit le rapport d'un passage raté : quoi corriger, sans tout le journal.

report.py <journaux> <dernier commit vert ou ""> <étape ratée>...
Chaque étape a son journal dans <journaux>/<étape>.log.
"""

import re
import subprocess
import sys
from pathlib import Path

# Un appel à Claude Code accepte 65 536 caractères.
REPORT_LIMIT = 60_000
FAILURE_LIMIT = 3_000
TAIL_LINES = 60

COLORS = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")
RUST_FAILURE = re.compile(r"^---- (.+?) stdout ----$", re.M)
# Un titre plus large que l'écran n'est pas suivi de tirets.
BROWSER_FAILURE = re.compile(r"^  \d+\) (\S+\.spec\.ts:\d+.*?)[ ─]*$", re.M)
# Dans l'un et l'autre, ce qui suit le dernier échec.
RUST_END = re.compile(r"^failures:$|^test result:", re.M)
BROWSER_END = re.compile(r"^  \d+ (failed|flaky|passed|did not run|skipped)\b", re.M)
ATTACHMENTS = re.compile(r"^    (attachment #\d+:|Error Context:)", re.M)


def shorten(text, limit):
    if len(text) <= limit:
        return text
    half = limit // 2
    return f"{text[:half]}\n… ({len(text) - limit} caractères retirés) …\n{text[-half:]}"


def split(log, start, end):
    """Les échecs d'un journal : leur nom et leur détail, sans doublon."""
    found = {}
    starts = list(start.finditer(log))
    for i, match in enumerate(starts):
        stop = starts[i + 1].start() if i + 1 < len(starts) else len(log)
        last = end.search(log, match.end(), stop)
        detail = log[match.end() : last.start() if last else stop]
        attachments = ATTACHMENTS.search(detail)
        if attachments:
            detail = detail[: attachments.start()]
        found.setdefault(match[1], detail.strip())
    return list(found.items())


def failures(log):
    return split(log, RUST_FAILURE, RUST_END) or split(log, BROWSER_FAILURE, BROWSER_END)


def step_report(name, log):
    log = COLORS.sub("", log)
    found = failures(log)
    if not found:
        tail = "\n".join(log.strip().splitlines()[-TAIL_LINES:])
        return f"## {name}\n\nFin du journal :\n\n```\n{shorten(tail, 2 * FAILURE_LIMIT)}\n```\n"
    names = "\n".join(f"- `{test}`" for test, _ in found)
    details = "\n".join(
        f"### {test}\n\n```\n{shorten(detail, FAILURE_LIMIT)}\n```\n" for test, detail in found
    )
    return f"## {name} : {len(found)} en échec\n\n{names}\n\n{details}"


def git(*args):
    done = subprocess.run(["git", *args], capture_output=True, text=True)
    return done.stdout.strip() if done.returncode == 0 else ""


def commits(green):
    if not green:
        return "Aucun passage réussi connu avant celui-ci.\n"
    since = git("log", "--no-merges", "--max-count=30", "--format=- %h %an : %s", f"{green}..HEAD")
    return f"Commits depuis le dernier passage réussi ({green[:7]}) :\n\n{since or '- aucun'}\n"


def main(logs, green, *steps):
    parts = [
        "# Tests en échec\n",
        f"Commit testé : {git('log', '-1', '--format=%h %s')}\n",
        commits(green),
    ]
    for name in steps:
        path = Path(logs, f"{name}.log")
        log = path.read_text(errors="replace") if path.exists() else ""
        parts.append(step_report(name, log))
    print(shorten("\n".join(parts), REPORT_LIMIT))


if __name__ == "__main__":
    main(*sys.argv[1:])
