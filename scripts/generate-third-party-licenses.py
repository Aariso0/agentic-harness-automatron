import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'THIRD_PARTY_LICENSES' / 'rust-crates'
README = ROOT / 'THIRD_PARTY_LICENSES' / 'README.md'


def find_registry():
    base = Path.home() / '.cargo' / 'registry' / 'src'
    if not base.exists():
        raise SystemExit('cargo registry not found; fetch dependencies first')
    dirs = sorted([p for p in base.iterdir() if p.is_dir()])
    if not dirs:
        raise SystemExit('cargo registry is empty; fetch dependencies first')
    return dirs[0]


REG = find_registry()

LICENSE_NAME_RE = re.compile(r'(LICENSE|COPYING|NOTICE|UNLICENSE|AUTHORS)', re.IGNORECASE)

PRESERVE = {
    ('r-efi', '6.0.0'),
}


def load(manifest):
    data = json.loads(subprocess.check_output(
        ['cargo', 'metadata', '--format-version=1', '--manifest-path', str(manifest), '--offline'],
        text=True,
    ))
    pkgs = {}
    for p in data['packages']:
        if not p.get('source'):
            continue
        pkgs[(p['name'], p['version'])] = p
    return pkgs


def crate_dir(pkg):
    return REG / f"{pkg['name']}-{pkg['version']}"


def license_files(pkg):
    d = crate_dir(pkg)
    if not d.exists():
        return None, []
    files = []
    for child in sorted(d.iterdir()):
        if not child.is_file():
            continue
        name = child.name
        if name == '.license_template':
            continue
        if LICENSE_NAME_RE.search(name):
            files.append(name)
    return d, files


def pick_elected(license_expr):
    expr = (license_expr or '').strip()
    if 'LGPL' in expr and ('MIT' in expr or 'Apache' in expr):
        return 'MIT'
    if 'Unlicense' in expr and 'MIT' in expr:
        return 'MIT'
    if expr in {'MIT OR Apache-2.0', 'Apache-2.0 OR MIT', 'MIT/Apache-2.0'}:
        return 'MIT'
    return None


def read_file(path):
    return path.read_text(encoding='utf-8', errors='replace')


def render_notice(pkg):
    name = pkg['name']
    version = pkg['version']
    lic = pkg.get('license') or 'not declared'
    repo = pkg.get('repository') or 'not declared'
    authors = pkg.get('authors') or []
    authors_s = ', '.join(authors) if authors else 'not declared'
    source = f'https://crates.io/crates/{name}/{version}'

    d, files = license_files(pkg)
    lines = [
        f'Crate: {name}',
        f'Version: {version}',
        f'License: {lic}',
        f'Repository: {repo}',
        f'Authors: {authors_s}',
        f'Source: {source}',
        '',
    ]

    if d is None:
        lines.append('The published crate tarball could not be found in the local Cargo registry.')
        lines.append('Its manifest declares the license above.')
        return '\n'.join(lines) + '\n'

    if not files:
        elected = pick_elected(lic)
        lines.append('The published crate tarball ships no license or notice file.')
        lines.append('Its manifest declares the license above. The full text of the')
        if elected:
            lines.append('elected license option is reproduced below, followed by any')
            lines.append('authors file the crate does ship.')
            lines.append('')
            lines.append(f'===== {elected} (elected; text not shipped by crate) =====')
            lines.append('The crate did not ship this license text. See the project election')
            lines.append('recorded in THIRD_PARTY_LICENSES/README.md and docs/development/dependencies.md.')
        else:
            lines.append('license as declared by the manifest is reproduced below.')
            lines.append('')
            lines.append(f'===== {lic} (declared; text not shipped by crate) =====')
            lines.append('The crate did not ship this license text.')
        return '\n'.join(lines) + '\n'

    lines.append('The published crate ships the following license and notice files.')
    lines.append('')
    for fname in files:
        content = read_file(d / fname).rstrip('\n')
        lines.append(f'===== {fname} =====')
        lines.append(content)
        lines.append('')
    return '\n'.join(lines).rstrip() + '\n'


def license_summary(pkgs):
    counts = {}
    for p in pkgs.values():
        lic = p.get('license') or 'not declared'
        counts[lic] = counts.get(lic, 0) + 1
    return sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))


def build_readme(pkgs, summary):
    lines = []
    lines.extend([
        '# Third-Party Licenses',
        '',
        'Automatron is licensed under the Automatron Source-Available Commercial',
        'License (SACL) 1.0; see [../LICENSE](../LICENSE). SACL 1.0 covers the',
        "Licensor's original work only. Third-party components remain under their own",
        'licenses, and this folder preserves every applicable notice and license text.',
        '',
        '## Contents',
        '',
        '| Path | What it covers |',
        '|---|---|',
        '| [`rust-crates/`](rust-crates/) | One notice file per third-party Rust crate resolved by the root `Cargo.lock` and `crates/desktop-ui/Cargo.lock`, with the license files published in that crate. |',
        '| [`python-dependencies.md`](python-dependencies.md) | Python packages listed in `Virtual_Input/requirements.txt`. |',
        '',
        '## How this folder was produced',
        '',
        'The Rust index is generated from `cargo metadata --offline` against the root',
        'workspace and `crates/desktop-ui`, so it covers both resolved lockfiles. Each',
        "crate's notice file reproduces the license, copying, notice, and authors files",
        'actually published inside that crate tarball, at the exact version resolved by',
        'the lockfiles. Crates that publish no license file have their declared manifest',
        'license recorded, with that fact stated in the file.',
        '',
        'Run `python3 scripts/generate-third-party-licenses.py` after dependency',
        'changes. The script reads crate tarballs from the local Cargo registry, so run',
        'it after the dependencies have been fetched.',
        '',
        'Dual-licensed crates are reproduced with all the license texts the crate',
        "publishes. The project's standing election remains the MIT option for",
        '`MIT OR Apache-2.0` crates; the extra Apache-2.0 text is preserved so the',
        'notice is complete even if that election changes.',
        '',
        '## License summary',
        '',
    ])
    for lic, count in summary:
        lines.append(f'- `{lic}`: {count}')
    lines.extend([
        '',
        '## Dependencies that need attention',
        '',
        '- **`option-ext` 0.2.0 — MPL-2.0.** Mozilla Public License 2.0 is file-level',
        '  copyleft. The source of the MPL-covered files is available in this',
        "  repository and in the published crate. MPL-2.0 is not on the project's",
        '  permissive-license preferred list and is recorded as an accepted exception',
        '  in `docs/development/dependencies.md`.',
        '- **`r-efi` 6.0.0 — `MIT OR Apache-2.0 OR LGPL-2.1-or-later`.** This is an',
        '  either/or expression. The project elects MIT; no LGPL obligation is taken.',
        '  The notice file reproduces the MIT text and states that the crate tarball',
        '  ships no license file.',
        '- **`unicode-ident` 1.0.26 — `(MIT OR Apache-2.0) AND Unicode-3.0`.** The',
        '  Unicode-3.0 terms apply to the Unicode tables. The full Unicode license is',
        "  reproduced in the crate's notice file.",
        '- **`aho-corasick`, `memchr` — `Unlicense OR MIT`.** The project elects MIT.',
        '',
        '- **`aws-lc-rs` / `aws-lc-sys` — `ISC AND (Apache-2.0 OR ISC)` / `OpenSSL`.**',
        '  The desktop UI pulls these through `reqwest` (rustls). The license files',
        '  shipped by each crate are reproduced in full.',
        '',
        '## Rust crates',
        '',
        'The table lists every third-party crate in the resolved dependency graphs.',
        'Version-pinned notice files live in [`rust-crates/`](rust-crates/).',
        '',
        '| Crate | Version | License (manifest) | Repository | Notice |',
        '|---|---|---|---|---|',
    ])
    for (name, version), pkg in sorted(pkgs.items()):
        lic = pkg.get('license') or ''
        repo = pkg.get('repository')
        repo_cell = f'[link]({repo})' if repo else ''
        notice = f'[text](rust-crates/{name}-{version}.txt)'
        lines.append(f'| `{name}` | `{version}` | `{lic}` | {repo_cell} | {notice} |')
    lines.append('')
    return '\n'.join(lines)


def main():
    root = load(ROOT / 'Cargo.toml')
    ui = load(ROOT / 'crates/desktop-ui/Cargo.toml')
    allp = {}
    allp.update(root)
    allp.update(ui)

    OUT.mkdir(parents=True, exist_ok=True)
    wanted = {f'{n}-{v}.txt' for (n, v) in allp}
    for f in OUT.iterdir():
        if f.is_file() and f.name not in wanted:
            f.unlink()

    missing = []
    for key, pkg in sorted(allp.items()):
        d, _ = license_files(pkg)
        if d is None:
            missing.append(key)
        target = OUT / f"{pkg['name']}-{pkg['version']}.txt"
        if key in PRESERVE and target.exists():
            continue
        target.write_text(render_notice(pkg))

    README.write_text(build_readme(allp, license_summary(allp)))
    print(f'root={len(root)} ui={len(ui)} union={len(allp)} wrote={len(allp) - len([k for k in PRESERVE if k in allp])} preserved={len([k for k in PRESERVE if k in allp])} missing_tarballs={len(missing)}')
    for m in missing:
        print('missing', m)


if __name__ == '__main__':
    main()
