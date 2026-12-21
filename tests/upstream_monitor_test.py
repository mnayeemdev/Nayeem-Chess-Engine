#!/usr/bin/env python3
"""Tests of scripts/upstream_monitor.py with a replacement for the API of GitHub."""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "scripts"))
import upstream_monitor as monitor

BASE = "a" * 40
LEDGER = f"""
- Integrated commit: `{BASE}`

| Upstream | Date | Subject | Class | C++ | Rust | Note |
| --- | --- | --- | --- | --- | --- | --- |
| `{'1' * 8}` | 2026-12-21 | One | build | Not applicable | Not applicable | Reason |
"""


def commit(digit, message):
    date = {"date": "2026-12-21T10:00:00Z"}
    return {"sha": digit * 40, "commit": {"message": message, "committer": date}}


class FakeApi:
    def __init__(self, commits, status="ahead"):
        self.commits, self.status, self.issues, self.comments = commits, status, [], []
        self.writes = 0

    def request(self, path, method="GET", body=None):
        if "/compare/" in path:
            page = int(path.rsplit("page=", 1)[1]) - 1
            return {
                "status": self.status if self.commits else "identical",
                "total_commits": len(self.commits),
                "commits": self.commits[100 * page : 100 * page + 100],
            }
        if "/commits/" in path:
            return {"files": [{"filename": "src/search.cpp"}]}
        if method == "GET" and "/issues?" in path:
            return [i for i in self.issues if i["state"] == "open"]
        self.writes += 1
        if method == "POST" and path.endswith("/issues"):
            self.issues.append(body | {"number": len(self.issues) + 1, "state": "open"})
            return self.issues[-1]
        if method == "PATCH":
            self.issues[int(path.rsplit("/", 1)[1]) - 1].update(body)
            return {}
        if method == "POST" and path.endswith("/comments"):
            self.comments.append(body["body"])
            return {}
        raise AssertionError((method, path))


class Test(unittest.TestCase):
    def setUp(self):
        self.api = FakeApi([commit("1", "One"), commit("2", "Two\n\nBench: 1234567")])

    def run_monitor(self, ledger=LEDGER, **options):
        return monitor.run(self.api, "o/r", ledger, **options)

    def test_repeated_runs_make_one_issue(self):
        self.assertIn("created #1", self.run_monitor())
        for _ in range(3):
            self.assertIn("up to date", self.run_monitor())
        self.assertEqual((len(self.api.issues), self.api.writes), (1, 1))
        body = self.api.issues[0]["body"]
        self.assertIn(f"/compare/{BASE}...{'2' * 40}", body)
        self.assertIn("| build | unchanged | Not applicable | Not applicable |", body)
        self.assertIn("| search (guess) | 1234567 | Pending | Pending |", body)

    def test_new_commits_update_the_issue(self):
        self.run_monitor()
        self.api.issues[0]["body"] += "\nMy note"
        self.api.commits.append(commit("3", "Three"))
        self.assertIn("updated #1 with 3 commits", self.run_monitor())
        self.assertEqual(len(self.api.issues), 1)
        self.assertTrue(self.api.issues[0]["body"].endswith("\nMy note"))
        self.assertEqual(len(self.api.comments), 1)
        self.assertIn(f"{'2' * 40}...{'3' * 40}", self.api.comments[0])

    def test_changed_ledger_makes_no_comment(self):
        self.run_monitor()
        ledger = LEDGER + f"| `{'2' * 8}` | 2026-12-21 | Two | search | Pending | In progress | |\n"
        self.assertIn("updated #1", self.run_monitor(ledger))
        self.assertIn("| search | 1234567 | Pending | In progress |", self.api.issues[0]["body"])
        self.assertEqual(self.api.comments, [])

    def test_nothing_outstanding_does_not_close(self):
        self.run_monitor()
        self.api.commits = []
        self.assertIn("nothing outstanding", self.run_monitor())
        self.assertEqual(self.api.issues[0]["state"], "open")
        self.assertEqual(self.api.writes, 1)

    def test_closed_or_other_issues_are_not_used(self):
        self.api.issues = [
            {"number": 1, "state": "closed", "body": monitor.BEGIN},
            {"number": 2, "state": "open", "body": "written by hand"},
            {"number": 3, "state": "open", "body": None},
        ]
        self.assertIn("created #4", self.run_monitor())

    def test_many_commits(self):
        self.api.commits = [commit(hex(i)[2:].rjust(2, "0")[:2], "x") for i in range(230)]
        self.assertIn("with 230 commits", self.run_monitor())

    def test_titles_cannot_add_markup(self):
        self.api.commits = [commit("2", "`x` | @owner <img src=x> \u202e](http://e)")]
        self.run_monitor()
        row = next(l for l in self.api.issues[0]["body"].splitlines() if l.startswith("| [`2"))
        # All of it is in one code span in one cell
        self.assertRegex(row, r"\| `[^`|]*@owner[^`|]*http://e\)` \|")
        self.assertEqual(row.count("|"), 8)

    def test_problems_are_errors(self):
        self.api.status = "diverged"
        with self.assertRaises(monitor.ApiError):
            self.run_monitor()
        with self.assertRaises(ValueError):
            self.run_monitor("no commit here")
        with self.assertRaises(ValueError):
            self.run_monitor(LEDGER.replace("Not applicable |", "Maybe |"))
        self.assertEqual(self.api.issues, [])

    def test_dry_run_writes_nothing(self):
        self.assertIn("2 commits", self.run_monitor(dry_run=True))
        self.assertEqual(self.api.writes, 0)

    def test_ledger_of_this_repository(self):
        base, rows = monitor.read_ledger(monitor.LEDGER.read_text(encoding="utf-8"))
        self.assertEqual(len(base), 40)
        self.assertTrue(rows)


if __name__ == "__main__":
    unittest.main()
