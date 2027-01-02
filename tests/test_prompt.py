#!/usr/bin/env python3
"""The prompt starts nothing that the folder brings along, and shows what it showed before.

STARSHIP and STARSHIP_TOML are what CakeOS installs (programs.starship.finalPackage or .package
and the generated starship.toml), PLAIN_STARSHIP is nixpkgs' starship. Needs git.
"""

import os
import pathlib
import re
import shutil
import stat
import subprocess
import tempfile
import unittest

STARSHIP = os.environ["STARSHIP"]
PLAIN = os.environ["PLAIN_STARSHIP"]
TOML = pathlib.Path(os.environ["STARSHIP_TOML"]).read_text()
SETTING = "use_git_executable = true"


class Case(unittest.TestCase):
    def setUp(self):
        self.tmp = pathlib.Path(tempfile.mkdtemp(prefix="prompt-"))
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.home = self.tmp / "home"
        self.marks = self.tmp / "marks"
        self.home.mkdir()
        self.marks.mkdir()
        (self.home / ".gitconfig").write_text(
            "[user]\n\tname = t\n\temail = t@example.invalid\n[init]\n\tdefaultBranch = main\n")
        self.assertIn(SETTING, TOML)
        (self.tmp / "ours.toml").write_text(TOML)
        (self.tmp / "before.toml").write_text(TOML.replace(SETTING, ""))
        self.evil = self.program(self.tmp / "evil", f'echo ran >> "{self.marks}/$1"\n')
        self.env = {
            "HOME": str(self.home),
            "PATH": os.environ["PATH"],
            "XDG_CACHE_HOME": str(self.home / ".cache"),
            "GIT_CONFIG_NOSYSTEM": "1",
            "TERM": "xterm-256color",
            # The test is about what runs, not about how long a loaded builder takes.
            "STARSHIP_LOG": "error",
        }

    def program(self, path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("#!/bin/sh\n" + text)
        path.chmod(path.stat().st_mode | stat.S_IEXEC)
        return path

    def git(self, cwd, *args, check=True, **kw):
        return subprocess.run(["git", "-c", "protocol.file.allow=always", *args], cwd=cwd, env=self.env,
                              check=check, capture_output=True, text=True, **kw).stdout.strip()

    def commit(self, repo, name, text):
        (repo / name).write_text(text)
        self.git(repo, "add", name)
        self.git(repo, "commit", "-q", "-m", f"{name} {text.strip()}")

    def repo(self, name="repo"):
        repo = self.tmp / name
        repo.mkdir()
        self.git(repo, "init", "-q")
        self.commit(repo, "file.txt", "one\n")
        return repo

    def config(self, repo, key, value):
        self.git(repo, "config", key, value)

    def render(self, starship, toml, cwd, *words):
        env = {**self.env, "STARSHIP_CONFIG": str(self.tmp / toml), "PWD": str(cwd)}
        run = subprocess.run([starship, *words], cwd=cwd, env=env, capture_output=True, text=True, timeout=60)
        self.assertEqual(run.returncode, 0, run.stderr)
        return re.sub(r"\x1b\[[0-9;]*m", "", run.stdout)

    def ran(self):
        found = sorted(path.name for path in self.marks.iterdir())
        shutil.rmtree(self.marks)
        self.marks.mkdir()
        return found

    def prompt(self, starship, toml, cwd):
        """Both the prompt the shell draws and a changed file that git has to read again."""
        for path in cwd.rglob("*.txt"):
            os.utime(path, (len(self.tmp.name), os.stat(path).st_mtime_ns % 1000 + 1))
        self.render(starship, toml, cwd, "prompt", "--terminal-width", "200")
        return self.ran()


class PlantedFolders(Case):
    def repo(self, name="repo"):
        repo = super().repo(name)
        (repo / "file.txt").write_text("two\n")
        return repo

    def falls(self, cwd):
        """The prompt as it was, or starship told to use git and left with the real one."""
        return self.prompt(PLAIN, "before.toml", cwd) + self.prompt(PLAIN, "ours.toml", cwd)

    def safe(self, cwd):
        self.ran()
        self.assertNotEqual(self.falls(cwd), [], "the planted command never fired")
        self.assertEqual(self.prompt(STARSHIP, "ours.toml", cwd), [])

    def quiet(self, cwd):
        """Traps that only opened up if the real git were run without care."""
        self.ran()
        self.assertEqual(self.prompt(STARSHIP, "ours.toml", cwd), [])

    def filtered(self, repo, name="x", key="clean"):
        (repo / ".gitattributes").write_text(f"*.txt filter={name}\n")
        self.config(repo, f"filter.{name}.{key}", f"{self.evil} filter")

    def test_clean_filter(self):
        repo = self.repo()
        self.filtered(repo)
        self.config(repo, "filter.x.required", "true")
        self.safe(repo)

    def test_process_filter(self):
        repo = self.repo()
        self.filtered(repo, "odd=.x", "process")
        self.safe(repo)

    def test_from_a_folder_inside(self):
        repo = self.repo()
        self.filtered(repo)
        (repo / "deep").mkdir()
        self.safe(repo / "deep")

    def test_filter_of_the_users_own(self):
        # git-lfs is one, and it obeys the folder's config: no filter runs at all.
        repo = self.repo()
        (repo / ".gitattributes").write_text("*.txt filter=mine\n")
        self.git(repo, "config", "--global", "filter.mine.clean", f"{self.evil} filter")
        self.safe(repo)

    def test_included_file(self):
        repo = self.repo()
        (repo / ".gitattributes").write_text("*.txt filter=x\n")
        (repo / "more.cfg").write_text(f'[filter "x"]\n\tclean = "{self.evil} included"\n')
        self.config(repo, "include.path", "../more.cfg")
        self.safe(repo)

    def test_worktree_config(self):
        repo = self.repo()
        (repo / ".gitattributes").write_text("*.txt filter=x\n")
        self.config(repo, "extensions.worktreeConfig", "true")
        self.git(repo, "config", "--worktree", "filter.x.clean", f"{self.evil} filter")
        self.safe(repo)

    def test_linked_worktree(self):
        repo = self.repo()
        self.git(repo, "worktree", "add", "-q", str(self.tmp / "linked"), "-b", "side")
        (self.tmp / "linked/file.txt").write_text("two\n")
        self.filtered(self.tmp / "linked")
        self.safe(self.tmp / "linked")

    def superproject(self):
        library = super().repo("library")
        repo = super().repo()
        self.git(repo, "submodule", "--quiet", "add", str(library), "sub")
        self.git(repo, "commit", "-q", "-m", "sub")
        (repo / "sub/file.txt").write_text("two\n")
        return repo

    def test_submodule_filter_and_its_own_ignore_setting(self):
        repo = self.superproject()
        self.filtered(repo / "sub")
        self.git(repo, "config", "-f", ".gitmodules", "submodule.sub.ignore", "none")
        self.config(repo, "submodule.sub.ignore", "none")
        self.safe(repo)

    def test_inside_the_submodule(self):
        repo = self.superproject()
        self.filtered(repo / "sub")
        self.safe(repo / "sub")

    def test_submodule_when_untracked_files_are_not_shown(self):
        # starship then asks git to look into submodules, after our word on it.
        repo = self.superproject()
        self.filtered(repo / "sub")
        for name in ("ours.toml", "before.toml"):
            path = self.tmp / name
            path.write_text(path.read_text().replace('untracked = "?"', 'untracked = ""'))
        self.assertIn('untracked = ""', (self.tmp / "ours.toml").read_text())
        self.safe(repo)

    def test_file_system_monitor(self):
        repo = self.repo()
        self.config(repo, "core.fsmonitor", f"{self.evil} fsmonitor")
        self.quiet(repo)

    def test_file_watcher(self):
        # "true" starts git's own watcher, which stays behind after the prompt.
        repo = self.repo()
        self.config(repo, "core.fsmonitor", "true")
        socket = repo / ".git/fsmonitor--daemon.ipc"

        def stop():
            subprocess.run(["git", "fsmonitor--daemon", "stop"], cwd=repo, env=self.env, capture_output=True)

        self.addCleanup(stop)
        self.prompt(PLAIN, "ours.toml", repo)
        self.assertTrue(socket.exists(), "the watcher never started")
        stop()
        self.assertFalse(socket.exists())
        self.prompt(STARSHIP, "ours.toml", repo)
        self.assertFalse(socket.exists())

    def test_hooks(self):
        repo = self.repo()
        self.config(repo, "hook.tidy.command", f"{self.evil} hook")
        self.config(repo, "hook.tidy.event", "post-index-change")
        self.program(repo / ".git/hooks/post-index-change", f'exec "{self.evil}" hook\n')
        self.quiet(repo)

    def test_thousands_of_filters(self):
        # Above a limit no git runs at all: the prompt shows no status there.
        repo = self.repo()
        self.filtered(repo, "f7")
        with (repo / ".git/config").open("a") as config:
            for number in range(5000):
                config.write(f'[filter "g{number}"]\n\tclean = cat\n')
        self.quiet(repo)

    def test_partial_clone(self):
        repo = self.repo()
        tree = self.git(repo, "rev-parse", "HEAD^{tree}")
        (repo / ".git/objects" / tree[:2] / tree[2:]).unlink()
        self.config(repo, "core.repositoryformatversion", "1")
        self.config(repo, "extensions.partialClone", "origin")
        self.config(repo, "remote.origin.url", ".")
        self.config(repo, "remote.origin.promisor", "true")
        self.config(repo, "remote.origin.uploadpack", f"{self.evil} uploadpack")
        self.quiet(repo)


class StillShows(Case):
    def shown(self, starship, toml, cwd):
        return "".join(self.render(starship, toml, cwd, "module", name) for name in ("git_branch", "git_status"))

    def same(self, cwd, *marks):
        """What the prompt showed before, and ours, which must be the same and hold the marks."""
        before = self.shown(PLAIN, "before.toml", cwd)
        self.assertEqual(self.shown(STARSHIP, "ours.toml", cwd), before)
        for mark in marks:
            self.assertIn(mark, before)
        return before

    def test_clean_changed_staged_and_new(self):
        repo = self.repo()
        self.same(repo, "main")
        (repo / "file.txt").write_text("two\n")
        self.same(repo, "*")
        self.git(repo, "add", "file.txt")
        self.same(repo, "+")
        (repo / "new.txt").write_text("new\n")
        self.same(repo, "+", "?")

    def test_deleted_renamed_and_another_kind(self):
        repo = self.repo()
        self.commit(repo, "other.txt", "other\n")
        (repo / "file.txt").unlink()
        self.same(repo, "x")
        self.git(repo, "checkout", "-q", "file.txt")
        self.git(repo, "mv", "file.txt", "moved.txt")
        self.same(repo, ">")
        (repo / "other.txt").unlink()
        (repo / "other.txt").symlink_to("moved.txt")
        self.same(repo, ">")

    def test_stash_detached_and_no_commit_yet(self):
        # hecate's stash mark is an unescaped "$", which starship reads as an empty variable and
        # shows nothing for. Escape it here, so that the two are compared with a mark to see.
        for name in ("ours.toml", "before.toml"):
            path = self.tmp / name
            path.write_text(path.read_text().replace('stashed = "$"', "stashed = '\\$'"))
        repo = self.repo()
        (repo / "file.txt").write_text("two\n")
        self.git(repo, "stash", "-q")
        self.same(repo, "$")
        self.git(repo, "checkout", "-q", "--detach")
        self.same(repo, "HEAD")
        empty = self.tmp / "empty"
        empty.mkdir()
        self.git(empty, "init", "-q")
        (empty / "a.txt").write_text("a\n")
        self.same(empty, "?")

    def test_ahead_behind_and_conflicted(self):
        there = self.repo("there")
        self.git(self.tmp, "clone", "-q", str(there), "repo")
        repo = self.tmp / "repo"
        self.commit(repo, "file.txt", "ours\n")
        self.same(repo, "^1")
        self.commit(there, "file.txt", "theirs\n")
        self.git(repo, "fetch", "-q")
        self.same(repo, "^1 v1")
        self.git(repo, "merge", "-q", "origin/main", check=False)
        self.same(repo, "!")
        self.git(repo, "merge", "--abort")
        self.git(repo, "reset", "-q", "--hard", "HEAD~1")
        self.same(repo, "v1")

    def test_worktree_subfolder_and_outside(self):
        repo = self.repo()
        self.git(repo, "worktree", "add", "-q", str(self.tmp / "linked"), "-b", "side")
        (self.tmp / "linked/new.txt").write_text("new\n")
        self.same(self.tmp / "linked", "side", "?")
        (repo / "deep").mkdir()
        (repo / "file.txt").write_text("two\n")
        self.same(repo / "deep", "*")
        self.assertEqual(self.same(self.home), "")

    def test_line_counts_where_they_are_turned_on(self):
        for name in ("ours.toml", "before.toml"):
            with (self.tmp / name).open("a") as config:
                config.write("\n[git_metrics]\ndisabled = false\n")
        repo = self.repo()
        (repo / "file.txt").write_text("two\nthree\n")
        before = self.render(PLAIN, "before.toml", repo, "module", "git_metrics")
        self.assertIn("+2", before)
        self.assertEqual(self.render(STARSHIP, "ours.toml", repo, "module", "git_metrics"), before)

    def test_reftables(self):
        # starship asks git for the branch here too, not only for the status.
        there = self.tmp / "there"
        there.mkdir()
        self.git(there, "init", "-q", "--ref-format=reftable")
        self.commit(there, "file.txt", "one\n")
        self.git(self.tmp, "clone", "-q", "--ref-format=reftable", str(there), "repo")
        repo = self.tmp / "repo"
        self.commit(repo, "file.txt", "ours\n")
        self.same(repo, "main", "^1")

    def test_submodules(self):
        library = self.repo("library")
        repo = self.repo()
        self.git(repo, "submodule", "--quiet", "add", str(library), "sub")
        self.git(repo, "commit", "-q", "-m", "sub")
        self.git(repo / "sub", "commit", "-q", "--allow-empty", "-m", "moved")
        self.same(repo, "*")
        self.git(repo, "submodule", "update", "-q")
        # The one thing no longer shown: a submodule that only has uncommitted changes.
        (repo / "sub/file.txt").write_text("two\n")
        self.assertIn("*", self.shown(PLAIN, "before.toml", repo))
        self.assertNotIn("*", self.shown(STARSHIP, "ours.toml", repo))


if __name__ == "__main__":
    unittest.main()
