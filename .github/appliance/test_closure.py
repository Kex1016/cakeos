"""Tests for closure.py: python3 -m unittest discover -s .github/appliance"""

import unittest

import closure

H = "0123456789abcdfghijklmnpqrsvwxyz"[:32]


def path(name):
    return f"/nix/store/{H}-{name}"


class Packages(unittest.TestCase):
    def test_names_and_versions(self):
        cases = {
            "glibc-2.40-66": ("glibc", "2.40-66"),
            "glibc-2.40-66-bin": ("glibc", "2.40-66"),
            "linux-6.12.5": ("linux", "6.12.5"),
            "python3.12-requests-2.32.3": ("python3.12-requests", "2.32.3"),
            "mesa-25.1.0-lib": ("mesa", "25.1.0"),
            "attic-server-0.1.0-unstable-2026-01-01": ("attic-server", "0.1.0-unstable-2026-01-01"),
        }
        for name, want in cases.items():
            self.assertEqual(closure.package_of(path(name)), want, name)

    def test_unversioned_and_derivations_are_skipped(self):
        for name in ("etc", "system-path", "unit-sshd.service", "foo-1.0.drv", "source"):
            self.assertIsNone(closure.package_of(path(name)), name)

    def test_toplevel_is_not_a_package(self):
        top = path("nixos-system-attic-26.05.20261201.abc1234")
        self.assertEqual(closure.packages_of([top, path("hello-2.12")], skip={top}), {"hello": ["2.12"]})

    def test_versions_of_one_name_are_merged(self):
        got = closure.packages_of([path("openssl-3.0.1"), path("openssl-3.0.1-dev"), path("openssl-3.1.0")])
        self.assertEqual(got, {"openssl": ["3.0.1", "3.1.0"]})


class Manifest(unittest.TestCase):
    OLD = {
        "kernel": "/k1", "initrd": "/i1", "kernel_modules": "/m1",
        "packages": {"atticd": ["0.1"], "gone": ["1.0"], "same": ["2"]},
    }
    NEW = {
        "store_path": path("nixos-system-attic-26.05"),
        "kernel": "/k1", "initrd": "/i1", "kernel_modules": "/m1",
        "packages": {"atticd": ["0.2"], "fresh": ["3"], "same": ["2"]},
    }
    REV = "a" * 40

    def test_changes(self):
        self.assertEqual(
            closure.changed_packages(self.OLD["packages"], self.NEW["packages"]),
            [
                {"name": "atticd", "old": "0.1", "new": "0.2"},
                {"name": "fresh", "new": "3"},
                {"name": "gone", "old": "1.0"},
            ],
        )

    def test_kernel(self):
        self.assertFalse(closure.kernel_changed(self.OLD, self.NEW))
        self.assertTrue(closure.kernel_changed(self.OLD, {**self.NEW, "initrd": "/i2"}))

    def test_manifest_shape(self):
        m = closure.manifest(self.NEW, self.REV, "Kex1016/cakeos", self.OLD, "2026-12-03T00:00:00Z")
        self.assertEqual(
            set(m),
            {"schema", "rev", "store_path", "date", "kernel_changed", "commit_url", "changed_packages"},
        )
        self.assertEqual(m["schema"], 1)
        self.assertEqual(m["commit_url"], f"https://github.com/Kex1016/cakeos/commit/{self.REV}")
        self.assertRegex(m["store_path"], closure.STORE_PATH)

    def test_first_run_has_no_changes(self):
        m = closure.manifest(self.NEW, self.REV, "Kex1016/cakeos")
        self.assertEqual((m["kernel_changed"], m["changed_packages"]), (False, []))

    def test_bad_rev(self):
        with self.assertRaises(SystemExit):
            closure.manifest(self.NEW, "abc123", "Kex1016/cakeos")

    def test_long_fields_are_clipped(self):
        got = closure.changed_packages({"x": ["v" * 500]}, {"x": ["w"]})
        self.assertLessEqual(len(got[0]["old"]), closure.MAX_FIELD)


if __name__ == "__main__":
    unittest.main()
