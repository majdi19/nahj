"""Builds src/fonts/noon-mono-400.woff2: a small subset of IBM Plex Mono (Latin, digits, common symbols) for the output of a
published page, so patterns made of stars and spaces keep their columns. The modified font is renamed «Noon Mono»
(OFL 1.1, condition 3: "Plex" is a reserved font name). Built from IBM Plex Mono 2.000, Regular.
Usage: python scripts/gen-mono-font.py PATH/IBMPlexMono-Regular.woff2   (needs fontTools and brotli)"""
import sys
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools import subset

UNICODES = [*range(0x20, 0x7F), *range(0xA0, 0x100), 0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2026,
            *range(0x2190, 0x2194), 0x2212, 0x221A, 0x2248, 0x2260, 0x2264, 0x2265,  # no box drawing in the source font: the page falls back to a font of the same 0.6em width
]

opts = subset.Options()
opts.layout_features = []
opts.hinting = False
opts.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
opts.drop_tables += ['GSUB', 'GPOS', 'GDEF', 'kern']
f = TTFont(sys.argv[1])
sub = subset.Subsetter(opts)
sub.populate(unicodes=UNICODES)
sub.subset(f)
for n in f['name'].names:
    if n.nameID in (1, 4): n.string = 'Noon Mono'
    if n.nameID == 3: n.string = 'NoonMono-Regular'
    if n.nameID == 6: n.string = 'NoonMono-Regular'
if 'CFF ' in f:
    cff = f['CFF '].cff
    cff.fontNames = ['NoonMono-Regular']
    top = cff[0]
    for key, value in (('FullName', 'Noon Mono'), ('FamilyName', 'Noon Mono')):
        if hasattr(top, key): setattr(top, key, value)
f.flavor = 'woff2'
out = Path(__file__).resolve().parent.parent / 'src/fonts/noon-mono-400.woff2'
f.save(out)
print(out.name, out.stat().st_size, 'bytes,', len(f.getBestCmap()), 'characters')
