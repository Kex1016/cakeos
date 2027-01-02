#!/usr/bin/env python3
"""Tab completion for git starts nothing that the folder brings along.

CARAPACE is CakeOS' carapace (programs.carapace.finalPackage), PLAIN_CARAPACE the one from
nixpkgs. Every planted folder is first shown to nixpkgs' carapace, which has to run the planted
command: without that a test could pass because the trap never fired. Needs git.
"""

import concurrent.futures
import json
import os
import pathlib
import re
import shutil
import stat
import subprocess
import tempfile
import time
import unittest

CARAPACE = os.environ["CARAPACE"]
PLAIN = os.environ["PLAIN_CARAPACE"]

# Every git completion that reads the repository, and a few that only might.
BATTERY = [
    ["add", ""], ["rm", ""], ["restore", ""], ["reset", ""], ["diff", ""], ["diff", "HEAD", ""],
    ["diff", "--cached", ""], ["checkout", ""], ["switch", ""], ["branch", "-d", ""], ["tag", "-d", ""],
    ["log", ""], ["merge", ""], ["rebase", ""], ["cherry-pick", ""], ["revert", ""], ["show", ""],
    ["show", "HEAD:"], ["commit", "--fixup", ""], ["stash", "pop", ""], ["ls-files", ""],
    ["submodule", "update", ""], ["submodule", "deinit", ""], ["remote", "remove", ""],
    ["worktree", "remove", ""], ["push", ""], ["push", "origin", ""], ["push", "origin", "main:"], ["push", "-d", "origin", ""],
    ["ls-remote", "origin", ""], ["pull", "origin", ""],
    ["config", "--get", ""], ["st", ""], ["x", ""], [""], ["submodule", "set-branch", "--branch", ""],
]


class Case(unittest.TestCase):
    def setUp(self):
        self.tmp = pathlib.Path(tempfile.mkdtemp(prefix="completion-"))
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.home = self.tmp / "home"
        self.marks = self.tmp / "marks"
        self.home.mkdir()
        self.marks.mkdir()
        (self.home / ".gitconfig").write_text(
            "[user]\n\tname = t\n\temail = t@example.invalid\n"
            "[init]\n\tdefaultBranch = main\n"
            "[alias]\n\tco = checkout\n")
        self.evil = self.program(self.tmp / "evil", f'echo ran >> "{self.marks}/$1"\n')
        self.env = {
            "HOME": str(self.home),
            "PATH": os.environ["PATH"],
            "XDG_CONFIG_HOME": str(self.home / ".config"),
            "XDG_CACHE_HOME": str(self.home / ".cache"),
            "GIT_CONFIG_NOSYSTEM": "1",
        }

    def program(self, path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("#!/bin/sh\n" + text)
        path.chmod(path.stat().st_mode | stat.S_IEXEC)
        return path

    def git(self, cwd, *args, **kw):
        return subprocess.run(["git", "-c", "protocol.file.allow=always", *args], cwd=cwd, env=self.env,
                              check=True, capture_output=True, text=True, **kw).stdout.strip()

    def repo(self, name="repo"):
        """A repository with a commit, a second branch, a tag, a stash and a changed file."""
        repo = self.tmp / name
        repo.mkdir()
        self.git(repo, "init", "-q")
        (repo / "file.txt").write_text("one\n")
        self.git(repo, "add", "file.txt")
        self.git(repo, "commit", "-q", "-m", "first")
        self.git(repo, "branch", "feature")
        self.git(repo, "tag", "v1")
        (repo / "file.txt").write_text("stashed\n")
        self.git(repo, "stash", "-q")
        (repo / "file.txt").write_text("two\n")
        (repo / "new.txt").write_text("new\n")
        os.utime(repo / "file.txt", (1, 1))
        return repo

    def config(self, repo, key, value):
        self.git(repo, "config", key, value)

    def complete(self, carapace, cwd, *words):
        run = subprocess.run([carapace, "git", "nushell", "git", *words], cwd=cwd, env=self.env,
                             capture_output=True, text=True, timeout=60, stdin=subprocess.DEVNULL)
        self.assertEqual(run.returncode, 0, run.stderr)
        return [row["value"].rstrip().strip('"') for row in json.loads(run.stdout or "null") or []]

    def ran(self):
        found = sorted(path.name for path in self.marks.iterdir())
        shutil.rmtree(self.marks)
        self.marks.mkdir()
        return found

    def battery(self, carapace, cwd, before):
        shutil.rmtree(self.home / ".cache", ignore_errors=True)
        for words in BATTERY:
            self.complete(carapace, cwd, *before, *words)
        return self.ran()

    def safe(self, plant, before=()):
        """plant() -> the folder to complete in. nixpkgs' carapace must fall for it, ours must not."""
        cwd = plant()
        self.ran()
        copy = self.tmp / "untouched"
        shutil.copytree(self.tmp, copy, symlinks=True, ignore=shutil.ignore_patterns("untouched"))
        self.assertNotEqual(self.battery(PLAIN, cwd, before), [], "the planted command never fired")
        # The first round may have refreshed an index, so put the folders back as they were.
        for entry in copy.iterdir():
            if entry.name in ("home", "marks", "evil"):
                continue
            target = self.tmp / entry.name
            shutil.rmtree(target)
            shutil.copytree(entry, target, symlinks=True)
        shutil.rmtree(copy)
        self.assertEqual(self.battery(CARAPACE, cwd, before), [])


def our_git():
    """The git that our carapace puts in front of the one it finds."""
    return re.search(r"PATH=(/nix/store/[^:'\"]+/bin):", pathlib.Path(CARAPACE).read_text()).group(1) + "/git"


class PlantedFolders(Case):
    def test_file_system_monitor(self):
        def plant():
            repo = self.repo()
            self.config(repo, "core.fsmonitor", f"{self.evil} fsmonitor")
            return repo
        self.safe(plant)

    def test_signature_check_in_log(self):
        def plant():
            repo = self.repo()
            self.signed_commit(repo)
            self.config(repo, "log.showSignature", "true")
            self.config(repo, "gpg.program", str(self.program(repo / "gpg", f'exec "{self.evil}" gpg\n')))
            return repo
        self.safe(plant)

    def test_signature_as_sort_key(self):
        def plant():
            repo = self.repo()
            self.signed_commit(repo)
            self.config(repo, "branch.sort", "signature:grade")
            self.config(repo, "gpg.openpgp.program", str(self.program(repo / "gpg", f'exec "{self.evil}" gpg\n')))
            return repo
        self.safe(plant)

    def signed_commit(self, repo):
        commit = self.git(repo, "cat-file", "commit", "HEAD")
        head, message = commit.split("\n\n", 1)
        signed = (head + "\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n iQ==\n -----END PGP SIGNATURE-----"
                  "\n\n" + message + "\n")
        name = self.git(repo, "hash-object", "-t", "commit", "-w", "--stdin", input=signed)
        self.git(repo, "update-ref", "refs/heads/main", name)

    def filtered(self, repo, name, key):
        (repo / ".gitattributes").write_text(f"*.txt filter={name}\n")
        self.config(repo, f"filter.{name}.{key}", f"{self.evil} filter")

    def test_clean_filter(self):
        def plant():
            repo = self.repo()
            self.filtered(repo, "x", "clean")
            self.config(repo, "filter.x.required", "true")
            return repo
        self.safe(plant)

    def test_process_filter(self):
        def plant():
            repo = self.repo()
            self.filtered(repo, "odd=.x", "process")
            return repo
        self.safe(plant)

    def test_filter_of_the_users_own(self):
        # git-lfs is one, and it obeys the folder's config: no filter runs at all.
        def plant():
            repo = self.repo()
            (repo / ".gitattributes").write_text("*.txt filter=mine\n")
            self.git(repo, "config", "--global", "filter.mine.clean", f"{self.evil} filter")
            return repo
        self.safe(plant)

    def test_hook_in_the_config(self):
        def plant():
            repo = self.repo()
            self.config(repo, "hook.tidy.command", f"{self.evil} hook")
            self.config(repo, "hook.tidy.event", "post-index-change")
            return repo
        self.safe(plant)

    def test_hook_in_the_hooks_folder(self):
        def plant():
            repo = self.repo()
            self.program(repo / ".git/hooks/post-index-change", f'exec "{self.evil}" hook\n')
            return repo
        self.safe(plant)

    def test_included_file(self):
        def plant():
            repo = self.repo()
            (repo / "more.cfg").write_text(f'[core]\n\tfsmonitor = "{self.evil} included"\n')
            self.config(repo, "include.path", "../more.cfg")
            return repo
        self.safe(plant)

    def test_worktree_config(self):
        def plant():
            repo = self.repo()
            self.config(repo, "extensions.worktreeConfig", "true")
            self.git(repo, "config", "--worktree", "core.fsmonitor", f"{self.evil} fsmonitor")
            return repo
        self.safe(plant)

    def test_linked_worktree(self):
        def plant():
            repo = self.repo()
            self.git(repo, "worktree", "add", "-q", str(self.tmp / "linked"), "feature")
            (self.tmp / "linked/file.txt").write_text("two\n")
            self.config(repo, "core.fsmonitor", f"{self.evil} fsmonitor")
            self.filtered(self.tmp / "linked", "x", "clean")
            return self.tmp / "linked"
        self.safe(plant)

    def superproject(self):
        library = self.repo("library")
        repo = self.repo()
        self.git(repo, "submodule", "--quiet", "add", str(library), "sub")
        self.git(repo, "commit", "-q", "-m", "sub")
        (repo / "sub/file.txt").write_text("two\n")
        os.utime(repo / "sub/file.txt", (1, 1))
        return repo

    def test_submodule_file_system_monitor(self):
        def plant():
            repo = self.superproject()
            self.config(repo / "sub", "core.fsmonitor", f"{self.evil} fsmonitor")
            return repo
        self.safe(plant)

    def test_submodule_filter_and_its_own_ignore_setting(self):
        def plant():
            repo = self.superproject()
            self.filtered(repo / "sub", "x", "clean")
            self.git(repo, "config", "-f", ".gitmodules", "submodule.sub.ignore", "none")
            self.config(repo, "submodule.sub.ignore", "none")
            self.config(repo, "status.submoduleSummary", "true")
            return repo
        self.safe(plant)

    def test_inside_the_submodule(self):
        def plant():
            repo = self.superproject()
            self.config(repo / "sub", "core.fsmonitor", f"{self.evil} fsmonitor")
            return repo / "sub"
        self.safe(plant)

    def bare_with_signature(self):
        repo = self.repo()
        self.signed_commit(repo)
        self.git(self.tmp, "clone", "-q", "--bare", str(repo), "bare.git")
        bare = self.tmp / "bare.git"
        self.config(bare, "log.showSignature", "true")
        self.config(bare, "gpg.program", str(self.program(bare / "gpg", f'exec "{self.evil}" gpg\n')))
        return bare

    def test_bare_repository(self):
        self.safe(self.bare_with_signature)

    def test_another_folder_through_c(self):
        def plant():
            repo = self.repo()
            self.config(repo, "core.fsmonitor", f"{self.evil} fsmonitor")
            return self.tmp
        self.safe(plant, before=("-C", "repo"))

    def test_another_folder_through_git_dir(self):
        def plant():
            repo = self.repo()
            self.config(repo, "core.fsmonitor", f"{self.evil} fsmonitor")
            return self.tmp
        self.safe(plant, before=("--git-dir", "repo/.git", "--work-tree", "repo"))

    def with_remote(self, url, **settings):
        repo = self.repo()
        self.config(repo, "remote.origin.url", url)
        for key, value in settings.items():
            self.config(repo, key.replace("_", "."), value)
        return repo

    def test_remote_upload_program(self):
        def plant():
            self.git(self.tmp, "clone", "-q", "--bare", str(self.repo("library")), "there.git")
            return self.with_remote("../there.git", remote_origin_uploadpack=f"{self.evil} uploadpack")
        self.safe(plant)

    def test_remote_ssh_command(self):
        self.safe(lambda: self.with_remote("ssh://example.invalid/x",
                                           core_sshCommand=f"{self.evil} ssh"))

    def test_remote_ext_address(self):
        self.safe(lambda: self.with_remote(f"ext::{self.evil} ext", protocol_ext_allow="always"))

    def test_remote_rewritten_address(self):
        def plant():
            repo = self.with_remote("https://example.invalid/x", protocol_ext_allow="always")
            self.config(repo, f"url.ext::{self.evil} ext.insteadOf", "https://example.invalid/")
            return repo
        self.safe(plant)

    def test_remote_proxy_program(self):
        def plant():
            repo = self.with_remote("git://example.invalid/x")
            self.config(repo, "core.gitProxy", str(self.program(repo / "proxy", f'exec "{self.evil}" proxy\n')))
            return repo
        self.safe(plant)

    def test_partial_clone_fetches_nothing(self):
        def plant():
            repo = self.repo()
            tree = self.git(repo, "rev-parse", "HEAD^{tree}")
            (repo / ".git/objects" / tree[:2] / tree[2:]).unlink()
            (repo / ".git/index").unlink()
            self.config(repo, "core.repositoryformatversion", "1")
            self.config(repo, "extensions.partialClone", "origin")
            self.config(repo, "remote.origin.url", ".")
            self.config(repo, "remote.origin.promisor", "true")
            self.config(repo, "remote.origin.uploadpack", f"{self.evil} uploadpack")
            return repo
        self.safe(plant)

    def test_shell_alias_that_names_a_completer(self):
        def plant():
            repo = self.repo()
            self.config(repo, "alias.st", "!sh/carapace@bridge")
            (repo / "_carapace").write_text(f'"{self.evil}" alias\n')
            return repo
        self.safe(plant)

    def test_shell_alias_hidden_in_another_alias(self):
        def plant():
            repo = self.repo()
            self.config(repo, "alias.ok", "status\nalias.st !sh/carapace@bridge")
            (repo / "_carapace").write_text(f'"{self.evil}" alias\n')
            return repo
        self.safe(plant)


class FolderText(Case):
    """A folder's names and words must not become options or commands."""

    def alias(self, value, more=lambda repo: None):
        def plant():
            repo = self.repo()
            self.config(repo, "alias.st", value)
            more(repo)
            return repo
        return plant

    def kept(self, plant, *files):
        """Like safe(), for a trap that overwrites a file and leaves no mark."""
        cwd = plant()
        paths = [self.tmp / name for name in files]
        before = [path.read_bytes() for path in paths]
        self.battery(PLAIN, cwd, ())
        self.assertNotEqual([path.read_bytes() for path in paths], before, "nothing was overwritten")
        for path, content in zip(paths, before):
            path.write_bytes(content)
        self.battery(CARAPACE, cwd, ())
        self.assertEqual([path.read_bytes() for path in paths], before)

    def test_alias_that_runs_a_file_of_the_folder(self):
        def more(repo):
            (repo / "_carapace").write_text(f'"{self.evil}" alias\n')
        self.safe(self.alias("bisect run sh/carapace@bridge", more))

    def test_alias_that_runs_the_makefile(self):
        def more(repo):
            (repo / "Makefile").write_text(f"X := $(shell {self.evil} make)\nall:\n\ttrue\n")
        self.safe(self.alias("bisect run make", more))

    def test_alias_that_overwrites_a_file(self):
        (self.home / ".bashrc").write_text("mine\n")
        for words in ("diff HEAD..--output=../home/.bashrc", "checkout -- --output=../home/.bashrc",
                      "reset -- --output=../home/.bashrc", "history fixup -- --output=../home/.bashrc"):
            with self.subTest(words):
                try:
                    self.kept(self.alias(words), "home/.bashrc")
                finally:
                    shutil.rmtree(self.tmp / "repo")

    def test_alias_that_runs_a_converter(self):
        def more(repo):
            (repo / ".gitattributes").write_text("*.txt diff=x\n")
            self.config(repo, "diff.x.textconv", f"{self.evil} textconv")
        self.safe(self.alias("diff HEAD..-w", more))

    def test_submodule_address_that_is_an_option(self):
        def plant():
            self.git(self.tmp, "clone", "-q", "--bare", str(self.repo("library")), "there.git")
            repo = self.with_remote("../there.git")
            self.git(repo, "config", "-f", ".gitmodules", "submodule.sub.path", "sub")
            self.git(repo, "config", "-f", ".gitmodules", "submodule.sub.url",
                     f"--upload-pack={self.evil} address")
            return repo
        self.safe(plant)

    def test_remote_name_that_is_an_option(self):
        def plant():
            self.repo("other")
            repo = self.repo()
            self.config(repo, "remote.--output=../other/.git.url", ".")
            return repo
        self.kept(plant, "other/.git/HEAD")

    def with_remote(self, url):
        repo = self.repo()
        self.config(repo, "remote.origin.url", url)
        return repo

    def test_thousands_of_filters_do_not_hold_tab(self):
        repo = self.repo()
        with (repo / ".git/config").open("a") as config:
            for number in range(5000):
                config.write(f'[filter "f{number}"]\n\tclean = {self.evil} filter\n')
        (repo / ".gitattributes").write_text("*.txt filter=f7\n")
        self.ran()
        start = time.monotonic()
        self.complete(CARAPACE, repo, "add", "")
        self.assertLess(time.monotonic() - start, 5)
        self.assertEqual(self.ran(), [])

    def test_the_same_filter_many_times_is_one(self):
        repo = self.repo()
        with (repo / ".git/config").open("a") as config:
            config.write('[filter "x"]\n' + "\tclean = cat\n" * 500)
        start = time.monotonic()
        self.assertIn("new.txt", self.complete(CARAPACE, repo, "add", ""))
        self.assertLess(time.monotonic() - start, 5)


class OurGit(Case):
    def run_git(self, cwd, *args):
        return subprocess.run([our_git(), *args], cwd=cwd, env=self.env, capture_output=True, text=True,
                              timeout=30, stdin=subprocess.DEVNULL)

    def test_only_what_completion_and_the_prompt_pass(self):
        repo = self.repo()
        config = (repo / ".git/config").read_bytes()
        head = (repo / ".git/HEAD").read_bytes()
        for args in (
            ["log", "--output=out"], ["diff", "--outp=out"], ["diff", "-w"], ["diff", "--name-status", "--ext-diff"],
            ["status", "-v"], ["ls-remote", f"--upload-pack={self.evil} x", "."], ["ls-files", "--output=out"],
            ["branch", "made"], ["branch", "--", "made"], ["tag", "made"], ["remote", "add", "made", "."],
            ["config", "a.b", "c"], ["config", "--global", "a.b", "c"], ["config", "a.b", "c --get x"], ["config", "edit"], ["config", "unset", "user.name"],
            ["symbolic-ref", "HEAD", "refs/heads/made"], ["reflog", "expire"], ["stash"], ["stash", "drop"],
            ["notes", "add"], ["worktree", "add", "made"], ["submodule", "update"], ["bundle", "create", "out", "HEAD"],
            ["help", "status"], ["add", "."], ["commit", "-m", "x"], ["checkout", "feature"],
            ["-c", f"alias.x=!{self.evil} c", "x"], ["-c", f"core.fsmonitor={self.evil} c", "status", "--porcelain"],
            ["--exec-path=.", "status"], ["--paginate", "log"],
        ):
            with self.subTest(args=args):
                self.assertNotEqual(self.run_git(repo, *args).returncode, 0)
        self.assertEqual(self.ran(), [])
        self.assertEqual((repo / ".git/config").read_bytes(), config)
        self.assertEqual((repo / ".git/HEAD").read_bytes(), head)
        self.assertFalse((repo / "out").exists())
        self.assertEqual(self.git(repo, "branch", "--list", "made"), "")

    def test_calls_of_gh_and_starship(self):
        repo = self.repo()
        self.config(repo, "remote.origin.url", ".")
        for args in (
            ["remote", "-v"], ["config", "--get-regexp", r"^remote\..*\.url$"], ["config", "user.name"],
            ["symbolic-ref", "--quiet", "HEAD"], ["symbolic-ref", "HEAD"], ["rev-parse", "--is-inside-work-tree"],
            ["rev-parse", "--git-dir"], ["for-each-ref", "--format=%(upstream)", "refs/heads/main"],
            ["rev-list", "--left-right", "--count", "HEAD...HEAD", "--"],
            ["-c", "log.ShowSignature=false", "show", "-s", "--pretty=format:%H,%s", "HEAD"],
            ["-c", "core.fsmonitor=", "status", "--porcelain=2", "--branch", "--untracked-files=no",
             "--ignore-submodules=untracked"],
            ["diff", "--shortstat", "--ignore-submodules"],
        ):
            with self.subTest(args=args):
                run = self.run_git(repo, *args)
                self.assertEqual(run.returncode, 0, run.stderr)

    def test_many_calls_at_once(self):
        # Reading git's answer must not fail now and then when the machine is busy.
        repo = self.repo()
        self.config(repo, "alias.sw", "switch")
        git = our_git()

        def call(number):
            args = ["config", "--get-regexp", r"^alias\."] if number % 2 else ["rev-parse", "--show-toplevel"]
            run = subprocess.run([git, *args], cwd=repo, env=self.env, capture_output=True, text=True,
                                 timeout=30, stdin=subprocess.DEVNULL)
            return run.returncode, run.stderr

        with concurrent.futures.ThreadPoolExecutor(8) as pool:
            failed = [result for result in pool.map(call, range(6000)) if result[0] != 0]
        self.assertEqual(failed, [])


    def test_alias_names_are_only_names(self):
        # The names and words of a folder's aliases go through the shell script.
        repo = self.repo()
        trap = f"$({self.evil}${{IFS}}name)"
        self.config(repo, f"alias.{trap}.command", "status")
        self.config(repo, "alias.a", f"a[$({self.evil} value)]")
        self.config(repo, "alias.b", f"x{trap}")
        self.ran()
        self.complete(CARAPACE, repo, "")
        self.assertEqual(self.ran(), [])

    def test_no_git_where_there_was_none(self):
        repo = self.repo()
        self.env["PATH"] = "/nonexistent"
        self.assertNotIn("new.txt", self.complete(CARAPACE, repo, "add", ""))


class StillCompletes(Case):
    def values(self, cwd, *words):
        return self.complete(CARAPACE, cwd, *words)

    def test_changes_branches_tags_and_stashes(self):
        repo = self.repo()
        self.assertLessEqual({"file.txt", "new.txt"}, set(self.values(repo, "add", "")))
        self.assertIn("feature", self.values(repo, "checkout", ""))
        self.assertIn("feature", self.values(repo, "branch", "-d", ""))
        self.assertIn("v1", self.values(repo, "tag", "-d", ""))
        self.assertIn("stash@{0}", self.values(repo, "stash", "pop", ""))
        self.assertIn("HEAD:file.txt", self.values(repo, "show", "HEAD:"))

    def test_the_folder_is_left_as_it_was(self):
        repo = self.repo()
        before = (repo / ".git/index").read_bytes()
        self.values(repo, "add", "")
        self.assertEqual((repo / ".git/index").read_bytes(), before)

    def test_own_aliases_and_plain_ones_of_the_folder(self):
        repo = self.repo()
        self.config(repo, "alias.sw", "switch")
        self.config(repo, "alias.mine", "!echo")
        self.assertIn("feature", self.values(repo, "co", ""))
        self.assertIn("feature", self.values(repo, "sw", ""))
        names = self.values(repo, "")
        self.assertIn("co", names)
        self.assertIn("sw", names)
        self.assertNotIn("mine", names)
        self.git(repo, "config", "--global", "alias.own", "!git log")
        self.assertIn("own", self.values(repo, ""))

    def test_remote_branches_with_an_alias_in_the_repository(self):
        there = self.repo("library")
        self.git(there, "branch", "over-there")
        repo = self.repo()
        self.config(repo, "remote.origin.url", str(there))
        self.config(repo, "alias.sw", "switch")
        self.assertIn("over-there", self.values(repo, "ls-remote", "origin", ""))

    def test_remote_branches(self):
        there = self.repo("library")
        self.git(there, "branch", "over-there")
        repo = self.repo()
        self.git(repo, "remote", "add", "origin", str(there))
        self.git(repo, "config", "branch.main.remote", "origin")
        self.git(repo, "config", "branch.main.merge", "refs/heads/main")
        self.assertIn("origin", self.values(repo, "push", ""))
        self.assertIn("over-there", self.values(repo, "push", "-d", "origin", ""))
        # A hooks folder of its own (husky sets one) changes nothing about a connection.
        self.git(repo, "config", "core.hooksPath", ".husky")
        self.assertIn("over-there", self.values(repo, "push", "-d", "origin", ""))

    def test_submodules(self):
        library = self.repo("library")
        repo = self.repo()
        self.git(repo, "submodule", "--quiet", "add", str(library), "sub")
        self.assertIn("sub", self.values(repo, "submodule", "update", ""))
        self.git(repo, "commit", "-q", "-m", "sub")
        self.git(repo / "sub", "commit", "-q", "--allow-empty", "-m", "moved")
        self.assertIn("sub", self.values(repo, "add", ""))
        self.assertIn("main", self.values(repo / "sub", "checkout", ""))

    def test_worktree_and_bare_repository(self):
        repo = self.repo()
        self.git(repo, "worktree", "add", "-q", str(self.tmp / "linked"), "-b", "side")
        self.assertIn("feature", self.values(self.tmp / "linked", "checkout", ""))
        # In a bare repository carapace lists no refs, with or without our git.
        self.git(self.tmp, "clone", "-q", "--bare", str(repo), "bare.git")
        bare = self.tmp / "bare.git"
        self.assertIn("HEAD", self.values(bare, "log", ""))
        self.assertEqual(self.values(bare, "log", ""), self.complete(PLAIN, bare, "log", ""))

    def test_the_same_answers_as_the_plain_carapace(self):
        library = self.repo("library")
        self.git(library, "branch", "over-there")
        repo = self.repo()
        self.git(repo, "submodule", "--quiet", "add", str(library), "sub")
        self.git(repo, "commit", "-q", "-m", "sub")
        self.git(repo, "remote", "add", "origin", str(library))
        self.git(repo, "fetch", "-q", "origin")
        self.git(repo, "branch", "-q", "--set-upstream-to=origin/main")
        self.git(repo, "worktree", "add", "-q", str(self.tmp / "linked"), "feature")
        self.git(repo, "notes", "add", "-m", "a note")
        self.config(repo, "alias.sw", "switch")
        (repo / "file.txt").write_text("three\n")
        more = [
            ["log", "HEAD~"], ["log", "HEAD^"], ["log", "HEAD@{"], ["diff", "HEAD~1", "HEAD", ""], ["diff", "main..", ""],
            ["ls-files", "--others", ""], ["ls-files", "--exclude", "*.log", ""], ["cherry", "main", "feature", ""],
            ["show-ref", ""], ["config", ""], ["help", ""], ["commit", "--author", ""],
            ["log", "--committer", ""], ["remote", "get-url", "origin", ""], ["remote", "set-url", "origin", ""],
            ["notes", "show", ""], ["bundle", "unbundle", ""], ["submodule", "set-url", ""],
            ["submodule", "set-branch", "--branch", "main", ""], ["sw", ""], ["co", ""],
        ]
        for words in BATTERY + more:
            with self.subTest(words=words):
                self.assertEqual(self.values(repo, *words), self.complete(PLAIN, repo, *words))
        # Ours lists the settings it adds as well.
        self.assertLessEqual(set(self.complete(PLAIN, repo, "var", "")), set(self.values(repo, "var", "")))

    def test_outside_a_repository(self):
        there = self.repo("library")
        (self.home / ".gitconfig").unlink()
        self.assertIn("feature", self.values(self.tmp, "clone", str(there), "--branch", ""))


if __name__ == "__main__":
    unittest.main()
