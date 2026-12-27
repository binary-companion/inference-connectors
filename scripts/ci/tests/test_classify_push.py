"""Exercise the docs-only classifier against real Git push endpoint trees."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'classify-push.py'


class ClassifyPushTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.env = dict(os.environ, GIT_CONFIG_NOSYSTEM='1', GIT_CONFIG_GLOBAL=os.devnull)
        self.git('init', '--quiet', '--object-format=sha1')
        self.git('config', 'user.name', 'Fixture')
        self.git('config', 'user.email', 'fixture@example.com')
        self.git('config', 'diff.renames', 'true')
        self.write('README.md', 'original readme\n')
        self.write('src/lib.rs', 'original source\n')
        self.before = self.commit()

    def git(self, *args):
        return subprocess.run(['git', *args], cwd=self.root, env=self.env, check=True,
                              capture_output=True, text=True).stdout.strip()

    def write(self, path, content='changed\n'):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(content, encoding='utf-8')

    def commit(self):
        self.git('add', '--all')
        self.git('commit', '--quiet', '--allow-empty', '-m', 'fixture')
        return self.git('rev-parse', 'HEAD')

    def assert_classification(self, expected, after, before=None):
        result = subprocess.run([sys.executable, str(SCRIPT), self.before if before is None else before, after],
                                cwd=self.root, env=self.env, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, expected + '\n')

    def test_documentation_with_spaces_unicode_and_newline_in_paths(self):
        self.write('README.md')
        self.write('docs/deep/guide with spaces é\nand newline.md')
        self.assert_classification('docs-only', self.commit())

    def test_checks_full_push_not_just_the_last_commit(self):
        self.write('src/lib.rs')
        middle = self.commit()
        self.write('docs/guide.md')
        after = self.commit()
        self.assert_classification('not-docs-only', after)
        self.assert_classification('docs-only', after, before=middle)

    def test_code_only(self):
        self.write('src/lib.rs')
        self.assert_classification('not-docs-only', self.commit())

    def test_mode_only_change_is_not_docs_only(self):
        self.git('update-index', '--chmod=+x', 'README.md')
        self.git('commit', '--quiet', '-m', 'make README executable')
        after = self.git('rev-parse', 'HEAD')
        self.assert_classification('not-docs-only', after)
        self.assert_classification('not-docs-only', self.before, before=after)

    def test_symlink_at_a_docs_path_is_not_docs_only(self):
        path = self.root / 'docs' / 'guide.md'
        path.parent.mkdir()
        path.symlink_to('../src/lib.rs')
        added = self.commit()
        self.assert_classification('not-docs-only', added)
        path.unlink()
        self.write('docs/guide.md')
        replaced = self.commit()
        self.assert_classification('not-docs-only', replaced, before=added)
        self.assert_classification('not-docs-only', self.before, before=added)
        self.assert_classification('not-docs-only', self.before)

    def test_excludes_packaged_legal_files_workflows_and_build_inputs(self):
        # Licence and notice files, workflows, PR templates, manifests and anything that is not
        # Markdown under docs/ are not documentation.
        before = self.before
        for path in ('THIRD-PARTY-NOTICES.md', 'LICENSE', 'docs/nested/LICENSE.md', 'docs/licensing.md',
                     '.github/workflows/release.yml', '.github/pull_request_template.md',
                     'docs/build.sh', 'Cargo.toml', 'tests/README.md'):
            with self.subTest(path=path):
                self.write(path)
                after = self.commit()
                self.assert_classification('not-docs-only', after, before=before)
                before = after

    def test_checks_both_rename_paths_in_either_direction(self):
        (self.root / 'docs').mkdir()
        self.git('mv', 'src/lib.rs', 'docs/guide.md')
        after = self.commit()
        self.assert_classification('not-docs-only', after)
        self.assert_classification('not-docs-only', self.before, before=after)

    def test_rename_between_documentation_paths_is_docs_only(self):
        (self.root / 'docs').mkdir()
        self.git('mv', 'README.md', 'docs/guide.md')
        self.assert_classification('docs-only', self.commit())

    def test_empty_diff_is_not_docs_only(self):
        self.assert_classification('not-docs-only', self.commit())

    def test_invalid_or_unavailable_endpoint_is_not_docs_only(self):
        self.write('docs/guide.md')
        after = self.commit()
        blob = self.git('rev-parse', 'HEAD:docs/guide.md')
        for invalid in ('', '0' * 40, 'f' * 40, 'HEAD', self.before[:12], blob):
            with self.subTest(invalid=invalid):
                self.assert_classification('not-docs-only', after, before=invalid)
                self.assert_classification('not-docs-only', invalid)


if __name__ == '__main__':
    unittest.main()
