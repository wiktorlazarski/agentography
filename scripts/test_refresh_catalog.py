import hashlib
import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest

from refresh_catalog import Snapshot, build, config_assets, external_variants, project_entries, template_assets


REVISION = 'a' * 40


def archive(path, files, links=()):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tarfile.open(path, 'w:gz', pax_headers={'comment': REVISION}) as stream:
        for name, content in files.items():
            info = tarfile.TarInfo(f'test-repo/{name}')
            info.size = len(content)
            stream.addfile(info, io.BytesIO(content))
        for name, kind, target in links:
            info = tarfile.TarInfo(f'test-repo/{name}')
            info.type = kind
            info.linkname = target
            stream.addfile(info)
    return path


class CatalogTests(unittest.TestCase):
    def test_external_skill_honors_include_and_inherits_license(self):
        pointer = 'cli-tool/components/skills/testing/example/source.json'
        manifest = {'repo': 'test/skills', 'commit': REVISION, 'path': 'skills/example',
                    'include': ['SKILL.md', 'references'], 'requires': ['testing/other']}
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = Snapshot(archive(root / 'catalog.tar.gz', {pointer: json.dumps(manifest).encode()}), bool)
            archive(root / 'test/skills' / f'{REVISION}.tar.gz', {
                'LICENSE': b'License notice',
                'skills/example/SKILL.md': b'Skill',
                'skills/example/docs/unused.md': b'Excluded',
                'skills/example/references/guide.md': b'Included',
            })
            (bundle,) = external_variants(source, pointer, 'skill', root)
            self.assertEqual(bundle['upstream_path'], pointer)
            self.assertIn('testing/other', bundle['notice'])
            self.assertEqual([item['path'] for item in bundle['files']], [
                'LICENSE', 'skills/example/SKILL.md', 'skills/example/references/guide.md',
            ])
            self.assertEqual(bundle['files'][0]['relative_path'], 'LICENSE')
            self.assertEqual(bundle['files'][0]['sha256'], hashlib.sha256(b'License notice').hexdigest())

    def test_hook_assets_include_explicit_and_conventional_references(self):
        primary = 'hooks/case/hook.json'
        with tempfile.TemporaryDirectory() as tmp:
            source = Snapshot(archive(Path(tmp) / 'source.tar.gz', {
                primary: b'{}',
                'hooks/case/run.sh': b'Runner',
                'hooks/case/prepare.py': b'Prepare',
                'hooks/case/unrelated.sh': b'Unused',
            }), bool)
            assets, notice = config_assets(source, primary, {
                'supportingFiles': [{'source': 'run.sh', 'destination': '~/.claude/hooks/run.sh', 'executable': True}],
                'hooks': {'SessionStart': [{'hooks': [{'command': 'python3 .claude/hooks/prepare.py'}]}]},
            })
            self.assertEqual({item['path']: item['executable'] for item in assets}, {
                primary: False, 'hooks/case/run.sh': True, 'hooks/case/prepare.py': False,
            })
            self.assertIn('home directory', notice)

    def test_project_adapter_pairs_native_agent_formats(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Snapshot(archive(Path(tmp) / 'source.tar.gz', {
                '.claude/agents/review.md': b'---\nname: review\ndescription: Review changes\n---\nInstructions',
                '.codex/agents/review.toml': b'name = "review"\ndescription = "Review changes"\n',
            }), bool)
            (component,) = project_entries({'id': 'test'}, source, Path(tmp))
            self.assertEqual(component['id'], 'test:agent/review')
            self.assertEqual([item['format'] for item in component['variants']], ['claude_code', 'codex'])

    def test_project_skill_discloses_omitted_links_only_in_affected_bundle(self):
        codex = '.agents/skills/notes'
        claude = '.claude/skills/notes'
        sibling = '.agents/skills/note'
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = Snapshot(archive(root / 'source.tar.gz', {
                codex + '/SKILL.md': b'Notes',
                codex + '/guide.txt': b'Guide',
                claude + '/SKILL.md': b'Notes',
                sibling + '/SKILL.md': b'Note',
            }, links=[
                (codex + '/alias.txt', tarfile.SYMTYPE, 'guide.txt'),
                (codex + '/copy.txt', tarfile.LNKTYPE, f'test-repo/{codex}/guide.txt'),
            ]), bool)
            bundles = {item['path']: item for entry in project_entries({'id': 'test'}, source, root)
                       for item in entry['variants']}
            affected = bundles[codex + '/SKILL.md']
            self.assertEqual([item['path'] for item in affected['files']], [codex + '/SKILL.md', codex + '/guide.txt'])
            self.assertIn('linked files', affected['notice'])
            self.assertNotIn('notice', bundles[claude + '/SKILL.md'])
            self.assertNotIn('notice', bundles[sibling + '/SKILL.md'])

    def test_selected_project_entries_preserve_bundles_and_exclude_siblings(self):
        primary = 'plugins/sample/skills/review/SKILL.md'
        config = {'id': 'test', 'name': 'Test', 'repository': 'test/project', 'adapter': 'project',
                  'branch': 'main', 'category': 'Testing', 'path': primary, 'notice': 'Install uv.'}
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = archive(root / 'snapshot.tar.gz', {
                primary: b'---\nname: review\ndescription: Check files\n  for problems.\n---\n',
                'plugins/sample/skills/review/scripts/check.py': b'check',
                'plugins/sample/skills/reviewer/SKILL.md': b'Sibling',
                'LICENSE': b'Terms',
                'NOTICE': b'Author',
            })
            config['legal_files'] = ['LICENSE', 'NOTICE']
            (entry,) = build([config], {'test': REVISION}, {'test': source}, root, False)['entries']
            self.assertEqual((entry['id'], entry['name'], entry['description']),
                             ('test:' + primary, 'review', 'Check files for problems.'))
            self.assertEqual((entry['discovery_category'], entry['discovery_topic'], entry['category']),
                             ('Testing & review', 'Test automation', 'Testing'))
            (bundle,) = entry['variants']
            self.assertEqual((bundle['format'], bundle['notice']), ('portable', 'Install uv.'))
            self.assertEqual({item['path']: item.get('relative_path') for item in bundle['files']}, {
                'LICENSE': 'LICENSE', 'NOTICE': 'NOTICE', primary: None,
                'plugins/sample/skills/review/scripts/check.py': None,
            })
            config['legal_files'].append('missing')
            with self.assertRaisesRegex(ValueError, 'missing required files'):
                build([config], {}, {'test': source}, root, True)

    def test_selected_skill_rejects_case_insensitive_license_collision(self):
        primary = 'skills/review/SKILL.md'
        config = {'id': 'test', 'name': 'Test', 'repository': 'test/project', 'adapter': 'project',
                  'branch': 'main', 'category': 'Testing', 'path': primary}
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = archive(root / 'snapshot.tar.gz', {
                primary: b'---\nname: review\ndescription: Check files\n---\n',
                'skills/review/License': b'Component terms',
                'LICENSE': b'Repository terms',
            })
            with self.assertRaisesRegex(ValueError, 'conflicts with a bundle destination'):
                build([config], {}, {'test': source}, root, True)

    def test_framework_layer_keeps_defaults_and_overrides_matching_destinations(self):
        language = 'cli-tool/templates/javascript-typescript'
        framework = language + '/examples/react-app'
        with tempfile.TemporaryDirectory() as tmp:
            source = Snapshot(archive(Path(tmp) / 'source.tar.gz', {
                language + '/CLAUDE.md': b'Language guidance',
                language + '/.claude/settings.json': b'{}',
                framework + '/CLAUDE.md': b'Framework guidance',
                framework + '/agents/react.md': b'Agent',
                language + '/examples/other/CLAUDE.md': b'Unrelated',
            }), bool)
            self.assertEqual({asset['path']: asset.get('relative_path')
                              for asset in template_assets(source, framework)}, {
                framework + '/CLAUDE.md': None,
                language + '/.claude/settings.json': '.claude/settings.json',
                framework + '/agents/react.md': '.claude/agents/react.md',
            })


if __name__ == '__main__':
    unittest.main()
