#!/usr/bin/env python3
"""يترجم برنامج نهج لملف بايثون.

  python ترجم.py برنامج.nahj [-o ناتج.py]               المترجم (نهج) على المحرك
  python ترجم.py برنامج.nahj --بالمترجم م2.py [-o ...]   المترجم المترجَم ببايثون (بدون المحرك)
"""
import sys

import مشترك as m


def main(argv):
    args = argv[1:]
    out = compiled = None
    if "-o" in args:
        i = args.index("-o")
        out = args[i + 1]
        del args[i:i + 2]
    if "--بالمترجم" in args:
        i = args.index("--بالمترجم")
        compiled = args[i + 1]
        del args[i:i + 2]
    if len(args) != 1:
        sys.stdout.reconfigure(encoding="utf-8")
        print(__doc__)
        return 2
    if compiled:
        rc, code = m.compile_with(compiled, args[0])
    else:
        rc, code = m.compile_on_lang0(m.read(args[0]))
    if rc != 0:
        sys.stderr.reconfigure(encoding="utf-8")
        print("الترجمة فشلت (رمز %d)" % rc, file=sys.stderr)
        return 1
    if out:
        m.write_bytes(out, code)
    else:
        sys.stdout.buffer.write(code)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
