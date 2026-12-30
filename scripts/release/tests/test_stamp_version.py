"""Tests of stamp-version.py against a real cargo: the stamped workspace must still load with --locked."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'stamp-version.py'


def write(root, path, text):
    target = root / path
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(text)


class StampVersionTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)

    def cargo(self, *args):
        return subprocess.run(['cargo', *args], cwd=self.root, capture_output=True, text=True, check=True).stdout

    def stamp(self, version):
        return subprocess.run([sys.executable, str(SCRIPT), version, '--root', str(self.root)],
                              capture_output=True, text=True)

    def versions(self):
        data = json.loads(self.cargo('metadata', '--locked', '--offline', '--format-version', '1'))
        return {package['name']: package['version'] for package in data['packages']}

    def test_workspace_members_take_the_version_and_the_lock_stays_valid(self):
        write(self.root, 'Cargo.toml', '[workspace]\nmembers = ["crates/*"]\nresolver = "2"\n\n'
              '[workspace.package]\nversion = "0.0.0"\nedition = "2021"\n\n'
              '[workspace.dependencies]\none = { path = "crates/one" }\n')
        for name, deps in (('one', ''), ('two', 'one.workspace = true\n')):
            write(self.root, f'crates/{name}/Cargo.toml', f'[package]\nname = "{name}"\nversion.workspace = true\n'
                  f'edition.workspace = true\n\n[dependencies]\n{deps}')
            write(self.root, f'crates/{name}/src/lib.rs', '')
        self.cargo('generate-lockfile', '--offline')
        result = self.stamp('3.1.4')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.versions(), {'one': '3.1.4', 'two': '3.1.4'})

    def test_a_single_package_and_a_prerelease(self):
        write(self.root, 'Cargo.toml', '[package]\nname = "solo"\nversion = "0.0.0"\nedition = "2021"\n')
        write(self.root, 'src/lib.rs', '')
        self.cargo('generate-lockfile', '--offline')
        result = self.stamp('2.0.0-alpha.1')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.versions(), {'solo': '2.0.0-alpha.1'})

    def test_dependencies_from_elsewhere_keep_their_version(self):
        write(self.root, 'Cargo.toml', '[package]\nname = "solo"\nversion = "0.0.0"\nedition = "2021"\n')
        other = ('\n[[package]]\nname = "dep"\nversion = "0.0.0"\n'
                 'source = "git+https://example.invalid/dep?tag=1.0.0#abc"\n')
        write(self.root, 'Cargo.lock', 'version = 4\n' + other + '\n[[package]]\nname = "solo"\nversion = "0.0.0"\n')
        self.assertEqual(self.stamp('1.2.3').returncode, 0)
        lock = (self.root / 'Cargo.lock').read_text()
        self.assertIn(other, lock)
        self.assertIn('name = "solo"\nversion = "1.2.3"\n', lock)

    def test_refuses_a_bad_version_or_a_manifest_without_the_placeholder(self):
        manifest = '[package]\nname = "solo"\nversion = "0.0.0"\n'
        write(self.root, 'Cargo.toml', manifest)
        write(self.root, 'Cargo.lock', 'version = 4\n\n[[package]]\nname = "solo"\nversion = "0.0.0"\n')
        for bad in ('v1.2.3', '1.2', '1.2.3"\nx = "'):
            self.assertNotEqual(self.stamp(bad).returncode, 0, bad)
        self.assertEqual((self.root / 'Cargo.toml').read_text(), manifest)
        write(self.root, 'Cargo.toml', '[package]\nname = "solo"\nversion = "9.9.9"\n')
        self.assertNotEqual(self.stamp('1.2.3').returncode, 0)


if __name__ == '__main__':
    unittest.main()
