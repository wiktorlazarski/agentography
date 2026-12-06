#!/usr/bin/env python3
"""Build the desktop catalog from pinned public GitHub archives."""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import sys
import tarfile
import tempfile
import tomllib
from urllib.error import HTTPError
from urllib.parse import quote
from urllib.request import urlopen

from catalog_topics import classify


ROOT = Path(__file__).resolve().parents[1]
COMPONENTS = 'cli-tool/components/'
TEMPLATES = 'cli-tool/templates'
DASHBOARD = 'dashboard/public/components.json'
REVISION = re.compile(r'[0-9a-f]{40}')
REPOSITORY = re.compile(r'[\w.-]+/[\w.-]+', re.ASCII)
ARCHIVE_LIMIT = 256 * 1024**2
SNAPSHOT_LIMIT = 512 * 1024**2


def safe_path(path):
    return (path and '\\' not in path and not any(ord(c) < 32 for c in path)
            and all(part not in {'', '.', '..'} for part in path.split('/')))


def within(path, root):
    return not root or path.startswith(root + '/')


def join(root, path):
    return f'{root}/{path}' if root else path


class Snapshot:
    def __init__(self, path, select, expected=None):
        self.files = {}
        self.links = []
        total = 0
        with tarfile.open(path, 'r|gz') as archive:
            for member in archive:
                relative = member.name.partition('/')[2]
                if not relative or not select(relative):
                    continue
                if not safe_path(relative):
                    raise ValueError(f'Unsafe archive path {relative!r} in {path.name}')
                if member.issym() or member.islnk():
                    self.links.append(relative)
                if member.isfile():
                    if relative in self.files:
                        raise ValueError(f'Duplicate archive path {relative} in {path.name}')
                    total += member.size
                    if total > SNAPSHOT_LIMIT:
                        raise ValueError(f'Selected files in {path.name} exceed {SNAPSHOT_LIMIT // 1024**2} MiB')
                    self.files[relative] = (archive.extractfile(member).read(), bool(member.mode & 0o111))
            self.revision = archive.pax_headers.get('comment', '')
        if not REVISION.fullmatch(self.revision) or (expected and self.revision != expected):
            raise ValueError(f'Invalid or unexpected snapshot revision in {path.name}')

    def read(self, path):
        return self.files[path][0]

    def json(self, path):
        return json.loads(self.read(path))

    def under(self, directory):
        return (path for path in self.files if within(path, directory))

    def asset(self, path, *, executable=False, relative_path=None):
        data, mode = self.files[path]
        result = {'path': path, 'sha256': hashlib.sha256(data).hexdigest(),
                  'executable': executable or mode}
        if relative_path is not None:
            result['relative_path'] = relative_path
        return result


def fetch_archive(repository, ref, cache):
    if not REPOSITORY.fullmatch(repository) or '..' in repository or '.' in repository.split('/'):
        raise ValueError(f'Invalid GitHub repository {repository!r}')
    pinned = REVISION.fullmatch(ref)
    destination = cache / repository / (ref + '.tar.gz' if pinned else 'branch.tar.gz')
    if pinned and destination.is_file():
        return destination
    destination.parent.mkdir(parents=True, exist_ok=True)
    url = f'https://codeload.github.com/{repository}/tar.gz/{quote(ref, safe="/")}'
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        download = Path(tmp) / 'archive.tar.gz'
        with urlopen(url, timeout=60) as response, download.open('wb') as output:
            total = 0
            while chunk := response.read(1024 * 1024):
                total += len(chunk)
                if total > ARCHIVE_LIMIT:
                    raise ValueError(f'{repository} archive exceeds {ARCHIVE_LIMIT // 1024**2} MiB')
                output.write(chunk)
        download.replace(destination)
    return destination


def markdown_header(data):
    """Read display strings from common frontmatter forms; leave source bytes intact."""
    lines = data.decode('utf-8-sig', errors='replace').splitlines()
    if not lines or lines[0].strip() != '---':
        return {}
    fields = {}
    for i, line in enumerate(lines[1:], 1):
        if line.strip() in ('---', '...'):
            break
        found = re.fullmatch(r'(name|description):\s*(.*)', line)
        if found is None:
            continue
        key, value = found.groups()
        if not value.startswith(('"', "'")):
            body = [] if not value or value[0] in '|>' else [value]
            for part in lines[i + 1:]:
                if part and not part[0].isspace():
                    break
                body.append(part.strip())
            value = '\n'.join(body).strip()
        elif value.startswith('"') and value.endswith('"'):
            try:
                value = json.loads(value)
            except json.JSONDecodeError:
                value = value[1:-1]
        elif value.startswith("'") and value.endswith("'"):
            value = value[1:-1].replace("''", "'")
        fields[key] = value
    return fields


def brief(description):
    paragraphs = re.split(r'\n\s*\n|<example>|\\n\\n', description.strip(), maxsplit=1)
    first = ' '.join(paragraphs[0].split())
    return first if len(first) <= 480 else first[:479].rsplit(' ', 1)[0] + '…'


def variant(format, path, files, **extra):
    return {'format': format, 'path': path, 'files': sorted(files, key=lambda a: a['path']), **extra}


def row(source, primary, kind, category, variants, metadata=None):
    metadata = metadata or {}
    entry = {'id': f'{source["id"]}:{primary}', 'source': source['id'], 'kind': kind,
             'category': metadata.get('category') or category,
             'name': metadata.get('name') or PurePosixPath(primary).stem,
             'description': brief(metadata.get('description') or '')}
    entry['discovery_category'], entry['discovery_topic'] = classify(entry)
    entry['variants'] = variants
    return entry


def agency_entries(source, snapshot, _cache):
    divisions = snapshot.json('divisions.json')['divisions']
    for division, details in divisions.items():
        paths = [path for path in snapshot.under(division) if path.endswith('.md')]
        if not paths:
            raise ValueError(f'Agency division {division} has no agents')
        for path in paths:
            metadata = markdown_header(snapshot.read(path))
            if 'name' not in metadata or 'description' not in metadata:
                raise ValueError(f'Agency agent lacks catalog frontmatter: {path}')
            formats = [variant('claude_code', path, [snapshot.asset(path)])]
            native = f'integrations/codex/agents/{PurePosixPath(path).stem}.toml'
            if native in snapshot.files:
                formats.append(variant('codex', native, [snapshot.asset(native)]))
            yield row(source, path, 'agent', details['label'], formats, metadata)


def config_assets(snapshot, path, data):
    parent = str(PurePosixPath(path).parent)
    assets = {path: snapshot.asset(path)}
    notices = []
    for item in data.get('supportingFiles', []):
        if not safe_path(item['source']):
            raise ValueError(f'Unsafe supporting file in {path}: {item["source"]!r}')
        support = join(parent, item['source'])
        if support not in snapshot.files:
            raise ValueError(f'Missing supporting file {support} in {path}')
        assets[support] = snapshot.asset(support, executable=item.get('executable', False))
        if item['destination'].startswith('~/'):
            notices.append('Upstream places some supporting files in your home directory.')
    config = json.dumps({key: value for key, value in data.items()
                         if key not in {'description', 'tags', 'supportingFiles'}})
    for support in snapshot.under(parent):
        if support in assets or PurePosixPath(support).suffix not in {'.sh', '.py', '.js'}:
            continue
        basename = PurePosixPath(support).name
        if re.search(r'(?<![\w.-])' + re.escape(basename) + r'(?![\w.-])', config):
            assets[support] = snapshot.asset(support)
    return assets.values(), ' '.join(dict.fromkeys(notices))


def legal_assets(snapshot, root, selected):
    for names in (('LICENSE', 'LICENSE.md', 'LICENSE.txt', 'COPYING', 'COPYING.md', 'COPYING.txt'),
                  ('NOTICE', 'NOTICE.md', 'NOTICE.txt')):
        if any(join(root, name) in selected for name in names):
            continue
        for folder in dict.fromkeys((root, '')):
            legal = next((name for name in names if join(folder, name) in snapshot.files), None)
            if legal:
                yield snapshot.asset(join(folder, legal), relative_path=legal if folder != root else None)
                break


def external_variants(snapshot, pointer, kind, cache):
    manifest = snapshot.json(pointer)
    repository, revision, root = manifest['repo'], manifest['commit'], manifest.get('path', '').rstrip('/')
    include = [path.rstrip('/') for path in manifest.get('include', [])]
    if (not REVISION.fullmatch(revision) or (root and not safe_path(root))
            or any(not safe_path(path) for path in include)):
        raise ValueError(f'Invalid external manifest {pointer}')
    try:
        archive = fetch_archive(repository, revision, cache)
        external = Snapshot(archive, lambda path: within(path, root) or '/' not in path, revision)
    except HTTPError as error:
        if error.code not in {404, 410}:
            raise
        message = f'Pinned upstream package {repository} at {revision[:12]} could not be indexed.'
        print(f'{pointer}: {error}', file=sys.stderr)
        return [variant('portable' if kind == 'skill' else 'claude_code', pointer, [], notice=message)]
    selected = [path for path in external.under(root) if not include or
                any(path == join(root, item) or within(path, join(root, item)) for item in include)]
    assets = [external.asset(path) for path in selected] + list(legal_assets(external, root, selected))
    source_details = {'repository': repository, 'revision': revision, 'upstream_path': pointer}
    if kind == 'skill':
        primary = join(root, 'SKILL.md')
        if primary in selected:
            notices = []
            if requires := manifest.get('requires'):
                notices.append(f'This skill also requires {", ".join(requires)}. Preview and install those skills separately.')
            if any(within(path, root) for path in external.links):
                notices.append('The upstream skill contains symbolic links. The package includes its regular files.')
            if notices:
                source_details['notice'] = ' '.join(notices)
            return [variant('portable', primary, assets, **source_details)]
    else:
        standard = join(root, 'plugin.json')
        claude = join(root, '.claude-plugin/plugin.json')
        codex = join(root, '.codex-plugin/plugin.json')
        if not any(within(path, root) for path in external.links):
            formats = []
            if claude in selected or standard in selected:
                formats.append(variant('claude_code', claude if claude in selected else standard, assets,
                                       **source_details))
            if standard in selected and 'com.openai' in external.json(standard).get('extensions', {}):
                formats.append(variant('codex', standard, assets, **source_details))
            elif codex in selected:
                formats.append(variant('codex', codex, assets, **source_details))
            if formats:
                return formats
    print(f'{pointer}: no complete {kind} package at {repository}/{root}', file=sys.stderr)
    return [variant('portable' if kind == 'skill' else 'claude_code', pointer, [],
                    notice='The pinned upstream package is missing its expected manifest or contains unpackable links.')]


def template_assets(snapshot, path):
    language = path.partition('/examples/')[0]
    files = {}
    for layer in dict.fromkeys((language, path)):
        for file in snapshot.under(layer):
            relative = file.removeprefix(layer + '/')
            if relative.startswith('examples/'):
                continue
            if relative.startswith('agents/') and relative.endswith('.md'):
                relative = '.claude/' + relative
            override = relative if file != join(path, relative) else None
            files[relative] = snapshot.asset(file, relative_path=override)
    return list(files.values())


def templates_entries(source, snapshot, cache):
    dashboard = snapshot.json(DASHBOARD)
    simple = {'agents': ('agent', '.md'), 'commands': ('command', '.md'), 'hooks': ('hook', '.json'),
              'loops': ('loop', '.md'), 'mcps': ('mcp', '.json'), 'settings': ('setting', '.json')}
    for folder, (kind, suffix) in simple.items():
        base = COMPONENTS + folder + '/'
        metadata = {base + item['path']: item for item in dashboard[folder]}
        found = set()
        for path in snapshot.under(base.rstrip('/')):
            parsed = {}
            if kind == 'agent' and not PurePosixPath(path).suffix:
                parsed = markdown_header(snapshot.read(path))
                if 'name' not in parsed:
                    continue
            elif not path.endswith(suffix):
                continue
            if kind == 'hook' and '/' not in path.removeprefix(base) and path not in metadata:
                if 'hooks' not in snapshot.json(path):
                    continue
            found.add(path)
            assets = [snapshot.asset(path)]
            notice = ''
            if kind in {'hook', 'setting'}:
                parsed = snapshot.json(path)
                assets, notice = config_assets(snapshot, path, parsed)
            if kind in {'agent', 'command', 'loop'}:
                parsed = markdown_header(snapshot.read(path))
            if kind == 'agent' and '/obsidian-ops-team/' in path:
                scripts = list(snapshot.under(base + 'obsidian-ops-team/Scripts'))
                content = snapshot.read(path)
                referenced = [snapshot.asset(p) for p in scripts if PurePosixPath(p).name.encode() in content]
                assets.extend(referenced)
                if referenced:
                    notice = 'Upstream uses machine-specific paths to Obsidian vault scripts. Update those paths after copying the files.'
            category = path.removeprefix(base).partition('/')[0] if '/' in path.removeprefix(base) else 'General'
            yield row(source, path, kind, category,
                      [variant('claude_code', path, assets, **({'notice': notice} if notice else {}))],
                      {**parsed, **metadata.get(path, {})})
        if not found or metadata.keys() - found:
            raise ValueError(f'{folder} has missing catalog files: {sorted(metadata.keys() - found)}')

    for folder, kind in (('skills', 'skill'), ('plugins', 'plugin')):
        base = COMPONENTS + folder + '/'
        metadata = {base + item['path']: item for item in dashboard[folder]}
        vendored = {p.removesuffix('/SKILL.md'): p for p in snapshot.under(base.rstrip('/'))
                    if kind == 'skill' and p.endswith('/SKILL.md')}
        pointers = {p.removesuffix('/source.json'): p for p in snapshot.under(base.rstrip('/'))
                    if p.endswith('/source.json') and p.removeprefix(base).count('/') == 2}
        if missing := metadata.keys() - (vendored.keys() | pointers.keys()):
            raise ValueError(f'{folder} has missing catalog packages: {sorted(missing)}')
        for root in sorted(vendored.keys() | pointers.keys()):
            primary = vendored.get(root) or pointers[root]
            category = root.removeprefix(base).partition('/')[0] if '/' in root.removeprefix(base) else 'General'
            if root in vendored:
                assets = [snapshot.asset(p) for p in snapshot.under(root)]
                formats = [variant('portable', primary, assets)]
                info = markdown_header(snapshot.read(primary))
            else:
                formats = external_variants(snapshot, primary, kind, cache)
                info = {'name': PurePosixPath(root).name}
            yield row(source, primary, kind, category, formats, {**info, **metadata.get(root, {})})

    base = COMPONENTS + 'mods/'
    mods = {path.removesuffix('/.claude-plugin/plugin.json'): path for path in snapshot.under(base.rstrip('/'))
            if path.endswith('/.claude-plugin/plugin.json')}
    mod_metadata = {base + item['path']: item for item in dashboard['mods']}
    if missing := mod_metadata.keys() - mods.keys():
        raise ValueError(f'Mods have missing catalog packages: {sorted(missing)}')
    for package, manifest in mods.items():
        assets = [snapshot.asset(path) for path in snapshot.under(package)]
        yield row(source, manifest, 'mod', package.removeprefix(base).partition('/')[0],
                  [variant('claude_code', manifest, assets,
                           notice='This mod uses Claude Code function hooks. Activation requires a compatible Claude Code runtime.')],
                  {**snapshot.json(manifest), **mod_metadata.get(package, {})})

    base = COMPONENTS + 'sandbox/'
    sandbox_dirs = set()
    for item in dashboard['sandbox']:
        path = base + item['path']
        sandbox = path.removeprefix(base).partition('/')[0]
        sandbox_dirs.add(sandbox)
        yield row(source, path, 'sandbox', sandbox,
                  [variant('claude_code', path, [snapshot.asset(path)],
                           notice='This file is part of an upstream sandbox runner that requires its own setup.')], item)
    for sandbox in sorted(sandbox_dirs):
        path = base + sandbox
        yield row(source, path, 'sandbox', sandbox,
                  [variant('claude_code', path, [snapshot.asset(p) for p in snapshot.under(path)],
                           notice='This sandbox requires the upstream runner and its platform dependencies.')],
                  {'name': f'{sandbox} sandbox'})

    template_metadata = {}
    for item in dashboard['templates']:
        language = item.get('language') or item['name']
        base = f'{TEMPLATES}/{language}'
        path = join(base, f'examples/{item["name"]}') if item['subtype'] == 'framework' else base
        template_metadata[path] = item
    for file in snapshot.under(TEMPLATES):
        language, *parts = file.removeprefix(TEMPLATES + '/').split('/')
        if not parts:
            continue
        base = f'{TEMPLATES}/{language}'
        if parts[0] == 'examples' and len(parts) >= 3:
            template_metadata.setdefault(join(base, '/'.join(parts[:2])), {'name': parts[1], 'category': 'frameworks'})
        else:
            template_metadata.setdefault(base, {'name': language, 'category': 'languages'})
    for path, item in template_metadata.items():
        assets = template_assets(snapshot, path)
        if not assets:
            raise ValueError(f'Template has no tracked files: {path}')
        message = None
        if all(a['path'].endswith('/README.md') for a in assets):
            message = 'Upstream currently ships documentation only for this language template.'
        elif '/examples/' in path:
            message = 'This preview includes the language defaults. Framework files take precedence where paths overlap.'
        yield row(source, path, 'template', item['category'],
                  [variant('claude_code', path, assets, **({'notice': message} if message else {}))], item)


def project_entries(source, snapshot, _cache):
    entries = defaultdict(list)
    metadata = {}
    roots = (('.claude/agents', 'claude_code', 'agent', '.md'), ('.codex/agents', 'codex', 'agent', '.toml'),
             ('.claude/commands', 'claude_code', 'command', '.md'), ('.claude/skills', 'claude_code', 'skill', '/SKILL.md'),
             ('.agents/skills', 'codex', 'skill', '/SKILL.md'))
    for root, format, kind, suffix in roots:
        for path in snapshot.under(root):
            if not path.endswith(suffix):
                continue
            name = path.removeprefix(root + '/').removesuffix(suffix)
            key = (kind, name)
            if kind == 'skill':
                directory = path.removesuffix(suffix)
                bundle = variant(format, path, (snapshot.asset(p) for p in snapshot.under(directory)))
                if any(within(link, directory) for link in snapshot.links):
                    bundle['notice'] = 'This package omits linked files from the upstream skill.'
            else:
                bundle = variant(format, path, [snapshot.asset(path)])
            entries[key].append(bundle)
            fields = tomllib.loads(snapshot.read(path).decode()) if suffix == '.toml' else markdown_header(snapshot.read(path))
            metadata[key] = {'name': PurePosixPath(name).name, **fields}
    for (kind, name), variants in entries.items():
        yield row(source, f'{kind}/{name}', kind, 'General', variants, metadata[kind, name])


def project_adapter(config):
    if 'path' not in config:
        return lambda path: path.startswith(('.claude/', '.codex/', '.agents/')), project_entries

    primary = config['path']
    legal_files = config.get('legal_files', ['LICENSE'])
    if not safe_path(primary) or not all(safe_path(path) for path in legal_files):
        raise ValueError(f'Unsafe component path in {config["id"]}')
    root = str(PurePosixPath(primary).parent)
    if primary.endswith('/SKILL.md'):
        kind, format = 'skill', 'portable'
    elif primary.endswith('.toml'):
        kind, format = 'agent', 'codex'
    elif primary.endswith('.md'):
        kind, format = 'agent', 'claude_code'
    else:
        raise ValueError(f'Unknown component format: {primary}')

    def select(path):
        return path == primary or path in legal_files or (kind == 'skill' and within(path, root))

    def entries(source, snapshot, _cache):
        if snapshot.links:
            raise ValueError(f'Selected component contains an archive link: {snapshot.links[0]}')
        missing = {primary, *legal_files} - snapshot.files.keys()
        if missing:
            raise ValueError(f'{source["id"]} is missing required files: {sorted(missing)}')
        data = snapshot.read(primary)
        metadata = tomllib.loads(data.decode()) if format == 'codex' else markdown_header(data)
        if not metadata.get('name') or not metadata.get('description'):
            raise ValueError(f'Component lacks a name or description: {primary}')
        assets = [snapshot.asset(path) for path in snapshot.files if path not in legal_files]
        occupied = {PurePosixPath(file['path']).relative_to(root).parts[0].casefold() for file in assets}
        for path in legal_files:
            name = PurePosixPath(path).name
            if name.casefold() in occupied:
                raise ValueError(f'Legal file {path} conflicts with a bundle destination in {primary}: {name}')
            assets.append(snapshot.asset(path, relative_path=name))
            occupied.add(name.casefold())
        notes = {'notice': config['notice']} if 'notice' in config else {}
        yield row(source, primary, kind, config['category'], [variant(format, primary, assets, **notes)], metadata)

    return select, entries


ADAPTERS = {'agency': (lambda _path: True, agency_entries),
            'templates': (lambda path: path == DASHBOARD or path.startswith((COMPONENTS, TEMPLATES + '/')), templates_entries)}


def build(registry, previous, archives, cache, latest):
    sources, entries = [], []
    for config in registry:
        id = config['id']
        select, adapter = project_adapter(config) if config['adapter'] == 'project' else ADAPTERS[config['adapter']]
        pin = None if latest else previous.get(id)
        ref = pin or f'refs/heads/{config["branch"]}'
        archive = archives.get(id) or fetch_archive(config['repository'], ref, cache)
        snapshot = Snapshot(archive, select, pin)
        source = {key: config[key] for key in ('id', 'name', 'repository')}
        source['revision'] = snapshot.revision
        rows = list(adapter(source, snapshot, cache))
        if not rows:
            raise ValueError(f'{id} produced no catalog entries')
        ids = {row['id'] for row in rows}
        if len(ids) != len(rows):
            raise ValueError(f'{id} produced duplicate catalog IDs')
        print(f'{id} {source["revision"][:12]}: {dict(sorted(Counter(row["kind"] for row in rows).items()))}')
        sources.append(source)
        entries.extend(rows)
    entries.sort(key=lambda item: (item['name'].casefold(), item['id']))
    return {'sources': sources, 'entries': entries}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--sources', type=Path, default=ROOT / 'catalog/sources.json')
    parser.add_argument('--output', type=Path, default=ROOT / 'catalog/index.json')
    parser.add_argument('--cache-dir', type=Path, help='Cache of pinned <owner>/<repo>/<sha>.tar.gz files')
    parser.add_argument('--archive', action='append', default=[], metavar='SOURCE=FILE', help='Use a local GitHub tar.gz snapshot')
    parser.add_argument('--latest', action='store_true', help='Resolve the configured branches instead of the recorded pins')
    parser.add_argument('--check', action='store_true', help='Check reproducibility without updating the index')
    args = parser.parse_args()
    try:
        registry = json.loads(args.sources.read_text(encoding='utf-8'))
        ids = [item['id'] for item in registry]
        if not ids or len(ids) != len(set(ids)):
            raise ValueError('The source registry must have distinct source IDs')
        old = args.output.read_bytes() if args.output.is_file() else b''
        previous = {source['id']: source['revision'] for source in json.loads(old)['sources']} if old else {}
        mappings = [pair.split('=', 1) for pair in args.archive]
        archives = {id: Path(path) for id, path in mappings}
        if not archives.keys() <= set(ids):
            raise ValueError('An --archive mapping names an unknown source')
        with tempfile.TemporaryDirectory(prefix='eam-catalog-') as tmp:
            catalog = build(registry, previous, archives, args.cache_dir or Path(tmp), args.latest)
        new = (json.dumps(catalog, ensure_ascii=False, indent=2) + '\n').encode()
        if args.check:
            if new != old:
                raise ValueError(f'{args.output} differs from regenerated catalog')
        elif new != old:
            args.output.parent.mkdir(parents=True, exist_ok=True)
            with tempfile.TemporaryDirectory(dir=args.output.parent) as tmp:
                replacement = Path(tmp) / 'index.json'
                replacement.write_bytes(new)
                replacement.replace(args.output)
    except (KeyError, OSError, TypeError, ValueError, tarfile.TarError) as error:
        parser.exit(1, f'Catalog refresh failed: {error}\n')


if __name__ == '__main__':
    main()
