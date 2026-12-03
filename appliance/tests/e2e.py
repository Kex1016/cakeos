#!/usr/bin/env python3
"""End-to-end test of the CakeOS Attic appliance, the way a person would install it.

Boots the installer ISO in QEMU shaped like the Proxmox VM (q35, OVMF, 4 vCPU, 3 GiB, one
VirtIO SCSI disk, VirtIO-GPU 2D at 1280x800, no GPU), runs the setup headless
(`cake-install-attic --answers`) against a Garage S3 on the host, detaches the ISO and boots
the installed disk, unlocks the real dashboard (cakeos-attic-dash in cage on tty1) with the
PIN and photographs every page, then publishes a fake update (a second appliance system,
pushed to the appliance's own cache, announced by an appliance.json on the host), applies it
and rolls it back through cakeos-attic-ctl.

Nothing is needed on the host but this script's PATH (see default.nix): QEMU, OVMF, Garage,
socat, attic-client and openssh. The guest network is QEMU's user mode with `restrict=on`:
the guest reaches nothing but the two host services forwarded to 10.0.2.100 (Garage on 3900,
the HTTP server holding answers.toml and appliance.json on 8000), and the host reaches the
guest's SSH and atticd through forwarded ports. In the guest, the host is 10.0.2.2, which is
therefore the reverse proxy allowed on 8080.

Without /dev/kvm QEMU emulates the CPU (TCG, `-cpu max`). Everything still works, an order of
magnitude slower; the report says which one ran.

    cakeos-attic-e2e --out DIR [--keep-work] [--work DIR]
    cakeos-attic-e2e --interactive        boot the ISO in a window with Garage running, for a person

Exit status 0 when every step passed. DIR gets report.json, e2e.log, serial logs and the
screenshots (PNG, 1280x800).
"""

import argparse
import datetime
import http.server
import json
import os
import re
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import traceback

PIN = "246810"
WRONG_PIN = "135799"
CACHE = "cakeos"
BUCKET = "attic"
GUEST_HOST = "10.0.2.100"  # the host's services, as the guest sees them
GUEST_S3 = f"http://{GUEST_HOST}:3900"
GUEST_HTTP = f"http://{GUEST_HOST}:8000"
WIDTH, HEIGHT = 1280, 800

LOG = None


def log(msg):
    line = f"[{time.strftime('%H:%M:%S')}] {msg}"
    print(line, flush=True)
    if LOG:
        LOG.write(line + "\n")
        LOG.flush()


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def wait_for(what, fn, timeout, interval=2.0):
    """Call fn until it returns something truthy; that value, or TimeoutError."""
    deadline = time.monotonic() + timeout
    last = None
    while time.monotonic() < deadline:
        try:
            v = fn()
            if v:
                return v
        except Exception as e:  # noqa: BLE001 - polled
            last = e
        time.sleep(interval)
    raise TimeoutError(f"{what}: gave up after {timeout:.0f} s" + (f" (last error: {last})" if last else ""))


# --------------------------------------------------------------------------------------
# Host services


class Garage:
    """A one-node Garage on loopback with a bucket and a key, like the plan's Hetzner bucket."""

    def __init__(self, work):
        self.dir = os.path.join(work, "garage")
        os.makedirs(self.dir, exist_ok=True)
        self.s3_port = free_port()
        self.rpc_port = free_port()
        self.key_id = "GK" + secrets.token_hex(12)
        self.secret = secrets.token_hex(32)
        self.config = os.path.join(self.dir, "garage.toml")
        with open(self.config, "w") as f:
            f.write(
                f"""metadata_dir = "{self.dir}/meta"
data_dir = "{self.dir}/data"
db_engine = "sqlite"
replication_factor = 1
rpc_bind_addr = "127.0.0.1:{self.rpc_port}"
rpc_public_addr = "127.0.0.1:{self.rpc_port}"
rpc_secret = "{secrets.token_hex(32)}"

[s3_api]
s3_region = "garage"
api_bind_addr = "127.0.0.1:{self.s3_port}"
"""
            )
        self.proc = None

    def cli(self, *args):
        return subprocess.run(
            ["garage", "-c", self.config, *args], check=True, capture_output=True, text=True
        ).stdout

    def start(self):
        out = open(os.path.join(self.dir, "garage.log"), "w")
        self.proc = subprocess.Popen(
            ["garage", "-c", self.config, "server"], stdout=out, stderr=subprocess.STDOUT,
            env={**os.environ, "RUST_LOG": "garage=warn"},
        )
        node = wait_for("garage status", lambda: re.search(r"^([0-9a-f]{16})\s", self.cli("status"), re.M), 60)
        self.cli("layout", "assign", "-c", "4G", "-z", "e2e", node.group(1))
        self.cli("layout", "apply", "--version", "1")
        self.cli("key", "import", "--yes", self.key_id, self.secret)
        wait_for("garage bucket", lambda: self.cli("bucket", "create", BUCKET) or True, 30)
        self.cli("bucket", "allow", "--read", "--write", "--owner", BUCKET, "--key", self.key_id)
        log(f"garage: S3 on 127.0.0.1:{self.s3_port}, bucket {BUCKET}, key {self.key_id}")

    def stop(self):
        if self.proc:
            self.proc.terminate()
            self.proc.wait(10)


class Files:
    """A small HTTP server for answers.toml, appliance.json and anything else the guest fetches."""

    def __init__(self, work):
        self.dir = os.path.join(work, "www")
        os.makedirs(self.dir, exist_ok=True)
        self.port = free_port()
        self.requests = []
        files = self

        class Handler(http.server.SimpleHTTPRequestHandler):
            def __init__(self, *a, **kw):
                super().__init__(*a, directory=files.dir, **kw)

            def log_message(self, fmt, *args):
                files.requests.append(f"{self.command} {self.path} {args[1] if len(args) > 1 else ''}")

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", self.port), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def put(self, name, text, mode=0o644):
        path = os.path.join(self.dir, name)
        with open(path, "w") as f:
            f.write(text)
        os.chmod(path, mode)
        return f"{GUEST_HTTP}/{name}"

    def stop(self):
        self.server.shutdown()


# --------------------------------------------------------------------------------------
# QEMU


class Qmp:
    def __init__(self, path):
        self.sock = wait_for("QMP socket", lambda: self._connect(path), 30, 0.2)
        self.file = self.sock.makefile("rwb")
        self._read()  # greeting
        self.cmd("qmp_capabilities")

    @staticmethod
    def _connect(path):
        s = socket.socket(socket.AF_UNIX)
        s.connect(path)
        return s

    def _read(self):
        while True:
            line = self.file.readline()
            if not line:
                raise EOFError("QMP closed")
            msg = json.loads(line)
            if "event" not in msg:
                return msg

    def cmd(self, execute, **arguments):
        self.file.write(json.dumps({"execute": execute, "arguments": arguments}).encode() + b"\n")
        self.file.flush()
        reply = self._read()
        if "error" in reply:
            raise RuntimeError(f"QMP {execute}: {reply['error']}")
        return reply.get("return")

    # Input. The keyboard is the q35 machine's PS/2 one, the pointer a USB tablet (absolute).
    def keys(self, *qcodes, hold_ms=60):
        self.cmd("send-key", keys=[{"type": "qcode", "data": k} for k in qcodes], **{"hold-time": hold_ms})

    def type(self, text, pause=0.15):
        names = {" ": "spc", "-": "minus", ".": "dot", "/": "slash"}
        for ch in text:
            self.keys(names.get(ch, ch))
            time.sleep(pause)

    def move(self, x, y):
        self.cmd("input-send-event", events=[
            {"type": "abs", "data": {"axis": "x", "value": int(x * 32767 / (WIDTH - 1))}},
            {"type": "abs", "data": {"axis": "y", "value": int(y * 32767 / (HEIGHT - 1))}},
        ])

    def click(self, x, y):
        self.move(x, y)
        time.sleep(0.3)
        for down in (True, False):
            self.cmd("input-send-event", events=[{"type": "btn", "data": {"button": "left", "down": down}}])
            time.sleep(0.15)


class Serial:
    """The guest's ttyS0 through a socket: a reader thread keeps everything it says."""

    def __init__(self, path, logpath):
        self.sock = wait_for("serial socket", lambda: Qmp._connect(path), 30, 0.2)
        self.buf = ""
        self.lock = threading.Lock()
        self.log = open(logpath, "a", errors="replace")
        self.n = 0
        threading.Thread(target=self._reader, daemon=True).start()

    def _reader(self):
        while True:
            try:
                data = self.sock.recv(65536)
            except OSError:
                return
            if not data:
                return
            text = data.decode(errors="replace")
            self.log.write(text)
            self.log.flush()
            with self.lock:
                self.buf += text

    def send(self, line):
        self.sock.sendall(line.encode() + b"\n")

    def expect(self, pattern, timeout, start=0):
        rx = re.compile(pattern)

        def found():
            with self.lock:
                return rx.search(self.buf, start)

        return wait_for(f"serial: {pattern!r}", found, timeout, 0.5)

    def run(self, command, timeout=600):
        """Run a short command in the guest's shell; (status, output)."""
        self.n += 1
        tag = f"E2E{self.n}X"
        with self.lock:
            start = len(self.buf)
        # The marker's digits only exist once the shell has expanded $?, so the echoed
        # command line itself never matches.
        self.send(f"{command}; echo {tag}=$?=")
        m = self.expect(rf"{tag}=(\d+)=", timeout, start)
        with self.lock:
            out = self.buf[start:m.start()]
        # Drop the shell's echo of the command line, which contains every word of it.
        out = out.split("\n", 1)[1] if "\n" in out else ""
        return int(m.group(1)), out


class Vm:
    def __init__(self, args, work, out, ssh_port, attic_port, garage, files):
        self.args = args
        self.work = work
        self.out = out
        self.ssh_port = ssh_port
        self.attic_port = attic_port
        self.garage = garage
        self.files = files
        self.proc = None
        self.qmp = None
        self.serial = None
        self.kvm = os.access("/dev/kvm", os.R_OK | os.W_OK)
        self.disk = os.path.join(work, "disk.qcow2")
        self.vars = os.path.join(work, "OVMF_VARS.fd")
        subprocess.run(["qemu-img", "create", "-q", "-f", "qcow2", self.disk, "20G"], check=True)
        shutil.copy(os.path.join(args.ovmf, "OVMF_VARS.fd"), self.vars)
        os.chmod(self.vars, 0o644)

    def command(self, iso, display):
        net = ",".join([
            "user,id=n0,restrict=on",
            f"hostfwd=tcp:127.0.0.1:{self.ssh_port}-:22",
            f"hostfwd=tcp:127.0.0.1:{self.attic_port}-:8080",
            f"guestfwd=tcp:{GUEST_HOST}:3900-cmd:socat - TCP:127.0.0.1:{self.garage.s3_port}",
            f"guestfwd=tcp:{GUEST_HOST}:8000-cmd:socat - TCP:127.0.0.1:{self.files.port}",
        ])
        cmd = [
            "qemu-system-x86_64",
            "-machine", "q35",
            *(["-enable-kvm", "-cpu", "host"] if self.kvm else ["-cpu", "max"]),
            "-smp", "4", "-m", "3072",
            "-drive", f"if=pflash,format=raw,readonly=on,file={os.path.join(self.args.ovmf, 'OVMF_CODE.fd')}",
            "-drive", f"if=pflash,format=raw,file={self.vars}",
            # Proxmox: VirtIO SCSI, discard on.
            "-device", "virtio-scsi-pci,id=scsi0",
            "-drive", f"file={self.disk},if=none,id=d0,format=qcow2,discard=unmap,cache=unsafe",
            "-device", "scsi-hd,drive=d0,bus=scsi0.0,bootindex=1",
            # Proxmox: VirtIO-GPU, 2D (no VirGL: the host has no GPU).
            "-vga", "none", "-device", f"virtio-gpu-pci,xres={WIDTH},yres={HEIGHT}",
            "-device", "qemu-xhci", "-device", "usb-tablet",
            "-netdev", net, "-device", "virtio-net-pci,netdev=n0",
            "-qmp", f"unix:{self.work}/qmp.sock,server=on,wait=off",
            "-display", display,
        ]
        if display == "none":
            cmd += ["-chardev", f"socket,id=ser0,path={self.work}/serial.sock,server=on,wait=off",
                    "-serial", "chardev:ser0"]
        else:
            cmd += ["-serial", "mon:stdio"]
        if iso:
            cmd += ["-drive", f"file={iso},media=cdrom,readonly=on,if=none,id=cd0",
                    "-device", "ide-cd,drive=cd0,bootindex=0"]
        return cmd

    def start(self, iso, name):
        for s in ("qmp.sock", "serial.sock"):
            try:
                os.unlink(os.path.join(self.work, s))
            except FileNotFoundError:
                pass
        cmd = self.command(iso, "none")
        log(f"qemu ({'KVM' if self.kvm else 'TCG, no KVM'}): {name}")
        self.stderr = open(os.path.join(self.out, f"qemu-{name}.log"), "w")
        self.proc = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=self.stderr, stderr=subprocess.STDOUT)
        self.qmp = Qmp(os.path.join(self.work, "qmp.sock"))
        self.serial = Serial(os.path.join(self.work, "serial.sock"), os.path.join(self.out, f"serial-{name}.log"))

    def wait_off(self, timeout):
        try:
            self.proc.wait(timeout)
        except subprocess.TimeoutExpired:
            raise TimeoutError(f"the VM did not power off in {timeout} s")
        self.proc = None

    def kill(self):
        if self.proc:
            self.proc.kill()
            self.proc.wait()
            self.proc = None

    # The screen.
    def frame(self):
        """The screen as raw RGB bytes (PPM payload)."""
        path = os.path.join(self.work, "frame.ppm")
        self.qmp.cmd("screendump", filename=path)
        with open(path, "rb") as f:
            data = f.read()
        # P6\n<w> <h>\n255\n
        parts = data.split(b"\n", 3)
        return data if len(parts) < 4 else parts[3]

    def screenshot(self, name):
        path = os.path.join(self.out, "screens", f"{name}.png")
        os.makedirs(os.path.dirname(path), exist_ok=True)
        self.qmp.cmd("screendump", filename=path, format="png")
        log(f"screenshot: screens/{name}.png")
        return path

    def settle(self, what, timeout=300, changed_from=None, quiet=4.0):
        """Wait until the screen is lit, differs from `changed_from` (if given), and has
        not changed for `quiet` seconds. The apps draw only on change, so a still screen
        is a finished one."""
        deadline = time.monotonic() + timeout
        last, since = None, time.monotonic()
        while time.monotonic() < deadline:
            f = self.frame()
            lit = sum(1 for b in f[:: 997] if b > 16) > 20
            if f != last:
                last, since = f, time.monotonic()
            elif lit and (changed_from is None or f != changed_from) and time.monotonic() - since >= quiet:
                return f
            time.sleep(1.0)
        raise TimeoutError(f"screen: {what} did not settle in {timeout} s")


# --------------------------------------------------------------------------------------
# The test


class E2E:
    def __init__(self, args):
        self.args = args
        self.out = os.path.abspath(args.out)
        os.makedirs(self.out, exist_ok=True)
        self.work = os.path.abspath(args.work) if args.work else tempfile.mkdtemp(prefix="attic-e2e.")
        os.makedirs(self.work, exist_ok=True)
        self.steps = []
        self.issues = []  # product bugs the test found and worked around
        self.last_answer = ""  # the last update.apply/rollback answer
        self.failed = False
        self.ssh_port = free_port()
        # atticd tells clients its public URL (attic.public_url) and they follow it, so the
        # host reaches it at the same address as the guest: 127.0.0.1:8080.
        self.attic_port = 8080
        self.garage = Garage(self.work)
        self.files = Files(self.work)
        self.key = os.path.join(self.work, "id_ed25519")
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "e2e@host", "-f", self.key], check=True)
        self.vm = Vm(args, self.work, self.out, self.ssh_port, self.attic_port, self.garage, self.files)
        self.result = {}
        self.home = os.path.join(self.work, "home")
        os.makedirs(self.home, exist_ok=True)

    # helpers -------------------------------------------------------------------------

    def step(self, name, fn, fatal=True):
        """Run one step. A fatal step ends the run when it fails; a soft one is recorded as
        failed and the run goes on, so later steps still say what they can."""
        log(f"== {name}")
        t0 = time.monotonic()
        try:
            detail = fn()
            ok = True
        except Exception as e:  # noqa: BLE001 - every failure goes in the report
            detail = f"{type(e).__name__}: {e}"
            log(traceback.format_exc())
            ok = False
            slug = re.sub(r'[^a-z0-9]+', '-', name.lower())
            if self.vm.qmp:
                try:
                    self.vm.screenshot(f"failed-{slug}")
                except Exception:  # noqa: BLE001
                    pass
            try:  # the guest's journal, when SSH answers (the installed system)
                journal = self.ssh("journalctl -b --no-pager -o short-precise", 120, check=False)
                if journal.strip():
                    with open(os.path.join(self.out, f"journal-failed-{slug}.txt"), "w") as f:
                        f.write(journal)
            except Exception:  # noqa: BLE001
                pass
        secs = round(time.monotonic() - t0, 1)
        self.steps.append({"step": name, "ok": ok, "seconds": secs, "detail": detail})
        log(f"   {'ok' if ok else 'FAILED'} in {secs} s" + (f": {detail}" if detail else ""))
        if not ok:
            self.failed = True
            if fatal:
                raise SystemExit(1)
        return detail

    def ssh(self, command, timeout=600, check=True):
        p = subprocess.run(
            ["ssh", "-i", self.key, "-p", str(self.ssh_port),
             "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null",
             "-o", "BatchMode=yes", "-o", "ConnectTimeout=20", "-o", "LogLevel=ERROR",
             "root@127.0.0.1", command],
            capture_output=True, text=True, timeout=timeout,
        )
        if check and p.returncode != 0:
            raise RuntimeError(f"ssh {command!r} exited {p.returncode}: {p.stderr.strip()[-2000:]}")
        return p.stdout

    def attic(self, *args, timeout=1800):
        env = {**os.environ, "HOME": self.home, "XDG_CONFIG_HOME": os.path.join(self.home, ".config")}
        p = subprocess.run(["attic", *args], capture_output=True, text=True, env=env, timeout=timeout)
        if p.returncode != 0:
            raise RuntimeError(f"attic {' '.join(args[:2])} exited {p.returncode}: {(p.stdout + p.stderr)[-2000:]}")
        return p.stdout + p.stderr

    def ctl(self, command, timeout=1800):
        out = self.ssh(f"cakeos-attic-ctl {command}", timeout=timeout)
        return json.loads(out) if out.strip().startswith(("{", "[")) else out

    def current_system(self):
        return self.ssh("readlink -f /run/current-system").strip()

    # steps ---------------------------------------------------------------------------

    def answers(self):
        pub = open(self.key + ".pub").read().strip()
        return f"""# Written by appliance/tests/e2e.py
disk = "/dev/sda"
erase = true
pin = "{PIN}"
ci_token_days = 30

[settings]
hostname = "attic-e2e"
ssh = {{ authorized_keys = ["{pub}"] }}
storage = {{ endpoint = "{GUEST_S3}", region = "garage", bucket = "{BUCKET}" }}
attic = {{ public_url = "http://127.0.0.1:8080/", cache_name = "{CACHE}", allowed_proxy = "10.0.2.2" }}
updates = {{ manifest_url = "{GUEST_HTTP}/appliance.json" }}
# Long enough that the dashboard does not lock itself while an update runs over SSH.
ui = {{ idle_lock_minutes = 60 }}

[secrets]
s3_access_key_id = "{self.garage.key_id}"
s3_secret_access_key = "{self.garage.secret}"
"""

    def boot_iso(self):
        self.vm.start(self.args.iso, "iso")
        s = self.vm.serial
        # root logs in on ttyS0 by itself; poke until the shell answers.
        def shell():
            s.send("")
            s.send("echo E2E$((40+2))READY")
            time.sleep(3)
            with s.lock:
                return "E2E42READY" in s.buf
        wait_for("installer shell on ttyS0", shell, self.args.boot_timeout, 5)
        s.run("bind 'set enable-bracketed-paste off' 2>/dev/null; stty cols 400 2>/dev/null; true", 30)
        st, out = s.run("test -d /sys/firmware/efi && echo uefi; uname -r", 30)
        assert "uefi" in out, out
        return out.strip().splitlines()[-1]

    def setup_window(self):
        # tty1 starts the setup app in cage on its own; its first screen proves the app runs
        # on the ISO at the VM's resolution with lavapipe.
        s = self.vm.serial

        def launched():
            st, out = s.run("pgrep -f 'cage -s -d' >/dev/null && echo cage-up; "
                            "test -e /run/cakeos-attic-installer-stopped && echo stopped; true", 30)
            return ("cage-up" in out and "up") or ("stopped" in out and "stopped")

        state = wait_for("cage or the launcher's shell on tty1", launched, 600, 5)
        if state == "stopped":
            # The launcher gave up and left tty1 at a shell. Known cause: it waits for the
            # DRM device with `compgen`, which the non-interactive bash of
            # writeShellApplication lacks ("compgen: command not found", then "No display
            # device appeared"). Run the same launcher again from tty1's own login session
            # with the interactive bash, which has compgen.
            self.vm.screenshot("iso-tty1-launcher-gave-up")
            self.issues.append("systems/attic-installer/setup.nix: cake-install-attic uses compgen, missing from "
                               "writeShellApplication's bash, so tty1 never starts the setup app (worked around)")
            self.vm.qmp.type("bash /run/current-system/sw/bin/cake-install-attic")
            self.vm.qmp.keys("ret")
            wait_for("cage after the relaunch", lambda: "cage-up" in s.run("pgrep -f 'cage -s -d' >/dev/null && echo cage-up; true", 30)[1], 300, 5)
        self.vm.qmp.move(WIDTH - 1, HEIGHT - 1)  # the pointer out of the way
        self.vm.settle("the setup app's welcome step", timeout=self.args.boot_timeout, quiet=6)
        self.vm.screenshot("iso-setup-welcome")
        st, out = self.vm.serial.run("pgrep -af cakeos-attic-setup | head -3; pgrep -f 'cage -s -d' >/dev/null && echo cage-up", 30)
        assert "cage-up" in out, out
        return out.strip()

    def install(self):
        url = self.files.put("answers.toml", self.answers())
        s = self.vm.serial
        st, out = s.run(f"curl -fsS -o /run/answers.toml {url} && chmod 600 /run/answers.toml", 60)
        assert st == 0, out
        st, out = s.run("cake-install-attic --answers /run/answers.toml --json > /run/setup.out 2>&1", self.args.install_timeout)
        s.run("tail -n 40 /run/setup.out", 30)
        assert st == 0, f"setup exited {st}"
        st, out = s.run("grep -a '^{\"cache\"' /run/setup.out | tail -n1", 30)
        line = next((l for l in out.splitlines() if l.startswith('{"cache"')), None)
        assert line, out
        self.result = json.loads(line.strip())
        assert self.result.get("public_key", "").startswith(f"{CACHE}:"), self.result
        assert self.result.get("ci_token"), "setup made no CI token"
        st, out = s.run("lsblk -o NAME,LABEL,FSTYPE /dev/sda", 30)
        assert "ATTIC-ESP" in out and "attic-root" in out, out
        return {"public_key": self.result["public_key"], "substituter": self.result.get("substituter")}

    def power_off_iso(self):
        self.vm.serial.send("systemctl poweroff")
        self.vm.wait_off(600)

    def boot_installed(self):
        self.vm.start(None, "installed")
        wait_for("SSH on the installed system", lambda: self.ssh("echo up", 60, check=False).strip() == "up",
                 self.args.boot_timeout, 10)
        # Everything that should run on a configured appliance.
        units = ["cakeos-attic-render", "cakeos-attic-firewall", "atticd", "litestream",
                 "cakeos-attic-ctl.socket", "cage-tty1"]
        def active():
            out = self.ssh("systemctl is-active " + " ".join(units), check=False)
            return out.split() == ["active"] * len(units) and out
        wait_for("appliance units", active, 600, 10)
        wait_for("bootstrap", lambda: self.ssh(
            "systemctl show -P Result cakeos-attic-bootstrap.service; systemctl show -P ActiveState cakeos-attic-bootstrap.service"
        ).split() in (["success", "inactive"], ["success", "active"]), 600, 10)
        info = {
            "hostname": self.ssh("cat /proc/sys/kernel/hostname").strip(),
            "system": self.current_system(),
            "disk": self.ssh("lsblk -o NAME,LABEL,FSTYPE,MOUNTPOINTS /dev/sda").strip(),
        }
        assert info["hostname"] == "attic-e2e", info
        assert info["system"] == self.args.system, f"{info['system']} is not the ISO's system {self.args.system}"
        conf = self.ssh("nix config show")
        assert f"http://127.0.0.1:8080/{CACHE}" in conf and self.result["public_key"] in conf, "nix.conf lacks the cache"
        return info

    def kiosk(self):
        wait_for("cakeos-attic-dash as attic-kiosk", lambda: self.ssh("pgrep -u attic-kiosk -x '[.]?cakeos-attic-da?'", check=False).strip(), 600, 5)
        self.vm.qmp.move(WIDTH - 1, HEIGHT - 1)
        frame = self.vm.settle("the dashboard's lock screen", timeout=900, quiet=6)
        self.vm.screenshot("01-lock")
        pid = self.ssh("pgrep -u attic-kiosk -x '[.]?cakeos-attic-da?' | head -n1").strip()
        rss = self.ssh(f"ps -o rss= -p {pid}").strip()
        # Idle: no frames, so (almost) no CPU while nothing changes.
        t0 = self.ssh(f"cut -d' ' -f14,15 /proc/{pid}/stat").split()
        time.sleep(20)
        t1 = self.ssh(f"cut -d' ' -f14,15 /proc/{pid}/stat").split()
        hz = int(self.ssh("getconf CLK_TCK").strip())
        idle_cpu = (sum(map(int, t1)) - sum(map(int, t0))) / hz / 20 * 100
        self.lock_frame = frame
        return {"dash_rss_mb": round(int(rss) / 1024, 1), "dash_idle_cpu_percent": round(idle_cpu, 2)}

    def unlock(self):
        q = self.vm.qmp
        q.type(WRONG_PIN)
        q.keys("ret")
        wrong = self.vm.settle("the wrong-PIN message", 300, changed_from=self.lock_frame)
        self.vm.screenshot("02-lock-wrong-pin")
        # Clear the field (the dashboard may have done so already), then the real PIN.
        for _ in range(len(WRONG_PIN) + 2):
            q.keys("backspace")
            time.sleep(0.1)
        q.type(PIN)
        q.keys("ret")
        self.page = self.vm.settle("the status page", 600, changed_from=wrong, quiet=8)
        self.vm.screenshot("03-status")

    # The dashboard's tabs at 1280x800, for the pointer.
    TABS = {"status": (75, 58), "settings": (147, 58), "tokens": (219, 58), "backups": (287, 58),
            "updates": (359, 58), "power": (423, 58)}

    def tab(self, name, what=None, quiet=6):
        """Switch page with the pointer (see `pages` for why not alt+N here)."""
        self.vm.qmp.click(*self.TABS[name])
        self.vm.qmp.move(WIDTH - 1, HEIGHT - 1)
        self.page = self.vm.settle(what or name, 600, changed_from=self.page, quiet=quiet)
        return self.page

    def pages(self):
        q = self.vm.qmp
        # The keyboard first: alt+N switches pages.
        for n, name in [(3, "05-tokens"), (4, "06-backups"), (5, "07-updates"), (6, "08-power"), (1, "09-status-again")]:
            q.keys("alt", str(n))
            self.page = self.vm.settle(name, 600, changed_from=self.page, quiet=6)
            self.vm.screenshot(name)
        q.keys("alt", "2")
        self.page = self.vm.settle("settings", 600, changed_from=self.page, quiet=6)
        self.vm.screenshot("04-settings-machine")
        # The settings sections are a list on the left, reached by pointer.
        for i, section in enumerate(["access", "storage", "attic", "backups", "updates", "console"], start=1):
            q.click(100, 100 + 28 * i)
            q.move(WIDTH - 1, HEIGHT - 1)
            self.page = self.vm.settle(f"settings: {section}", 600, changed_from=self.page, quiet=6)
            self.vm.screenshot(f"04-settings-{section}")
        # A clicked section used to keep the keyboard focus, and once its page was gone
        # alt+N did nothing: check alt+N still switches after those clicks.
        q.keys("alt", "1")
        try:
            self.page = self.vm.settle("status by alt+1 after the settings clicks", 120, changed_from=self.page, quiet=6)
        except TimeoutError:
            self.issues.append("dash: after a click on a settings section, alt+N stops switching pages "
                               "(focus left on a vanished element) until something is clicked")
            self.tab("status")

    def publish_update(self):
        upd = self.args.update
        assert upd != self.args.system
        new = sorted(set(subprocess.run(["nix-store", "-qR", upd], capture_output=True, text=True, check=True).stdout.split())
                     - set(subprocess.run(["nix-store", "-qR", self.args.system], capture_output=True, text=True, check=True).stdout.split()))
        log(f"update: {len(new)} new store paths: {', '.join(p[44:] for p in new)}")
        # CI pushes to the cache through the reverse proxy; here the host is the proxy (10.0.2.2).
        self.attic("login", "e2e", f"http://127.0.0.1:{self.attic_port}", self.result["ci_token"])
        # Only what the appliance lacks: the rest of the closure is already on its disk.
        self.attic("push", "--no-closure", f"e2e:{CACHE}", *new)
        rev = secrets.token_hex(20)
        manifest = {
            "schema": 1,
            "rev": rev,
            "store_path": upd,
            "date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "kernel_changed": False,
            "commit_url": f"https://github.com/Kex1016/cakeos/commit/{rev}",
            "changed_packages": [{"name": "cakeos-attic-e2e-marker", "new": "1"}],
        }
        self.files.put("appliance.json", json.dumps(manifest, indent=2))
        status = self.ctl("update check", 600)
        log(f"update check: {json.dumps(status)[:400]}")
        state = json.loads(self.ssh("cat /var/lib/cakeos-attic/update-state.json"))
        assert (state.get("available") or {}).get("store_path") == upd, state
        return {"pushed": len(new), "rev": rev}

    def show_update(self):
        self.tab("status")
        self.tab("updates", "the update", quiet=8)
        self.vm.screenshot("10-update-available")

    def state(self):
        return json.loads(self.ssh("cat /var/lib/cakeos-attic/update-state.json"))

    def profile(self):
        return self.ssh("readlink -f /nix/var/nix/profiles/system").strip()

    def dash_pid(self):
        return self.ssh("pgrep -u attic-kiosk -x '[.]?cakeos-attic-da?' | head -n1", check=False).strip()

    def dash_running(self):
        return bool(self.dash_pid())

    def unlock_again(self):
        """The dashboard started over (on its PIN lock): unlock it and go back to Updates."""
        q = self.vm.qmp
        q.move(WIDTH - 1, HEIGHT - 1)
        lock = self.vm.settle("the PIN lock after the restart", 600, quiet=6)
        q.type(PIN)
        q.keys("ret")
        self.page = self.vm.settle("the status page after the restart", 600, changed_from=lock, quiet=8)
        self.tab("updates", "the Updates page after the restart", quiet=8)

    def kiosk_state(self):
        return self.ssh("systemctl is-active cage-tty1 getty@tty1 | paste -sd/", check=False).strip()

    def ctl_calls(self):
        # ctl logs one line per finished call; the updater's own last_action is not written
        # when an apply or rollback fails, so the log is what says the job is over.
        lines = self.ssh("journalctl -b -u cakeos-attic-ctl -o cat | grep -E 'update\\.(apply|rollback) by uid' || true")
        return [l for l in lines.splitlines() if l.strip()]

    def run_modal(self, button, name, timeout=3600, confirm_at=None):
        """Open a confirm modal with a click on `button`, confirm it, wait for ctl to answer,
        and photograph the result.

        With `confirm_at` the confirm button is clicked with the pointer (which proves a
        click on a modal's button no longer falls through to its veil); otherwise it is
        pressed with Tab + Enter. Returns what became of the dashboard: "kept" (still on
        screen, the result photographed and closed), "restarted" (it started over on its PIN
        lock) or "gone" (not running at all)."""
        q = self.vm.qmp
        before = len(self.ctl_calls())
        pid = self.dash_pid()
        q.click(*button)
        q.move(WIDTH - 1, HEIGHT - 1)
        self.page = self.vm.settle(f"{name} confirm", 600, changed_from=self.page, quiet=6)
        self.vm.screenshot(f"{name}-confirm")
        if confirm_at:
            q.click(*confirm_at)
            q.move(WIDTH - 1, HEIGHT - 1)

            def started():
                if len(self.ctl_calls()) > before:
                    return True
                busy = self.ssh("pgrep -f 'nix-store --realise /nix/store' >/dev/null && echo busy; "
                                "systemctl list-units --state=active --no-legend 'cakeos-attic-update-*' | grep -q . && echo busy; true", check=False)
                return "busy" in busy
            try:
                wait_for(f"{name}: the pointer's confirm reached ctl", started, 120, 3)
            except TimeoutError:
                self.issues.append("haiiro-gpui overlay.rs: a pointer click on a modal's confirm button did nothing "
                                   "(worked around with Tab+Enter)")
                q.click(*button)
                q.move(WIDTH - 1, HEIGHT - 1)
                self.page = self.vm.settle(f"{name} confirm again", 600, changed_from=self.page, quiet=6)
                q.keys("tab")
                time.sleep(3)
                q.keys("ret")
        else:
            q.keys("tab")
            time.sleep(3)
            q.keys("ret")
        wait_for(f"{name}: ctl's answer", lambda: len(self.ctl_calls()) > before, timeout, 10)
        answer = self.ctl_calls()[-1].strip()
        log(f"{name}: {answer}")
        self.last_answer = answer.split(": ", 1)[-1]
        # A switch may restart cage; give a new dashboard time to come up before judging.
        deadline = time.monotonic() + 180
        while not self.dash_running() and time.monotonic() < deadline:
            time.sleep(5)
        now = self.dash_pid()
        if not now:
            # Nothing left to settle on: photograph what tty1 shows instead.
            self.vm.screenshot(f"{name}-result")
            log(f"{name}: the dashboard is gone (cage-tty1/getty@tty1: {self.kiosk_state()})")
            return "gone"
        if now != pid:
            q.move(WIDTH - 1, HEIGHT - 1)
            self.page = self.vm.settle(f"{name} result", 600, quiet=8)
            self.vm.screenshot(f"{name}-result")
            log(f"{name}: the dashboard started over (pid {pid} -> {now}), so its result was never shown")
            return "restarted"
        self.page = self.vm.settle(f"{name} result", 600, quiet=8)
        self.vm.screenshot(f"{name}-result")
        q.keys("esc")
        self.page = self.vm.settle(f"{name} closed", 600, changed_from=self.page, quiet=6)
        return "kept"

    def facts(self):
        return {"running": self.current_system(), "profile": self.profile(),
                "last_action": self.state().get("last_action"),
                "marker": self.ssh("cat /etc/cakeos-attic-e2e-update 2>/dev/null || echo absent").strip(),
                "ctl": self.last_answer, "kiosk": self.kiosk_state()}

    def apply(self):
        # The modal's "apply now" button, clicked with the pointer.
        dash = self.run_modal((94, 342), "11-update-apply", confirm_at=(451, 187))
        self.dash_after_apply = dash
        found = self.facts()
        found["dashboard_after"] = dash
        if dash == "restarted":
            self.unlock_again()
        if dash != "gone":
            self.vm.screenshot("12-updates-after-apply")
        log(f"after apply: {json.dumps(found)}")
        problems = []
        if dash == "gone":
            problems.append(f"the dashboard did not come back after the switch (cage-tty1/getty@tty1: {found['kiosk']})")
        elif dash == "restarted":
            problems.append("the switch restarted the dashboard: it came back on its PIN lock and never showed the apply's result")
        if found["running"] != self.args.update:
            problems.append("the update is not running")
        if found["profile"] != self.args.update:
            problems.append("the system profile does not point at the update (the next boot would not run it)")
        if not found["ctl"].endswith(": ok"):
            problems.append(f"ctl answered: {found['ctl']}")
        if (found["last_action"] or {}).get("kind") != "apply":
            problems.append(f"the updater recorded last_action {found['last_action']}")
        if found["marker"] != "applied":
            problems.append("/etc/cakeos-attic-e2e-update is missing")
        if found["running"] == self.args.update:
            sig = self.ssh(f"nix path-info --sigs {self.args.update}")
            if self.result["public_key"].split(":")[0] + ":" not in sig:
                problems.append(f"the update carries no signature by the cache: {sig}")
        assert not problems, "; ".join(problems) + f" ({json.dumps(found)})"
        return found

    def rollback(self):
        if self.dash_running():
            dash = self.run_modal((100, 715), "13-rollback", timeout=900)
            how = "dashboard"
        else:
            # The apply took the dashboard away: still try the updater's rollback, through
            # ctl's own command line, so the report says whether rollback itself works.
            log("the dashboard is not running; rolling back with cakeos-attic-ctl instead")
            out = self.ssh("cakeos-attic-ctl update rollback 2>&1; echo \"exit=$?\"", 900, check=False).strip()
            log(f"cakeos-attic-ctl update rollback: {out}")
            ok = out.endswith("exit=0")
            self.last_answer = ("ok" if ok else out.replace("\n", " | ")[-400:])
            dash, how = "gone", "cakeos-attic-ctl (the dashboard was gone)"
        found = self.facts()
        found["via"] = how
        found["dashboard_after"] = dash
        if dash == "restarted":
            self.unlock_again()
        if self.dash_running():
            self.vm.screenshot("14-updates-after-rollback")
        log(f"after rollback: {json.dumps(found)}")
        problems = []
        if found["running"] != self.args.system:
            problems.append("the previous system is not running")
        if found["profile"] != self.args.system:
            problems.append("the system profile does not point at the previous system")
        if found["marker"] != "absent":
            problems.append("/etc/cakeos-attic-e2e-update is still there")
        if not found["ctl"].endswith("ok"):
            problems.append(f"rollback answered: {found['ctl']}")
        if how == "dashboard" and dash == "gone":
            problems.append(f"the dashboard did not come back after the rollback (cage-tty1/getty@tty1: {found['kiosk']})")
        elif how == "dashboard" and dash == "restarted":
            problems.append("the switch restarted the dashboard: it came back on its PIN lock and never showed the rollback's result")
        assert not problems, "; ".join(problems) + f" ({json.dumps(found)})"
        return found

    def reboot_locks(self):
        self.ssh("systemctl reboot", check=False)
        time.sleep(20)
        wait_for("SSH after reboot", lambda: self.ssh("echo up", 60, check=False).strip() == "up", self.args.boot_timeout, 10)
        booted = self.current_system()
        wait_for("dashboard after reboot", lambda: self.ssh("pgrep -u attic-kiosk -x '[.]?cakeos-attic-da?'", check=False).strip(), 600, 5)
        self.vm.qmp.move(WIDTH - 1, HEIGHT - 1)
        self.vm.settle("the lock screen after reboot", 900, quiet=6)
        self.vm.screenshot("15-lock-after-reboot")
        which = {self.args.system: "the installed system", self.args.update: "the update"}.get(booted, booted)
        assert booted == self.profile(), f"booted {which}, but the profile points elsewhere"
        return {"booted": which}

    def run(self):
        report = {"kvm": self.vm.kvm, "accel": "KVM, -cpu host" if self.vm.kvm else "TCG emulation, -cpu max (no /dev/kvm)",
                  "iso": self.args.iso, "system": self.args.system, "update": self.args.update, "started": time.strftime("%FT%TZ", time.gmtime())}
        status = 1
        try:
            self.step("Garage S3 on the host", self.garage.start)
            self.step("Boot the installer ISO (UEFI, serial shell)", self.boot_iso)
            self.step("Setup app on tty1 shows its first step", self.setup_window)
            self.step("Headless setup: partition, install, cache, token", self.install)
            self.step("Power off, detach the ISO", self.power_off_iso)
            self.step("Boot the installed appliance", self.boot_installed)
            self.step("Kiosk: the dashboard on its PIN lock", self.kiosk)
            self.step("Unlock with the PIN (after a wrong one)", self.unlock)
            self.step("Every dashboard page", self.pages)
            self.step("Publish a fake update (push + appliance.json), check", self.publish_update)
            self.step("The Updates page shows it", self.show_update)
            self.step("Apply the update from the dashboard", self.apply, fatal=False)
            self.step("Roll it back from the dashboard", self.rollback, fatal=False)
            self.step("Reboot: back on the PIN lock", self.reboot_locks, fatal=False)
            status = 1 if self.failed else 0
        except SystemExit as e:
            status = e.code or 1
        finally:
            if self.args.hold and self.vm.proc:
                release = os.path.join(self.work, "release")
                log(f"holding the VM (ssh -p {self.ssh_port} root@127.0.0.1 -i {self.key}); touch {release} to end")
                while not os.path.exists(release) and self.vm.proc.poll() is None:
                    time.sleep(5)
            report["steps"] = self.steps
            report["issues"] = self.issues
            report["passed"] = status == 0
            report["finished"] = time.strftime("%FT%TZ", time.gmtime())
            report["http_requests"] = self.files.requests
            with open(os.path.join(self.out, "report.json"), "w") as f:
                json.dump(report, f, indent=2)
            self.vm.kill()
            self.garage.stop()
            self.files.stop()
            if not self.args.keep_work:
                shutil.rmtree(self.work, ignore_errors=True)
            log(f"{'PASSED' if status == 0 else 'FAILED'}; report in {self.out}/report.json")
        return status

    def interactive(self, display):
        self.garage.start()
        cmd = self.vm.command(self.args.iso, display)
        print(f"""
  Garage (S3) for the Storage step, as the VM sees it:
    endpoint    {GUEST_S3}
    region      garage
    bucket      {BUCKET}
    access key  {self.garage.key_id}
    secret key  {self.garage.secret}
  The host is 10.0.2.2 inside the VM: use it as the proxy allowed on 8080.
  After the reboot: ssh -p {self.ssh_port} root@127.0.0.1 (with a key you added in Access),
  atticd on http://127.0.0.1:{self.attic_port}/.
  The disk lives in {self.work} until the VM stops.
""", flush=True)
        try:
            return subprocess.run(cmd).returncode
        finally:
            self.garage.stop()
            self.files.stop()
            if not self.args.keep_work:
                shutil.rmtree(self.work, ignore_errors=True)


def main():
    global LOG
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--iso", required=True)
    p.add_argument("--system", required=True, help="the appliance system the ISO installs")
    p.add_argument("--update", required=True, help="a second appliance system, published as the fake update")
    p.add_argument("--ovmf", required=True, help="directory with OVMF_CODE.fd and OVMF_VARS.fd")
    p.add_argument("--out", default="attic-e2e-out")
    p.add_argument("--work", help="scratch directory (disk image, Garage); default: a new temp dir")
    p.add_argument("--keep-work", action="store_true")
    p.add_argument("--hold", action="store_true", help="keep the VM running at the end (or on a failure) until WORK/release exists")
    p.add_argument("--interactive", action="store_true", help="boot the ISO in a window instead of testing")
    p.add_argument("--display", default=os.environ.get("ATTIC_VM_DISPLAY", "sdl"))
    p.add_argument("--boot-timeout", type=int, default=1800)
    p.add_argument("--install-timeout", type=int, default=3600)
    args = p.parse_args()
    args.system = os.path.realpath(args.system)
    args.update = os.path.realpath(args.update)
    for k in ("AWS_ACCESS_KEY_ID", "AWS_SECRET_ACCESS_KEY", "AWS_CA_BUNDLE"):
        os.environ.pop(k, None)
    e = E2E(args)
    if args.interactive:
        sys.exit(e.interactive(args.display))
    LOG = open(os.path.join(e.out, "e2e.log"), "a")
    sys.exit(e.run())


if __name__ == "__main__":
    main()
