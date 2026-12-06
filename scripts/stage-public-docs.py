"""Stage the public introductory examples and language reference."""
import argparse
from pathlib import Path
import re
import shutil
from urllib.parse import unquote, urlsplit

EXAMPLE_NAME = re.compile(r"0[1-6]-[^/]+[.]nahj")
DEV_COMMAND = re.compile(r"`(?:lang0|python3?|cargo|npm|node)(?: [^`]*)?`|^\s*(?:lang0|python3?|cargo|npm|node) \S", re.M)
DEV_NOTE = "> **في الحزمة العامة:** افتح البرنامج في مِداد واضغط «شغّل». الأوامر التي تبدأ ببايثون أو Cargo تحتاج إلى أدوات التطوير."
LINK = re.compile(r"\[([^\]]+)\]\(([^)\s]+)\)")
ROOT = Path(__file__).resolve().parent.parent


def stage(root, dest):
    examples = sorted((root / "أمثلة" / "بداية").glob("*.nahj"))
    if len(examples) != 6 or any(not EXAMPLE_NAME.fullmatch(p.name) for p in examples):
        raise SystemExit("يجب أن يحتوي مدخل أمثلة البداية على ستة برامج مرقّمة.")
    refs = root / "lang0" / "docs" / "ref"
    files = {f: dest / "أمثلة" / f.name for f in examples}
    files.update(
        (f, dest / "مرجع" / f.relative_to(refs))
        for f in refs.rglob("*")
        if f.is_file() and f.suffix.lower() in {".md", ".nahj", ".out", ".txt"}
        and f.name != "ملاحظات-رسائل-الأخطاء.md"
    )
    for source, filename in (
        ("إطلاق/حزمة/النحو.md", "النحو.md"),
        ("نهج-بنهج/مكتبات/دليل-نافذة.md", "دليل-نافذة.md"),
    ):
        files[root / source] = dest / "مرجع" / filename
    for source, target in files.items():
        if not source.resolve().is_relative_to(root) or not target.resolve().is_relative_to(dest):
            raise SystemExit("مسار غير مسموح في محتوى الحزمة")
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
    index = {target.resolve() for target in files.values()}
    for target in index:
        if target.suffix != ".md":
            continue
        text = target.read_text(encoding="utf-8")
        def link(match):
            parsed = urlsplit(match[2])
            if parsed.scheme or parsed.netloc or not parsed.path:
                return match[0]
            if (target.parent / unquote(parsed.path)).resolve() in index:
                return match[0]
            return match[1]
        text = LINK.sub(link, text)
        if DEV_COMMAND.search(text):
            title, _, body = text.partition("\n")
            text = f"{title}\n\n{DEV_NOTE}\n\n{body.lstrip(chr(10))}"
        target.write_text(text, encoding="utf-8", newline="\n")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    stage(ROOT, args.destination.resolve())


if __name__ == "__main__":
    main()
