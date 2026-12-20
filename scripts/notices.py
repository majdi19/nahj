"""Writes THIRD-PARTY-NOTICES.txt: the licence texts of everything third-party that ships, taken from the packages installed on
this machine (offline). A text that is not on the machine is never filled in from memory: the package goes to the MISSING list.

    python scripts/notices.py [--check] [--vscode-modules DIR]

--check            write nothing; exit 1 if a file on disk differs from what would be written
--vscode-modules   node_modules of the VS Code extension, when it is not installed under editors/vscode of this checkout

Sources: `cargo metadata --offline --locked` (Windows x64; lang0 with all features, and the editor), package-lock.json + node_modules,
and COPYRIGHT-library.html of the installed Rust toolchain. A text that a published package lacks comes from scripts/notices-extra
(copied from the official source, see its README) or from the same text elsewhere on this machine (SAME_TEXT, FILL).
Also writes قرارات/جدول-الرخص.md: one row per package (licence, text included or not, anything to decide). "Ships" = reached by normal dependencies, without procedural macros
(an upper bound: the linker drops some)."""
import argparse
import html
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / 'THIRD-PARTY-NOTICES.txt'
TABLE = ROOT / 'قرارات' / 'جدول-الرخص.md'
EXTRA = ROOT / 'scripts' / 'notices-extra'
# Packages published without their licence file: (label, file). Only used when the package has none.
FILL = {
    'webview2-com': [('LICENSE of the webview2-rs repository', EXTRA / 'webview2-rs-LICENSE.txt')],
    'webview2-com-sys': [('LICENSE of the webview2-rs repository', EXTRA / 'webview2-rs-LICENSE.txt'),
                         ('licence of the Microsoft WebView2 SDK, for WebView2LoaderStatic.lib inside this crate', EXTRA / 'webview2-sdk-LICENSE.txt')],
    'selectors': [('the official MPL-2.0 text', EXTRA / 'MPL-2.0.txt')],
}
# The same repository, authors and licence: that package's text.
SAME_TEXT = {'alloc-stdlib': 'alloc-no-stdlib'}
COPYLEFT = re.compile(r'(?i)\b(A?GPL|LGPL|SSPL|EUPL|CDDL|EPL|OSL|CC-BY-SA|CC-BY-NC)')
TARGET = 'x86_64-pc-windows-msvc'
LICENCE_FILE = re.compile(r'(?i)^(licen[cs]es?|copying|notice|unlicense|copyright)([-._].*)?$')
# Source code that matches the names above (e.g. license.rs) is not a licence text.
CODE = {'.rs', '.js', '.ts', '.mjs', '.py', '.toml', '.json', '.html'}


def run(*cmd):
    return subprocess.run(cmd, cwd=ROOT, check=True, capture_output=True, encoding='utf-8').stdout


def texts_of(folder):
    """[(file name, text)] of the licence files at the top of a package (and in a LICENSES folder)."""
    out = []
    for p in sorted(folder.iterdir(), key=lambda p: p.name):
        if not LICENCE_FILE.match(p.name):
            continue
        files = [p] if p.is_file() else sorted(f for f in p.rglob('*') if f.is_file())
        for f in files:
            if f.suffix.lower() in CODE:
                continue
            text = f.read_text(encoding='utf-8-sig', errors='replace').replace('\r\n', '\n').strip('\n')
            if text.strip():
                out.append((f.relative_to(folder).as_posix(), text))
    return out


def crates(manifest, *features):
    """The crates a Cargo package ships: [dict(name, version, licence, link, texts)]."""
    d = json.loads(run('cargo', 'metadata', '--offline', '--locked', '--format-version', '1', '--filter-platform', TARGET,
                       '--manifest-path', str(ROOT / manifest), *features))
    pkgs = {p['id']: p for p in d['packages']}
    nodes = {n['id']: n for n in d['resolve']['nodes']}
    seen, todo = set(), [d['resolve']['root']]
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        for dep in nodes[i]['deps']:
            macro = any('proc-macro' in t['kind'] for t in pkgs[dep['pkg']]['targets'])
            if not macro and any(k['kind'] is None for k in dep['dep_kinds']):
                todo.append(dep['pkg'])
    folder = {p['name']: Path(p['manifest_path']).parent for p in d['packages']}
    out = []
    for p in (pkgs[i] for i in seen):
        if not p.get('source'):
            continue
        texts, via = texts_of(Path(p['manifest_path']).parent), ''
        if not texts and p['name'] in SAME_TEXT:
            other = SAME_TEXT[p['name']]
            texts, via = [(f'{other}/{f}', x) for f, x in texts_of(folder[other])], f'from {other}'
        if not texts and p['name'] in FILL:
            texts = [(label, f.read_text(encoding='utf-8').replace('\r\n', '\n').strip('\n')) for label, f in FILL[p['name']]]
            via = 'from ' + ', '.join(f.relative_to(ROOT).as_posix() for _, f in FILL[p['name']])
        out.append(dict(name=p['name'], version=p['version'], licence=p.get('license') or '(not declared)',
                        link=p.get('repository') or p.get('homepage') or f"https://crates.io/crates/{p['name']}", texts=texts, via=via))
    return out


def npm(lock, modules):
    """The packages an npm lock file ships (no dev dependencies)."""
    out = []
    for key, v in json.loads((ROOT / lock).read_text(encoding='utf-8'))['packages'].items():
        if not key or v.get('dev') or v.get('devOptional'):
            continue
        folder = modules / key.removeprefix('node_modules/')
        info, texts = {}, []
        if (folder / 'package.json').is_file():
            info = json.loads((folder / 'package.json').read_text(encoding='utf-8'))
            # Another version's text is not this package's text.
            texts = texts_of(folder) if info.get('version') == v['version'] else []
        repo = info.get('repository') or ''
        repo = repo.get('url', '') if isinstance(repo, dict) else repo
        name = key.split('node_modules/')[-1]
        out.append(dict(name=name, version=v['version'], licence=v.get('license') or '(not declared)',
                        link=re.sub(r'^git\+|\.git$', '', repo) or f'https://www.npmjs.com/package/{name}', texts=texts))
    return out


def rust_std():
    """(toolchain line, text of COPYRIGHT-library.html) or (line, None)."""
    line = run('rustc', '-V').strip()
    f = Path(run('rustc', '--print', 'sysroot').strip()) / 'share/doc/rust/COPYRIGHT-library.html'
    if not f.is_file():
        return line, None
    t = f.read_text(encoding='utf-8')
    t = re.sub(r'(?is)<(style|script|head)\b.*?</\1>', '', t)
    t = re.sub(r'(?i)<li[^>]*>', '- ', t)
    t = re.sub(r'(?i)<(/p|/h\d|br ?/?|/li|/pre|/summary|/div)>', '\n', t)
    t = html.unescape(re.sub(r'<[^>]+>', '', t))
    t = re.sub(r'[ \t]+\n', '\n', t)
    t = re.sub(r'\n{3,}', '\n\n', t).strip('\n')
    # The page links to the general licence texts instead of repeating them: add the toolchain's own copies.
    for name in ('MIT.txt', 'Apache-2.0.txt'):
        lic = f.parent / 'licenses' / name
        if not lic.is_file():
            return line, None
        t += f'\n\n--- {name} (from the toolchain) ---\n' + lic.read_text(encoding='utf-8').strip('\n')
    return line, t


def vscode_modules_default():
    """editors/vscode/node_modules of this checkout; a worktree usually has none there, so then the main checkout's."""
    here = ROOT / 'editors/vscode/node_modules'
    if not here.is_dir() and ROOT.parent.name == '.worktrees':
        main = ROOT.parent.parent / 'editors/vscode/node_modules'
        if main.is_dir():
            return main
    return here


def build(vscode_modules):
    groups = [('The language (lang0, lang0-python, lang0-lsp, wasm): Rust crates', crates('lang0/Cargo.toml', '--all-features')),
              ('The editor (midad): Rust crates', crates('editor/src-tauri/Cargo.toml')),
              ('The editor: npm packages and fonts', npm('editor/package-lock.json', ROOT / 'editor/node_modules')),
              ('The VS Code extension: npm packages', npm('editors/vscode/package-lock.json', vscode_modules))]
    # Our two derived fonts: they stay under the OFL (each notice file says from what).
    slash = ROOT / 'editor/src/fonts/noon-slash-OFL.txt'
    groups[2][1].append(dict(name='noon-slash (derived from Cascadia Code)', version='400, 500', licence='OFL-1.1',
                             link='editor/src/fonts', texts=[(slash.name, slash.read_text(encoding='utf-8').strip('\n'))]))
    mono = ROOT / 'editor/src/fonts/noon-mono-OFL.txt'
    groups[2][1].append(dict(name='noon-mono (subset of IBM Plex Mono)', version='400', licence='OFL-1.1',
                             link='editor/src/fonts', texts=[(mono.name, mono.read_text(encoding='utf-8').strip('\n'))]))
    texts, used_by, missing, mpl = {}, {}, [], {}
    out = ['THIRD-PARTY NOTICES', '===================', '',
           'GENERATED by scripts/notices.py; do not edit. This project itself is under MIT OR Apache-2.0 (see LICENSE-MIT and LICENSE-APACHE).',
           'The texts below are copied from the packages as installed, unchanged except for line endings and blank lines at either end.',
           'A package with a choice of licences ("A OR B") is listed with every licence text it carries.', '']
    for title, items in groups:
        out += ['', title, '-' * len(title)]
        for p in sorted(items, key=lambda p: (p['name'], p['version'])):
            who = f"{p['name']} {p['version']}"
            nums = []
            for fname, text in p['texts']:
                n = texts.setdefault(text, len(texts) + 1)
                if n not in nums:
                    nums.append(n)
                label = f'{who} ({fname})'
                if label not in used_by.setdefault(n, []):
                    used_by[n].append(label)
            if not p['texts'] and (who, p['licence'], p['link']) not in missing:
                missing.append((who, p['licence'], p['link']))
            if 'MPL' in p['licence']:
                mpl[who] = p['link']
            refs = 'text ' + ', '.join(f'[{n}]' for n in nums) if nums else 'TEXT MISSING'
            out.append(f"{who} | {p['licence']} | {p['link']} | {refs}")
    line, std = rust_std()
    if std is None:
        missing.append((f'Rust standard library ({line})', 'MIT OR Apache-2.0', 'https://github.com/rust-lang/rust'))
    out += ['', 'MISSING: no licence text found on this machine', '----------------------------------------------']
    out += [' | '.join(m) for m in missing] or ['(none)']
    out += ['', 'MPL-2.0 packages by others: where their source code is (used unmodified)',
            '-----------------------------------------------------------------------']
    for who, link in sorted(mpl.items()):
        n, v = who.rsplit(' ', 1)
        out.append(f'{who} | {link} | exact source: https://crates.io/api/v1/crates/{n}/{v}/download')
    z3 = (EXTRA / 'z3-LICENSE.txt').read_text(encoding='utf-8-sig').replace('\r\n', '\n').strip('\n')
    out += ['', 'Bundled programs and runtime files (Windows editor packages)', '------------------------------------------------------------',
            'Z3 theorem prover (z3/z3.exe) | MIT | https://github.com/Z3Prover/z3 | text below, also in z3/LICENSE.txt',
            'CPython 3.14 (python/, in the installer and MSIX) | PSF-2.0 | https://www.python.org | terms in python/LICENSE.txt',
            '  Additional upstream notices for Expat, libmpdec and OpenSSL in the 0.1.0 runtime are reproduced below.',
            'Microsoft Visual C++ runtime with CPython (python/vcruntime140*.dll) | Microsoft Distributable Code | terms in python/LICENSE.txt',
            'Microsoft Visual C++ runtime with Z3 (z3/msvcp140.dll, z3/vcruntime140*.dll) | Microsoft Distributable Code',
            '  Redistributable files and terms: https://learn.microsoft.com/en-us/cpp/windows/redistributing-visual-cpp-files',
            'Microsoft Edge WebView2 Runtime (Evergreen Standalone Installer x64, embedded unmodified in setup.exe; run only when no WebView2 Runtime is installed) | Microsoft licence terms, presented by the installer itself | https://developer.microsoft.com/microsoft-edge/webview2/',
            '  Redistribution terms: https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution',
            '  Copyright (c) Microsoft Corporation. Microsoft and Edge are trademarks of Microsoft Corporation; no endorsement is implied. The installer is Authenticode-signed by Microsoft Corporation and is not modified.',
            '', '=' * 100, 'Z3 theorem prover (LICENSE.txt)', '=' * 100, z3]
    for title, filename in [('Expat 2.7.3 (MIT)', 'expat-2.7.3-LICENSE.txt'),
                            ('libmpdec 4.0.0 (BSD-2-Clause)', 'mpdecimal-4.0.0-COPYRIGHT.txt'),
                            ('OpenSSL 3.0.18 (Apache-2.0)', 'openssl-3.0.18-LICENSE.txt')]:
        text = (EXTRA / filename).read_text(encoding='utf-8-sig').strip('\n')
        out += ['', '=' * 100, title, '=' * 100, text]
    for text, n in texts.items():
        out += ['', '=' * 100, f'[{n}] {"; ".join(used_by[n])}', '=' * 100, text]
    if std is not None:
        out += ['', '=' * 100, f'Rust standard library, {line} (COPYRIGHT-library.html of the toolchain, tags removed)', '=' * 100, std]
    return '\n'.join(out) + '\n', [(t, len(i)) for t, i in groups], missing, len(texts), std is not None, table(groups, line, std)


def problem(p):
    lic = p['licence']
    if COPYLEFT.search(lic):
        return 'كوبيلفت: بدها قرار قبل التوزيع'
    if not p['texts']:
        return 'النص ناقص'
    if lic == '(not declared)':
        return 'الرخصة مش معلنة'
    if 'MPL' in lic:
        return 'MPL من غيرنا: رابط مصدرها بالإشعارات'
    if 'OFL' in lic:
        return 'خط: نص رخصته بينشحن جنبه'
    return 'لا'


def table(groups, line, std):
    names = {'The language': 'اللغة', 'The editor (midad)': 'المحرر (رَست)', 'The editor: npm': 'المحرر (npm وخطوط)', 'The VS Code': 'امتداد VS Code'}
    rows, count = [], {}
    for title, items in groups:
        g = next(v for k, v in names.items() if title.startswith(k))
        for p in sorted(items, key=lambda p: (p['name'], p['version'])):
            inc = ('نعم، ' + p['via'] if p.get('via') else 'نعم') if p['texts'] else 'لا'
            pr = problem(p)
            count[pr] = count.get(pr, 0) + 1
            rows.append(f"| {g} | {p['name']} | {p['version']} | {p['licence']} | {inc} | {pr} |")
    rows.append('| المحرر (رَست) | WebView2LoaderStatic.lib (Microsoft WebView2 SDK، جوّا webview2-com-sys، بينربط بـmidad.exe) | 1.0.3650.58 أو أحدث '
                '| BSD-3-Clause تقريبًا (مايكروسوفت ما بتسمّيها) | نعم، from scripts/notices-extra/webview2-sdk-LICENSE.txt '
                '| لا (الشرط: النص مع كل نسخة ثنائية، وممنوع اسم مايكروسوفت للترويج) |')
    rows.append(f"| اللغة والمحرر | مكتبة رَست القياسية ({line}) | | MIT OR Apache-2.0 | {'نعم' if std else 'لا'} | {'لا' if std else 'النص ناقص'} |")
    head = ['# جدول رخص كل اللي بينشحن', '',
            'مولَّد من `python scripts/notices.py` (ما تعدّله بالإيد). النصوص نفسها بـ`THIRD-PARTY-NOTICES.txt`.',
            '«بينشحن» = تبعيات عادية لويندوز x64 بلا الماكروهات (حد أعلى). «نعم، from ...» = النص مش جوّا الحزمة المنشورة، '
            'وجبناه من مصدره (شوف `scripts/notices-extra/README.md`).', '',
            '**الملخص (مشكلة؟):** ' + '، '.join(f'{k}: {v}' for k, v in sorted(count.items(), key=lambda kv: -kv[1])) + '.', '',
            '| الجزء | الحزمة | النسخة | الرخصة | نصها موجود؟ | مشكلة؟ |', '|---|---|---|---|---|---|']
    return '\n'.join(head + rows) + '\n'


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--check', action='store_true')
    ap.add_argument('--vscode-modules', type=Path, default=vscode_modules_default())
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding='utf-8')
    text, groups, missing, ntexts, std, tab = build(a.vscode_modules)
    for t, n in groups:
        print(f'{n:4} {t}')
    print(f'{ntexts} different texts, Rust standard library: {"yes" if std else "MISSING"}, missing: {len(missing)}')
    for m in missing:
        print('  MISSING', ' | '.join(m))
    if a.check:
        same = all(f.is_file() and f.read_text(encoding='utf-8') == x for f, x in ((OUT, text), (TABLE, tab)))
        print('up to date' if same else 'OUT OF DATE: run python scripts/notices.py')
        sys.exit(0 if same else 1)
    OUT.write_text(text, encoding='utf-8', newline='\n')
    TABLE.write_text(tab, encoding='utf-8', newline='\n')
    print(f'{OUT.name}: {len(text.encode()) // 1024} KB')


if __name__ == '__main__':
    main()
