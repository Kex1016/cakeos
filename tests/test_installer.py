#!/usr/bin/env python3
"""The installers' shared backend and the text installer on top of it.

Nothing is partitioned, connected or rebooted: every tool that would do it is a
stand-in on PATH. Needs bash, jq and nix.
"""

import json
import os
import pathlib
import stat
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
TUI = ROOT / "systems/installer/install-tui.sh"
BACKEND = ROOT / "systems/installer/backend.sh"

# Says what it was given, picks the first of everything and agrees, except to
# rebooting.
GUM = r'''#!/usr/bin/env bash
sub=$1; shift
case $sub in
    style) printf '%s\n' "${@: -1}" ;;
    confirm) case "$*" in *"Reboot now"*) exit 1 ;; esac ;;
    spin) while [ "$1" != -- ]; do shift; done; shift; "$@" ;;
    filter) head -n1 ;;
    input)
        header= value= password=
        while [ $# -gt 0 ]; do
            case $1 in
                --header) header=$2; shift ;;
                --value) value=$2; shift ;;
                --password) password=1 ;;
            esac
            shift
        done
        if [ -n "$password" ]; then echo hunter2; else echo "$value"; fi ;;
    choose)
        many=
        while [ $# -gt 0 ]; do
            case $1 in
                --no-limit) many=1; shift ;;
                --header|--height|--selected) shift 2 ;;
                *) break ;;
            esac
        done
        if [ -n "$many" ]; then echo; else echo "$1"; fi ;;
esac
'''

# A backend that records what it is asked.
FAKE_BACKEND = r'''#!/usr/bin/env bash
echo "$*" >> "$CALLS"
case $1 in
    online) exit 1 ;;
    wifi-scan) echo "Home Net" ;;
    wifi-connect) cat > "$CALLS.password" ;;
    disks) echo '[{"path":"/dev/fake","size":"1T","model":"A Disk"}]' ;;
    desktops) echo '[{"name":"hecate","description":"The one"}]' ;;
    mainframe) ;;
    kernel) echo "${PC_KERNEL:-}" ;;
    timezones) echo "Europe/Budapest" ;;
    ram-gb) echo 32 ;;
    swap-default) echo 24G ;;
    install) cp "$2" "$CALLS.answers" ;;
esac
'''


def program(path, text):
    path.write_text(text)
    path.chmod(path.stat().st_mode | stat.S_IEXEC)


class TextInstaller(unittest.TestCase):
    def test_offers_this_pcs_own_kernel_first(self):
        answers, said = self.install(PC_KERNEL="cachyos-v3")
        self.assertEqual(answers["kernel"], "cachyos-v3")
        self.assertIn("This looks like the Mainframe PC", said)

    def test_says_nothing_of_it_on_another_pc(self):
        answers, said = self.install()
        self.assertEqual(answers["kernel"], "latest")
        self.assertNotIn("Mainframe PC", said)

    def test_asks_the_backend_for_everything(self):
        self.install()

    def install(self, **extra):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = pathlib.Path(tmp)
            stubs = tmp / "bin"
            stubs.mkdir()
            program(stubs / "gum", GUM)
            program(stubs / "backend", FAKE_BACKEND)
            # Never the real ones, whatever the script does.
            for name in ("reboot", "clear", "tput", "ping", "iw", "iwlist",
                         "lsblk", "udevadm", "wpa_supplicant", "ip"):
                program(stubs / name, "#!/bin/sh\nexit 1\n" if name != "clear" else "#!/bin/sh\n")
            env = dict(
                os.environ,
                PATH=f"{stubs}:{os.environ['PATH']}",
                CAKEOS_INSTALLER_BACKEND=str(stubs / "backend"),
                CAKEOS_INSTALLER_RUN=str(tmp),
                LOG_FILE=str(tmp / "installer.log"),
                CALLS=str(tmp / "calls"),
                TERM="dumb",
                **extra,
            )
            run = subprocess.run(["bash", str(TUI)], input="\n", env=env,
                                 capture_output=True, text=True, timeout=60)
            self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
            asked = (tmp / "calls").read_text().splitlines()
            for call in ("online", "wifi-scan", "wifi-connect Home Net",
                         "disks", "desktops", "timezones", "swap-default",
                         "kernel cakeos /dev/fake"):
                self.assertIn(call, asked)
            self.assertEqual((tmp / "calls.password").read_text(), "hunter2\n")
            answers = json.loads((tmp / "calls.answers").read_text())
            self.assertEqual(answers["disk"], "/dev/fake")
            self.assertEqual(answers["desktop"], "hecate")
            self.assertEqual(answers["swapSize"], "24G")
            return answers, run.stdout


PC = json.loads((ROOT / "modules/cakeos/mainframe-pc.json").read_text())


class ThisPc(unittest.TestCase):
    """The kernel in mainframe-pc.json goes to that PC and to nobody else."""

    def kernel(self, user="majo", disk="/dev/nvme0n1", board=PC["board"], family=PC["cpuFamily"],
               model=PC["cpuModel"], label="Large", flake=ROOT, **env):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = pathlib.Path(tmp)
            program(tmp / "lsblk", f"#!/bin/sh\nprintf '/dev/nvme0n1\\n/dev/sda1 {label}\\n'\n")
            if board is not None:
                (tmp / "board_name").write_text(f"{board}\n")
            # As /proc/cpuinfo has it, every core again and "model name" after "model".
            (tmp / "cpuinfo").write_text(
                (f"processor\t: 0\nvendor_id\t: AuthenticAMD\ncpu family\t: {family}\n"
                 f"model\t\t: {model}\nmodel name\t: Some CPU 9\n\n") * 2)
            run = subprocess.run(
                ["bash", str(BACKEND), "kernel", user, disk], capture_output=True, text=True, timeout=60,
                env=dict(os.environ, FLAKE_URL=str(flake), LOG_FILE=str(tmp / "log"), DMI_DIR=str(tmp),
                         CPUINFO=str(tmp / "cpuinfo"), PATH=f"{tmp}:{os.environ['PATH']}", **env))
            self.assertEqual(run.returncode, 0, run.stderr)
            return run.stdout.strip()

    def test_recognised(self):
        self.assertEqual(self.kernel(), PC["kernel"])

    def test_not_when_one_thing_differs(self):
        for changed in (
            {"user": "someone"}, {"user": ""}, {"label": "Data"},
            {"disk": "/dev/sda"},  # the data disk is the one about to be erased
            {"board": PC["board"] + " II"}, {"board": ""}, {"board": None},
            {"family": 26}, {"model": 8}, {"model": 800}, {"model": ""},
            {"flake": "/nowhere"},
        ):
            with self.subTest(changed):
                self.assertEqual(self.kernel(**changed), "")

    def test_the_kernel_is_one_the_system_takes(self):
        run = Answers.check(self, kernel=PC["kernel"])
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_holds_nothing_that_identifies_one_machine(self):
        self.assertEqual(set(PC), {"comment", "board", "cpuFamily", "cpuModel", "kernel"})


ANSWERS = {
    "disk": "/dev/fake", "desktop": "hecate", "hostname": "box", "username": "me",
    "userPassword": "a", "rootPassword": "b", "autoLogin": True, "kernel": "cachyos",
    "timeZone": "Etc/GMT+5", "swapSize": "8G", "groups": ["gaming"],
    "hardware": ["tablet"], "keyboardLayouts": ["us", "hu+qwerty"],
    "mainframe": {"enable": True, "device": "/dev/disk/by-label/Large", "linkSsh": False},
    "tmpfs": {"tmp": False, "etc": False},
}


class Answers(unittest.TestCase):
    def check(self, **changed):
        with tempfile.TemporaryDirectory() as tmp:
            file = pathlib.Path(tmp) / "answers.json"
            file.write_text(json.dumps({**ANSWERS, **changed}))
            # A 500 GB disk, whatever this machine has.
            program(pathlib.Path(tmp) / "lsblk", "#!/bin/sh\necho 500000000000\n")
            env = dict(os.environ, FLAKE_URL=str(ROOT), LOG_FILE=f"{tmp}/log",
                       PATH=f"{tmp}:{os.environ['PATH']}")
            return subprocess.run(["bash", str(BACKEND), "check", str(file)], env=env,
                                  capture_output=True, text=True, timeout=120)

    def test_takes_what_the_installers_offer(self):
        run = self.check()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_refuses_what_the_system_does_not_take(self):
        cases = {
            "kernel": "zen",
            "desktop": "kde",
            "groups": ["gaming", "games"],
            "hardware": [""],
            "timeZone": 'UTC"; x = "',
            "keyboardLayouts": ['us" ];'],
            "autoLogin": "yes",
            "hostname": "box\nevil",
        }
        for key, value in cases.items():
            self.assert_refused(key, value)

    def test_refuses_what_would_only_fail_after_the_erase(self):
        for key, value in (
            ("hostname", "box-"), ("hostname", "a" * 64),
            ("username", "root"), ("username", "nobody"), ("username", "if"),
            ("username", "messagebus"), ("username", "nixbld1"), ("username", "systemd-oom"),
            ("swapSize", "0G"), ("swapSize", "99999G"), ("swapSize", "8"),
            ("keyboardLayouts", []),
            ("mainframe", {"enable": True, "device": "", "linkSsh": False}),
        ):
            self.assert_refused(key, value)

    def test_takes_names_close_to_the_refused_ones(self):
        for changed in ({"hostname": "a"}, {"hostname": "a" * 63}, {"username": "rooty"},
                        {"username": "iffy"}, {"mainframe": {"enable": False, "device": ""}}):
            with self.subTest(changed):
                run = self.check(**changed)
                self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def assert_refused(self, key, value):
        with self.subTest(key, value=value):
            run = self.check(**{key: value})
            self.assertNotEqual(run.returncode, 0)
            self.assertIn("Not something the system takes", run.stdout + run.stderr)


if __name__ == "__main__":
    unittest.main()
