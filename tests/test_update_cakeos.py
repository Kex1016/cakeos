"""Tests for scripts/update-cakeos: what counts as installed, and which branch is followed.

Runs the real script on a scratch folder, with a local git repository as upstream, a local
stand-in for the GitHub API, and fake nix and nixos-rebuild. Needs nu, git and rsync.

    python3 tests/test_update_cakeos.py
"""

import http.server
import json
import os
import pathlib
import pty
import subprocess
import tempfile
import threading
import unittest

SCRIPT = pathlib.Path(
    os.environ.get("UPDATE_CAKEOS", pathlib.Path(__file__).parent.parent / "scripts/update-cakeos")
)

# @SCRATCH@ becomes the test's own folder.
FAKES = {
    "id": "echo 0",
    "nix": """case "$*" in
*"eval --json"*) [ "$(cat @SCRATCH@/mode)" = eval-fails ] && { echo "error: eval" >&2; exit 1; }
    echo '{"substituters":[],"keys":[]}' ;;
*) echo "unexpected: nix $*" >&2; exit 1 ;;
esac""",
    # Sets a new system like the real one: the profile link points elsewhere.
    "nixos-rebuild": """mode=$(cat @SCRATCH@/mode)
[ "$mode" = build-fails ] && { echo "error: build" >&2; exit 1; }
ln -sfn system-$(date +%N)-link @SCRATCH@/system
[ "$mode" = unit-fails ] && exit 4
exit 0""",
}


class Updater(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.t = pathlib.Path(scratch.name)
        self.git("init", "-q", "-b", "main", "up", cwd=self.t)
        self.git("config", "user.name", "test")
        self.git("config", "user.email", "test@example.invalid")
        self.old = self.commit("old")
        self.git("branch", "feat/merged")
        self.new = self.commit("new")
        self.git("checkout", "-q", "-b", "feat/ahead")
        self.ahead = self.commit("ahead")
        self.git("checkout", "-q", "main")

        self.etc = self.t / "etc"
        (self.etc / "gen").mkdir(parents=True)
        (self.etc / "gen/pc.nix").write_text("{ }")
        (self.t / "system").symlink_to("system-1-link")
        self.mode("ok")
        self.record()

        bin = self.t / "bin"
        bin.mkdir()
        for name, body in FAKES.items():
            (bin / name).write_text("#!/bin/sh\n" + body.replace("@SCRATCH@", str(self.t)) + "\n")
            (bin / name).chmod(0o755)
        self.env = os.environ | {"PATH": f"{bin}:{os.environ['PATH']}", "CAKEOS_UPDATER_LATEST": "1"}

        self.serve()
        lines = SCRIPT.read_text().splitlines()
        for name, value in {
            "REPO_URL": f"file://{self.t}/up",
            "API": f"http://127.0.0.1:{self.port}",
            "TARGET_DIR": str(self.etc),
            "SYSTEM_PROFILE": f"{self.t}/system",
        }.items():
            for i, line in enumerate(lines):
                if line.startswith(f"const {name} = "):
                    lines[i] = f'const {name} = "{value}"'
        self.script = self.t / "update-cakeos.nu"
        self.script.write_text("\n".join(lines) + "\n")

    def git(self, *args, cwd=None):
        out = subprocess.run(
            ["git", *args], cwd=cwd or self.t / "up", check=True, capture_output=True, text=True
        )
        return out.stdout.strip()

    def commit(self, name):
        (self.t / "up" / name).write_text(name)
        self.git("add", "-A")
        self.git("commit", "-q", "-m", name)
        return self.git("rev-parse", "HEAD")

    def compare(self, base, head):
        shas = self.git("rev-list", "--reverse", f"{base}..{head}").split()
        behind = int(self.git("rev-list", "--count", f"{head}..{base}"))
        word = {(True, True): "diverged", (True, False): "ahead", (False, True): "behind"}.get(
            (bool(shas), bool(behind)), "identical"
        )
        return {"status": word, "ahead_by": len(shas), "commits": [self.entry(s) for s in shas]}

    def entry(self, ref):
        sha = self.git("rev-parse", "--verify", ref)
        who = {"name": "test", "date": "2026-12-28T00:00:00Z"}
        return {"sha": sha, "commit": {"message": sha, "author": who}}

    def serve(self):
        """The two GitHub calls the updater makes, answered from the repository."""
        test = self

        class Api(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                kind, _, what = self.path.lstrip("/").partition("/")
                status = 200
                try:
                    if kind == "compare":
                        body = test.compare(*what.split("..."))
                    elif what:
                        body = test.entry(what)
                    else:
                        body = [test.entry("main")]
                except subprocess.CalledProcessError:
                    status, body = 404, {"message": "Not Found"}
                self.send_response(status)
                self.send_header("Content-Type", "application/json; charset=utf-8")
                self.end_headers()
                self.wfile.write(json.dumps(body).encode())

            def log_message(self, *_):
                pass

        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Api)
        self.port = server.server_port
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)

    def mode(self, mode):
        (self.t / "mode").write_text(mode)

    def write_record(self, version):
        (self.etc / ".cakeos-version").write_text(json.dumps(version))

    def record(self, **more):
        self.write_record({"branch": "main", "rev": self.old, "built": True} | more)

    def recorded(self):
        return json.loads((self.etc / ".cakeos-version").read_text())

    def run_nu(self, *args):
        return subprocess.run(
            ["nu", "--no-config-file", str(self.script), *args],
            env=self.env,
            capture_output=True,
            text=True,
            timeout=60,
        )

    def check(self):
        out = self.run_nu("check", "--json")
        self.assertEqual(out.returncode, 0, out.stdout + out.stderr)
        return json.loads(out.stdout)

    def apply(self):
        return self.run_nu("apply", "--mode", "boot")

    def interactive(self, *answers):
        """Run without a subcommand on a terminal; each answer is typed at its question."""
        main, side = pty.openpty()
        run = subprocess.Popen(
            ["nu", "--no-config-file", str(self.script)],
            env=self.env | {"TERM": "xterm"},
            stdin=side,
            stdout=side,
            stderr=side,
            start_new_session=True,
        )
        os.close(side)
        killer = threading.Timer(30, run.kill)
        killer.start()
        seen, waiting = "", list(answers)
        while True:
            try:
                chunk = os.read(main, 4096)
            except OSError:
                break
            if not chunk:
                break
            seen += chunk.decode(errors="replace")
            asked = ("[y/N]" in seen) + ("(Y/n)" in seen)
            if waiting and asked > len(answers) - len(waiting):
                os.write(main, waiting.pop(0).encode() + b"\r")
        run.wait()
        killer.cancel()
        os.close(main)
        self.assertEqual(waiting, [], seen)
        return seen

    def assert_waiting(self):
        self.assertEqual(self.recorded()["rev"], self.old)
        self.assertEqual(self.check()["behind"], 1)

    def assert_installed(self):
        self.assertEqual(self.recorded()["rev"], self.new)
        self.assertEqual(self.check()["behind"], 0)

    def test_an_update_that_works_is_installed(self):
        out = self.apply()
        self.assertEqual(out.returncode, 0, out.stdout + out.stderr)
        self.assertTrue((self.etc / "gen/pc.nix").exists())
        self.assert_installed()

    def test_a_failed_build_is_still_offered_and_the_retry_installs_it(self):
        self.mode("build-fails")
        self.assertEqual(self.apply().returncode, 1)
        self.assert_waiting()
        self.mode("ok")
        self.assertEqual(self.apply().returncode, 0)
        self.assert_installed()

    def test_a_failed_evaluation_is_still_offered_and_the_retry_installs_it(self):
        self.mode("eval-fails")
        self.assertEqual(self.apply().returncode, 1)
        self.assert_waiting()
        self.mode("ok")
        self.assertEqual(self.apply().returncode, 0)
        self.assert_installed()

    def test_no_and_enter_are_still_offered_and_the_retry_installs_it(self):
        for answer in ["n", ""]:
            self.assertIn("Not applied", self.interactive(answer))
            self.assert_waiting()
        self.assertIn("Rebuild completed", self.interactive("y", "n"))
        self.assert_installed()

    def test_a_failed_interactive_build_is_still_offered(self):
        self.mode("build-fails")
        self.assertIn("Rebuild failed", self.interactive("y"))
        self.assert_waiting()

    def test_a_system_that_was_set_counts_although_a_unit_failed(self):
        self.mode("unit-fails")
        self.assertEqual(self.apply().returncode, 1)
        self.assert_installed()

    def test_an_old_record_newer_than_the_system_is_not_believed(self):
        self.write_record(
            {"branch": "main", "rev": self.new, "updated": "2999-01-01T00:00:00+00:00"}
        )
        self.assertIsNone(self.check()["behind"])
        self.assertEqual(self.apply().returncode, 0)
        self.assert_installed()

    def test_an_old_record_older_than_the_system_is_believed(self):
        self.write_record(
            {"branch": "main", "rev": self.new, "updated": "2020-01-01T00:00:00.123456789+00:00"}
        )
        self.assertEqual(self.check()["behind"], 0)

    def test_the_installers_record_is_believed(self):
        self.write_record({"branch": None, "rev": self.old})
        self.assertEqual(self.check()["behind"], 1)

    def test_a_merged_or_deleted_branch_is_followed_as_main(self):
        for branch in ["feat/merged", "feat/gone"]:
            self.record(branch=branch)
            status = self.check()
            self.assertEqual((status["branch"], status["behind"]), ("main", 1))
        self.assertEqual(self.apply().returncode, 0)
        self.assertEqual(self.recorded()["branch"], "main")
        self.assert_installed()

    def test_a_branch_with_its_own_commits_is_kept(self):
        self.record(branch="feat/ahead")
        self.assertEqual(self.check()["branch"], "feat/ahead")
        self.assertEqual(self.apply().returncode, 0)
        self.assertEqual(self.recorded()["rev"], self.ahead)

    def test_a_branch_is_kept_when_github_does_not_answer(self):
        self.record(branch="feat/merged")
        self.script.write_text(self.script.read_text().replace(f":{self.port}", ":1"))
        self.assertEqual(self.apply().returncode, 0)
        self.assertEqual(self.recorded()["branch"], "feat/merged")


if __name__ == "__main__":
    unittest.main()
