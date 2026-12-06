// A tiny WebAssembly binary assembler (no wat tool exists on this machine). Only what the interface experiment needs.
// Values: types are numbers (the byte of a value type) or arrays of bytes (already encoded).
export const T = {
  i32: [0x7f], i64: [0x7e], f64: [0x7c], i8: [0x78],
  anyref: [0x6e], i31ref: [0x6c], externref: [0x6f],
  ref: (idx) => [0x64, ...sleb(idx)],
  refnull: (idx) => [0x63, ...sleb(idx)],
};
export function uleb(n) {
  n = BigInt(n);
  const out = [];
  do { let b = Number(n & 0x7fn); n >>= 7n; if (n) b |= 0x80; out.push(b); } while (n);
  return out;
}
export function sleb(n) {
  n = BigInt(n);
  const out = [];
  for (;;) {
    const b = Number(n & 0x7fn);
    n >>= 7n;
    if ((n === 0n && !(b & 0x40)) || (n === -1n && (b & 0x40))) { out.push(b); return out; }
    out.push(b | 0x80);
  }
}
const vec = (items) => [...uleb(items.length), ...items.flat()];
const name = (s) => { const b = [...Buffer.from(s, "utf8")]; return [...uleb(b.length), ...b]; };
const section = (id, body) => [id, ...uleb(body.length), ...body];

// type definitions: each is a rec group: array of comptypes
export const struct = (fields) => [0x5f, ...vec(fields.map(([t, mut]) => [...t, mut ? 1 : 0]))];
export const array = (t, mut = true) => [0x5e, ...t, mut ? 1 : 0];
export const func = (params, results) => [0x60, ...vec(params), ...vec(results)];

export class Module {
  constructor() { this.recs = []; this.imports = []; this.funcs = []; this.mems = []; this.globals = []; this.exports = []; this.datas = []; }
  rec(comptypes) { const first = this.ntypes(); this.recs.push(comptypes); return first; }
  ntypes() { return this.recs.reduce((n, r) => n + r.length, 0); }
  type(ct) { return this.rec([ct]); }
  importFunc(mod, nm, typeIdx) { this.imports.push([...name(mod), ...name(nm), 0x00, ...uleb(typeIdx)]); this.nfi = (this.nfi || 0) + 1; return this.nfi - 1; }
  importGlobal(mod, nm, type) { this.imports.push([...name(mod), ...name(nm), 0x03, ...type, 0x00]); }
  // funcs: {type, locals:[[n,type]], body:[bytes], export}
  func(typeIdx, locals, body, exportName) {
    this.funcs.push({ typeIdx, locals, body: body.flat(Infinity) });
    const idx = this.nimportFuncs + this.funcs.length - 1;
    if (exportName) this.exports.push([...name(exportName), 0x00, ...uleb(idx)]);
    return idx;
  }
  memory(min) { this.mems.push([0x00, ...uleb(min)]); }
  exportMemory(nm) { this.exports.push([...name(nm), 0x02, 0]); }
  global(type, mut, initBytes, exportName) {
    this.globals.push([...type, mut ? 1 : 0, ...initBytes.flat(), 0x0b]);
    if (exportName) this.exports.push([...name(exportName), 0x03, this.globals.length - 1]);
    return this.globals.length - 1;
  }
  data(bytes) { this.datas.push([0x01, ...uleb(bytes.length), ...bytes]); return this.datas.length - 1; }
  get nimportFuncs() { return this.nfi || 0; }
  bytes() {
    const out = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
    out.push(...section(1, vec(this.recs.map((r) => (r.length === 1 ? r[0] : [0x4e, ...vec(r)])))));
    if (this.imports.length) out.push(...section(2, vec(this.imports)));
    out.push(...section(3, vec(this.funcs.map((f) => uleb(f.typeIdx)))));
    if (this.mems.length) out.push(...section(5, vec(this.mems)));
    if (this.globals.length) out.push(...section(6, vec(this.globals)));
    out.push(...section(7, vec(this.exports)));
    if (this.datas.length) out.push(...section(12, uleb(this.datas.length)));
    out.push(...section(10, vec(this.funcs.map((f) => {
      const locals = vec(f.locals.map(([n, t]) => [...uleb(n), ...t]));
      const body = [...locals, ...f.body, 0x0b];
      return [...uleb(body.length), ...body];
    }))));
    if (this.datas.length) out.push(...section(11, vec(this.datas)));
    return new Uint8Array(out);
  }
}

// instructions
export const op = {
  local_get: (i) => [0x20, ...uleb(i)], local_set: (i) => [0x21, ...uleb(i)], local_tee: (i) => [0x22, ...uleb(i)],
  global_get: (i) => [0x23, ...uleb(i)],
  i32_const: (n) => [0x41, ...sleb(n)], i64_const: (n) => [0x42, ...sleb(n)],
  i32_add: [0x6a], i32_sub: [0x6b], i32_lt_u: [0x49], i32_lt_s: [0x48], i32_eqz: [0x45], i32_eq: [0x46], i32_and: [0x71], i32_ne: [0x47],
  i32_load8_u: [0x2d, 0, 0], i32_store8: [0x3a, 0, 0],
  i64_add: [0x7c], i32_wrap_i64: [0xa7], i64_extend_i32_s: [0xac],
  call: (i) => [0x10, ...uleb(i)],
  block: [0x02, 0x40], loop: [0x03, 0x40], end: [0x0b], br: (d) => [0x0c, ...uleb(d)], br_if: (d) => [0x0d, ...uleb(d)],
  if_i32: [0x04, 0x7f], if_any: [0x04, 0x6e], f64_convert_i32_s: [0xb7], if_empty: [0x04, 0x40], else: [0x05],
  ret: [0x0f], drop: [0x1a],
  as_non_null: [0xd4], ref_null: (ht) => [0xd0, ...ht], ref_is_null: [0xd1],
  struct_new: (t) => [0xfb, 0, ...uleb(t)], struct_get: (t, f) => [0xfb, 2, ...uleb(t), ...uleb(f)], struct_set: (t, f) => [0xfb, 5, ...uleb(t), ...uleb(f)],
  array_new_default: (t) => [0xfb, 7, ...uleb(t)], array_get_u: (t) => [0xfb, 13, ...uleb(t)], array_get: (t) => [0xfb, 11, ...uleb(t)],
  array_set: (t) => [0xfb, 14, ...uleb(t)], array_len: [0xfb, 15], array_copy: (t1, t2) => [0xfb, 17, ...uleb(t1), ...uleb(t2)],
  ref_test: (ht) => [0xfb, 20, ...ht], ref_cast: (ht) => [0xfb, 22, ...ht],
  any_convert_extern: [0xfb, 0x1a], extern_convert_any: [0xfb, 0x1b],
  ref_i31: [0xfb, 0x1c], i31_get_s: [0xfb, 0x1d],
};
export const HT = { any: [0x6e], i31: [0x6c], extern: [0x6f], none: [0x71], idx: (i) => sleb(i) };
