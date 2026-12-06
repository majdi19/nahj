// نسب التباين WCAG للألوان الأساسية بالوضعين (والألوان «ب»): node scripts/contrast.mjs
const lum = (h) => { const [r, g, b] = [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const cr = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return ((x + 0.05) / (y + 0.05)).toFixed(2); };
const T = {
  dark: { bg: '#1A1C1F', panel: '#22252A', fg: '#E4E2DC', muted: '#8E918F', kw: '#82B1E6', name: '#E6CF9A', str: '#A8CC8C', num: '#E5A777', com: '#7A8087', err: '#EB8A84', acc: '#45B39B', prt: '#AEB4BA', onacc: '#0E1A17',
    b: { kw: '#6CB0FF', fn: '#F2C86B', var: '#5FD4C2', lib: '#D29BFF', str: '#9BDB7A', num: '#FFA362', prt: '#9AA0A6' } },
  light: { bg: '#FCFBF8', panel: '#F3F0E9', fg: '#23262B', muted: '#6F7378', kw: '#2F5FA8', name: '#8A5A00', str: '#2E7140', num: '#B0531E', com: '#767A75', err: '#B3372F', acc: '#1F7A68', prt: '#5C636B', onacc: '#FFFFFF',
    b: { kw: '#1F55B5', fn: '#9A5B00', var: '#0B7A6A', lib: '#7B3FB5', str: '#23802F', num: '#B04A12', prt: '#646B73' } },
};
for (const [m, t] of Object.entries(T)) {
  console.log(`--- ${m}`);
  console.log(`text/bg ${cr(t.fg, t.bg)}  text/panel ${cr(t.fg, t.panel)}  muted/bg ${cr(t.muted, t.bg)}  muted/panel ${cr(t.muted, t.panel)}  comment/bg ${cr(t.com, t.bg)}  err/bg ${cr(t.err, t.bg)}`);
  console.log(`A: kw ${cr(t.kw, t.bg)} name ${cr(t.name, t.bg)} str ${cr(t.str, t.bg)} num ${cr(t.num, t.bg)} particles ${cr(t.prt, t.bg)}  run-button ${cr(t.onacc, t.acc)}`);
  console.log('B: ' + Object.entries(t.b).map(([k, v]) => `${k} ${cr(v, t.bg)}`).join('  '));
}
