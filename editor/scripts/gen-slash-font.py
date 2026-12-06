"""Builds src/fonts/noon-slash-{400,500}.woff: a one-glyph font whose U+002F is Cascadia Code's slash MIRRORED horizontally.
The editor uses it (class .op-div) so that the division sign leans to the right in Arabic (RTL) lines, like a reader of Arabic
expects (the slash "falls" toward the start of the line), while the document text stays a plain U+002F (copy/paste, files, Python).
Usage: python scripts/gen-slash-font.py   (needs fontTools; reads node_modules/@fontsource/cascadia-code)"""
import sys
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools import subset

here = Path(__file__).resolve().parent.parent
src = here / 'node_modules/@fontsource/cascadia-code/files'
for w in (400, 500):
    opts = subset.Options(); opts.flavor = None; opts.layout_features = []; opts.notdef_outline = False; opts.name_IDs = ['*']; opts.drop_tables += ['GSUB', 'GPOS', 'GDEF', 'kern']
    f = TTFont(src / f'cascadia-code-latin-{w}-normal.woff')
    sub = subset.Subsetter(opts); sub.populate(unicodes=[0x2F]); sub.subset(f)
    gname = f.getBestCmap()[0x2F]
    adv, lsb = f['hmtx'][gname]
    glyf = f['glyf'][gname]
    coords = glyf.coordinates
    for i, (x, y) in enumerate(coords):
        coords[i] = (adv - x, y)
    glyf.recalcBounds(f['glyf'])
    f['hmtx'][gname] = (adv, glyf.xMin)
    for n in f['name'].names:
        if n.nameID in (1, 4, 16): n.string = 'Noon Slash'
        if n.nameID == 6: n.string = f'NoonSlash-{w}'
        # the unique ID too: no name of the original font is left in a name a program shows (OFL 1.1, condition 3)
        if n.nameID == 3: n.string = n.toUnicode().replace('CascadiaCode-Regular', f'NoonSlash-{w}').replace('CascadiaCode-Medium', f'NoonSlash-{w}')
    f.flavor = 'woff'
    out = here / f'src/fonts/noon-slash-{w}.woff'
    f.save(out)
    print(out.name, out.stat().st_size, 'bytes; advance', adv, 'xMin', glyf.xMin, 'xMax', glyf.xMax)
