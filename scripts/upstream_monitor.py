#!/usr/bin/env python3
"""Reports Stockfish commits that are not integrated yet in one issue.

  python3 scripts/upstream_monitor.py [--dry-run]

Reads the integrated commit and the decisions about later commits from
docs/UPSTREAM_SYNC.md, and compares them with the official repository. Uses only the API
of GitHub: it never downloads, builds or runs code of Stockfish, and changes nothing in
this repository except for the issue.

There is one open issue with the label "upstream-sync" for everything that is
outstanding. Running this again without news changes nothing. The issue is never closed
here, because a commit is only done after somebody has integrated and tested it.

Needs the environment variables GITHUB_TOKEN (or GH_TOKEN) and GITHUB_REPOSITORY.
"""

import argparse
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request

UPSTREAM = "official-stockfish/Stockfish"
BRANCH = "master"
LEDGER = pathlib.Path(__file__).resolve().parent.parent / "docs" / "UPSTREAM_SYNC.md"
LABEL = "upstream-sync"
BEGIN, END = "<!-- upstream-monitor:begin -->", "<!-- upstream-monitor:end -->"
# With more commits, only the first ones are looked at in detail
DETAILS = 100
STATES = ("Pending", "In progress", "Ported", "Not applicable")


class ApiError(Exception):
    pass


class Api:
    def __init__(self, token):
        self.token = token

    def request(self, path, method="GET", body=None):
        request = urllib.request.Request(
            f"https://api.github.com/{path}",
            method=method,
            data=json.dumps(body).encode() if body is not None else None,
            headers={
                "Accept": "application/vnd.github+json",
                "Authorization": f"Bearer {self.token}",
                "User-Agent": "upstream-monitor",
                "X-GitHub-Api-Version": "2022-11-28",
            },
        )
        for attempt in range(4):
            try:
                with urllib.request.urlopen(request, timeout=30) as response:
                    return json.load(response)
            except urllib.error.HTTPError as e:
                message = f"{method} {path}: HTTP {e.code} {e.read()[:300].decode(errors='replace')}"
                if e.headers.get("X-RateLimit-Remaining") == "0":
                    reset = time.gmtime(int(e.headers.get("X-RateLimit-Reset", "0")))
                    raise ApiError(
                        f"rate limit reached until {time.strftime('%H:%M:%S UTC', reset)}, {message}"
                    ) from e
                # Only reading is repeated, so that nothing is written twice
                if e.code < 500 or method != "GET" or attempt == 3:
                    raise ApiError(message) from e
            except (urllib.error.URLError, TimeoutError) as e:
                if method != "GET" or attempt == 3:
                    raise ApiError(f"{method} {path}: {e}") from e
            time.sleep(5 * 2**attempt)


def read_ledger(text):
    """The integrated commit, and the row of each commit after it."""
    match = re.search(r"^- Integrated commit: `([0-9a-f]{40})`", text, re.MULTILINE)
    if not match:
        raise ValueError("docs/UPSTREAM_SYNC.md has no line '- Integrated commit: `<40 digits>`'")
    rows = {}
    for line in text.splitlines():
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        commit = re.fullmatch(r"`([0-9a-f]{8,40})`", cells[0])
        if commit and len(cells) >= 6:
            # Upstream | Date | Subject | Class | C++ | Rust | Note
            rows[commit[1]] = {"class": cells[3], "cpp": cells[4], "rust": cells[5]}
            for engine in ("cpp", "rust"):
                if rows[commit[1]][engine] not in STATES:
                    raise ValueError(f"unknown state '{rows[commit[1]][engine]}' of {commit[1]}")
    return match[1], rows


def plain(text, length=100):
    """Text from other people in a code span: no links, mentions or HTML."""
    text = re.sub(r"[^\x20-\x7e]|[`|]", " ", text).strip()
    return f"`{text[:length] or '-'}`"


def suggest_class(files, message):
    """A first guess from the names of the changed files, to be checked by a person."""
    classes = []
    for pattern, name in (
        (r"src/(nnue/|evaluate)", "NNUE"),
        (r"src/(search|movepick|history|timeman|tt|thread)\.", "search"),
        (r"(\.github/|src/Makefile|scripts/)", "build"),
        (r"(\.md$|^AUTHORS$|^CITATION)", "documentation"),
    ):
        if any(re.search(pattern, f) for f in files):
            classes.append(name)
    if re.search(r"\b(fix|bug|crash|overflow|undefined)", message, re.IGNORECASE):
        classes.append("correctness")
    if re.search(r"\b(speedup|faster|nps)\b", message, re.IGNORECASE):
        classes.append("performance")
    return ", ".join(classes) or "other"


def outstanding(api, base):
    """All commits after the base, oldest first, and the newest commit."""
    commits, page = [], 1
    while True:
        result = api.request(f"repos/{UPSTREAM}/compare/{base}...{BRANCH}?per_page=100&page={page}")
        if result["status"] not in ("ahead", "identical"):
            raise ApiError(f"{base} is not an ancestor of {UPSTREAM} {BRANCH}: {result['status']}")
        commits += result["commits"]
        if len(commits) >= result["total_commits"] or not result["commits"]:
            break
        page += 1
    if len(commits) != result["total_commits"]:
        raise ApiError(f"got {len(commits)} of {result['total_commits']} commits")
    return commits


def report(api, base, rows, commits):
    head = commits[-1]["sha"]
    known = lambda sha: next((rows[k] for k in rows if sha.startswith(k)), None)
    lines = [
        f"`{UPSTREAM}` has **{len(commits)} commits** after the integrated one.",
        "",
        f"- Integrated: [`{base}`](https://github.com/{UPSTREAM}/commit/{base})",
        f"- Newest: [`{head}`](https://github.com/{UPSTREAM}/commit/{head})",
        f"- [All changes](https://github.com/{UPSTREAM}/compare/{base}...{head})",
        "",
        "| Commit | Date | Subject | Class | Bench | C++ | Rust |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for i, commit in enumerate(commits):
        sha, message = commit["sha"], commit["commit"]["message"]
        row = known(sha)
        if row:
            kind, cpp, rust = row["class"], row["cpp"], row["rust"]
        elif i < DETAILS:
            files = [f["filename"] for f in api.request(f"repos/{UPSTREAM}/commits/{sha}")["files"]]
            kind, cpp, rust = suggest_class(files, message) + " (guess)", "Pending", "Pending"
        else:
            kind, cpp, rust = "", "Pending", "Pending"
        bench = re.findall(r"^\s*bench[ :]+(\d{5,8})\s*$", message, re.IGNORECASE | re.MULTILINE)
        lines.append(
            f"| [`{sha[:8]}`](https://github.com/{UPSTREAM}/commit/{sha})"
            f" | {commit['commit']['committer']['date'][:10]} | {plain(message.splitlines()[0])}"
            f" | {kind} | {bench[-1] if bench else 'unchanged'} | {cpp} | {rust} |"
        )
    new = sum(1 for c in commits if not known(c["sha"]))
    lines += [
        "",
        f"{new} of them are not in the ledger yet. States come from"
        " [docs/UPSTREAM_SYNC.md](../blob/master/docs/UPSTREAM_SYNC.md), which also explains the"
        " steps for the C++ and the Rust engine.",
        "",
        "To do in a local Claude Code session:",
        "",
        "1. Add the new commits to the ledger, with class, state and reasons.",
        "2. C++: merge upstream in a branch of its own and open a pull request.",
        "3. Rust: port the logic of each commit by hand, one commit at a time, in order.",
        "4. Close this issue only after both pull requests are merged and verified.",
    ]
    return head, "\n".join(lines)


def find_issue(api, repository):
    issues = api.request(f"repos/{repository}/issues?state=open&labels={LABEL}&per_page=100")
    # The oldest one, if somebody has made another
    issues = [i for i in issues if "pull_request" not in i and BEGIN in (i["body"] or "")]
    return min(issues, key=lambda i: i["number"], default=None)


def run(api, repository, ledger, dry_run=False):
    """Returns what was done."""
    base, rows = read_ledger(ledger)
    commits = outstanding(api, base)
    issue = find_issue(api, repository)
    if not commits:
        # The issue stays open until a person has verified the result
        where = f", #{issue['number']} can be closed after checking it" if issue else ""
        return f"nothing outstanding after {base}{where}"
    head, text = report(api, base, rows, commits)
    section = f"{BEGIN}\n{text}\n\nState of `{head[:8]}`, updated by the workflow.\n{END}"
    if dry_run:
        return section
    if not issue:
        body = section + "\n\n## Notes\n\nText outside of the part above is not changed."
        created = api.request(
            f"repos/{repository}/issues",
            "POST",
            {"title": "Integrate new Stockfish commits", "body": body, "labels": [LABEL]},
        )
        return f"created #{created['number']} with {len(commits)} commits"
    old = issue["body"].replace("\r\n", "\n")
    begin, end = old.index(BEGIN), old.find(END)
    if end < 0:
        raise ValueError(f"#{issue['number']} has no end mark, please repair its text")
    new = old[:begin] + section + old[end + len(END) :]
    if new == old:
        return f"#{issue['number']} is up to date with {len(commits)} commits"
    api.request(f"repos/{repository}/issues/{issue['number']}", "PATCH", {"body": new})
    # A changed text sends no message, a comment does. Only for new commits.
    listed = re.search(r"^- Newest: \[`([0-9a-f]{40})`\]", old, re.MULTILINE)
    if not listed or listed[1] != head:
        since = f"{listed[1]}...{head}" if listed else f"{base}...{head}"
        text = f"New commits: https://github.com/{UPSTREAM}/compare/{since}"
        api.request(f"repos/{repository}/issues/{issue['number']}/comments", "POST", {"body": text})
    return f"updated #{issue['number']} with {len(commits)} commits"


def main():
    parser = argparse.ArgumentParser(description="Reports outstanding Stockfish commits")
    parser.add_argument("--dry-run", action="store_true", help="print the text only")
    args = parser.parse_args()
    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    repository = os.environ.get("GITHUB_REPOSITORY")
    if not token or not repository:
        sys.exit("GITHUB_TOKEN and GITHUB_REPOSITORY are needed")
    try:
        result = run(Api(token), repository, LEDGER.read_text(encoding="utf-8"), args.dry_run)
    except (ApiError, ValueError) as e:
        # Shown on the page of the workflow run, which fails
        print(f"::error title=Stockfish could not be checked::{' '.join(str(e).split())}")
        sys.exit(1)
    print(result)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as f:
            f.write(result + "\n")


if __name__ == "__main__":
    main()
