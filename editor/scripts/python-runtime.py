"""Builds the Python runtime shipped beside the Nahj Python component (folder «python»), from the full CPython 3.14 that is
running this script: nothing is downloaded. The layout is the one of python.org's «embeddable package»: the DLLs and
extension modules, the standard library as byte code in python314.zip, a python314._pth that fixes sys.path (so the user's
environment cannot change it), and the PSF licence.

sitecustomize.py adds the site-packages of a Python 3.14 the user installed, if there is one, so that `pip install numpy`
there is enough to use numpy from Nahj.

    python editor/scripts/python-runtime.py DEST
"""
import compileall
import shutil
import sys
import tempfile
import zipfile
from pathlib import Path

# not needed to run programs: tests, the Tk GUI and IDLE, pip's wheels, and whatever the user installed
SKIP_DIRS = {'test', 'tests', 'idle_test', 'tkinter', 'idlelib', 'turtledemo', 'ensurepip', 'venv', 'site-packages', '__pycache__', '__phello__'}
SKIP_FILES = {'turtle.py'}
SKIP_BINARIES = ('_test', '_ctypes_test', '_tkinter', 'tcl', 'tk', 'xxlimited')

SITECUSTOMIZE = '''# Nahj: the bundled Python also sees the packages of a Python 3.14 installed on this computer (pip install ...).
import os
import sys

def _installed():
    env = os.environ
    for base in (env.get("NAHJ_PYTHON_PACKAGES"),):
        if base:
            yield base
    if env.get("APPDATA"):
        yield os.path.join(env["APPDATA"], "Python", "Python314", "site-packages")
    roots = [env.get("LOCALAPPDATA") and os.path.join(env["LOCALAPPDATA"], "Programs", "Python", "Python314"),
             "C:\\\\Python314", env.get("PROGRAMFILES") and os.path.join(env["PROGRAMFILES"], "Python314")]
    for root in roots:
        if root:
            yield os.path.join(root, "Lib", "site-packages")

for _p in _installed():
    if os.path.isdir(_p) and _p not in sys.path:
        sys.path.append(_p)
'''


def main(dest):
    if sys.version_info[:2] != (3, 14):
        sys.exit(f'needs CPython 3.14 (this is {sys.version.split()[0]})')
    home = Path(sys.base_prefix)
    dest = Path(dest)
    dest.mkdir(parents=True, exist_ok=True)
    for name in ('python314.dll', 'python3.dll', 'vcruntime140.dll', 'vcruntime140_1.dll'):
        shutil.copy2(home / name, dest / name)
    for f in sorted((home / 'DLLs').iterdir()):
        if f.suffix.lower() in ('.pyd', '.dll') and not f.name.lower().startswith(SKIP_BINARIES):
            shutil.copy2(f, dest / f.name)
    with tempfile.TemporaryDirectory() as tmp:
        lib = Path(tmp) / 'lib'
        shutil.copytree(home / 'Lib', lib, ignore=lambda d, names: [n for n in names if n in SKIP_DIRS or n in SKIP_FILES])
        # legacy=True: x.pyc beside x.py, the form zipimport reads
        if not compileall.compile_dir(lib, quiet=2, legacy=True, stripdir=lib, prependdir='lib', workers=1):
            sys.exit('compiling the standard library failed')
        with zipfile.ZipFile(dest / 'python314.zip', 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for f in sorted(lib.rglob('*')):
                if f.is_file() and f.suffix != '.py':
                    z.write(f, f.relative_to(lib).as_posix())
    (dest / 'python314._pth').write_text('python314.zip\n.\nimport site\n', encoding='ascii')
    (dest / 'sitecustomize.py').write_text(SITECUSTOMIZE, encoding='utf-8', newline='\n')
    shutil.copy2(home / 'LICENSE.txt', dest / 'LICENSE.txt')
    size = sum(f.stat().st_size for f in dest.rglob('*') if f.is_file())
    print(f'python {sys.version.split()[0]}: {size / 1e6:.1f} MB in {dest}')


if __name__ == '__main__':
    main(sys.argv[1])
