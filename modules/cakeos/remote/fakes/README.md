# fakes for test_remote.nu

Shell stand-ins for the tools `cakeos-remote.nu` calls. `test_remote.nu` puts this directory
first on `PATH`. Each one appends its argv to `$FAKE_DIR/calls.log` and answers from fixture
files in `$FAKE_DIR`:

| Fake | Fixture | Missing fixture |
| --- | --- | --- |
| `busctl` | `sessions.json`, `inhibitors.json` (`busctl --json=short` output) | no sessions / inhibitors |
| `loginctl show-session <id>` | `session-<id>` (`Key=value` lines) | "no such session", exit 1 |
| `systemctl --user show <unit> -p ControlGroup --value` | `cgroup-<unit>` | empty |
| `systemctl --user list-units` | `units.txt` | empty |
| `systemctl --user cat <unit>` | `unit-<unit>` | exit 1 |
| `systemctl is-active <unit>` | `active-<unit>` | `inactive`, exit 3 |
| any `systemctl <verb>` / `systemd-run` | `rc-<verb>` / `rc-systemd-run` (an exit code) | exit 0 |
| `id -u`, `id -un` | `$FAKE_UID`, `$FAKE_USER` | 1000, majo |
