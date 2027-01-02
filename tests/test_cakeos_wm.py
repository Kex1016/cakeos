#!/usr/bin/env python3
"""scripts/cakeos-wm against stand-ins for sudo, nix, systemd and the system.

Nothing is built, stopped or activated. Needs nu and rsync.
"""

import os
import pathlib
import shutil
import stat
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
WM = ROOT / "scripts/cakeos-wm"

SUDO = r'''#!/usr/bin/env bash
args=()
for a in "$@"; do
    case $a in --preserve-env=*|--chown=*) ;; *) args+=("$a") ;; esac
done
exec "${args[@]}"
'''

NIX = r'''#!/usr/bin/env bash
case "$*" in
    *"--expr"*) echo '[{"name":"hecate","description":"h"},{"name":"plasma","description":"p"}]' ;;
    *"state.nix"*) echo '{"hecate":{"paths":[],"dconf":[]},"plasma":{"paths":[],"dconf":[]}}' ;;
    *"nix.settings"*) echo '{"substituters":[],"keys":[]}' ;;
    build*)
        while [ $# -gt 0 ]; do [ "$1" = --out-link ] && link=$2; shift; done
        ln -sfn "$SYSTEM" "$link"
        echo "$SYSTEM" ;;
esac
'''


def program(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    path.chmod(path.stat().st_mode | stat.S_IEXEC)


class Machine:
    def __init__(self, tmp, **stubs):
        self.tmp = pathlib.Path(tmp)
        self.home = self.tmp / "home"
        self.installed = self.tmp / "etc-cakeos"
        self.backup = self.tmp / "previous"
        self.temp = self.tmp / "tmp"
        for d in (self.home, self.installed / "gen", self.temp,
                  self.installed / "modules/desktops"):
            d.mkdir(parents=True, exist_ok=True)
        (self.installed / "gen/cakeos.nix").write_text('{\n  desktop = "hecate";\n}\n')
        (self.installed / "modules/desktops/state.nix").write_text("{}\n")
        (self.installed / "marker").write_text("old\n")
        self.system = self.tmp / "system"
        program(self.system / "bin/switch-to-configuration", "#!/bin/sh\nexit 0\n")
        (self.system / "etc/cakeos").mkdir(parents=True)
        (self.system / "etc/cakeos/desktop").write_text("plasma\n")
        bin = self.tmp / "bin"
        quiet = "#!/bin/sh\nexit 0\n"
        for name, text in {
            "sudo": SUDO, "nix": NIX, "dconf": quiet, "dbus-run-session": quiet,
            "id": "#!/bin/sh\n[ \"$1\" = -un ] && echo me || echo 1000\n",
            "systemd-run": "#!/bin/sh\necho 'unit already exists' >&2\nexit 1\n",
            "systemctl": quiet, "loginctl": quiet, "nix-env": quiet, "runuser": quiet,
            "sleep": quiet,
            "getent": f"#!/bin/sh\necho me:x:1000:1000::{self.home}:/bin/sh\n",
            **stubs,
        }.items():
            program(bin / name, text)
        self.env = dict(
            os.environ,
            PATH=f"{bin}:{os.environ['PATH']}",
            HOME=str(self.home),
            TMPDIR=str(self.temp),
            XDG_CURRENT_DESKTOP="hecate",
            CAKEOS_FLAKE=str(self.installed),
            CAKEOS_WM_BACKUP=str(self.backup),
            CAKEOS_WM_LOG=str(self.tmp / "log"),
            SYSTEM=str(self.system),
        )

    def run(self, *args, **env):
        return subprocess.run([shutil.which("nu"), str(WM), *args],
                              env={**self.env, **env}, input="n\n",
                              capture_output=True, text=True, timeout=120)

    def staging(self):
        return list(self.temp.glob("cakeos-wm.*"))

    def system_link(self):
        return self.home / ".local/state/cakeos/desktops/.system"


class Switch(unittest.TestCase):
    def test_a_failed_handover_leaves_the_installed_cakeos_alone(self):
        with tempfile.TemporaryDirectory() as tmp:
            m = Machine(tmp)
            run = m.run("switch", "plasma", "--no-update", "--yes")
            self.assertNotEqual(run.returncode, 0, run.stdout + run.stderr)
            self.assertIn("unit already exists", run.stderr)
            self.assertFalse((m.installed / "gen/overrides/desktop.nix").exists())
            self.assertEqual(m.staging(), [])
            self.assertFalse(m.system_link().is_symlink())

    def test_nothing_stays_behind_when_nothing_is_switched(self):
        cases = {
            "cancelled": (("switch", "plasma", "--no-update"), {}),
            "already running": (("switch", "hecate", "--no-update"), {}),
            "build failed": (("switch", "plasma", "--no-update"),
                             {"nix": NIX.replace('echo "$SYSTEM" ;;', "exit 1 ;;")}),
            "unknown desktop": (("switch", "kde", "--no-update"), {}),
        }
        for name, (args, stubs) in cases.items():
            with self.subTest(name), tempfile.TemporaryDirectory() as tmp:
                m = Machine(tmp, **stubs)
                run = m.run(*args)
                self.assertEqual(m.staging(), [], run.stdout + run.stderr)
                self.assertFalse(m.system_link().is_symlink())

    def test_a_failed_clone_leaves_no_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            m = Machine(tmp, git="#!/bin/sh\nexit 128\n")
            run = m.run("switch", "plasma")
            self.assertNotEqual(run.returncode, 0, run.stdout + run.stderr)
            self.assertEqual(m.staging(), [], run.stdout + run.stderr)

    def test_a_backup_that_cannot_be_written_is_said_and_cleaned_up(self):
        with tempfile.TemporaryDirectory() as tmp:
            m = Machine(tmp)
            m.backup.write_text("a file where the folder belongs\n")
            m.backup = m.backup / "previous"
            m.env["CAKEOS_WM_BACKUP"] = str(m.backup)
            run = self.apply(m)
            self.assertNotEqual(run.returncode, 0, run.stdout + run.stderr)
            self.assertEqual((m.installed / "marker").read_text(), "old\n")
            self.assertEqual(m.staging(), [])
            self.assertIn("backup", (m.tmp / "log").read_text())

    def apply(self, m):
        staged = m.temp / "cakeos-wm.abc/flake"
        shutil.copytree(m.installed, staged)
        (staged / "marker").write_text("newer\n")
        (staged / "gen/overrides").mkdir()
        (staged / "gen/overrides/desktop.nix").write_text("{ }\n")
        return m.run("apply", "--user", "me", "--from", "hecate", "--to", "plasma",
                     "--system", str(m.system), "--dconf", "dconf",
                     "--dbus-run", str(m.tmp / "bin/dbus-run-session"),
                     "--rsync", shutil.which("rsync"), "--staged", str(staged))

    def test_root_installs_the_staged_copy(self):
        with tempfile.TemporaryDirectory() as tmp:
            m = Machine(tmp)
            run = self.apply(m)
            self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
            self.assertEqual((m.installed / "marker").read_text(), "newer\n")
            self.assertTrue((m.installed / "gen/overrides/desktop.nix").exists())
            self.assertEqual((m.backup / "marker").read_text(), "old\n")
            self.assertEqual(m.staging(), [])

    def test_a_failed_activation_brings_the_old_copy_back(self):
        with tempfile.TemporaryDirectory() as tmp:
            m = Machine(tmp)
            program(m.system / "bin/switch-to-configuration", "#!/bin/sh\nexit 1\n")
            run = self.apply(m)
            self.assertEqual((m.installed / "marker").read_text(), "old\n",
                             run.stdout + run.stderr)


class Stash(unittest.TestCase):
    def test_an_entry_that_holds_the_stash_is_skipped(self):
        for entry in (".local", ".local/state/", ".local/*", "./.local/state/cakeos"):
            with self.subTest(entry), tempfile.TemporaryDirectory() as tmp:
                m = Machine(tmp)
                config = m.home / ".config/cakeos"
                config.mkdir(parents=True)
                (config / "wm.toml").write_text(
                    f'[dotfiles]\nshared = ["{entry}", ".config/kept"]\n')
                (m.home / ".config/kept").write_text("mine\n")
                (m.home / ".local/state/cakeos").mkdir(parents=True)
                run = m.run("stash", "hecate")
                self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
                self.assertIn("stash", run.stdout)
                stashed = m.home / ".local/state/cakeos/desktops/hecate/home/.config/kept"
                self.assertEqual(stashed.read_text(), "mine\n")


if __name__ == "__main__":
    unittest.main()
