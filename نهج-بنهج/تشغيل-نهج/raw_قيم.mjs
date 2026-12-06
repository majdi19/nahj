// العمليات الخام لقطع النصوص والقوائم والقواميس والطباعة (تشغيل-نهج) على تمثيل القيم الحالي (قيم JS):
// نص = string، بايتات = Array من الأعداد (UTF-8)، قائمة = L (الطول = طول مصفوفتها)، قاموس = D بحقول k/v/f/n/z بدل الخريطة،
// نتيجة = R، فراغ = undefined. هون بس الوصول للتمثيل؛ المنطق كله بنهج. على WasmGC بتتبدّل بتعليمات struct/array.
import { runtime, stop, flush } from "../مكتبة_التشغيل.mjs";

const L = runtime.lst().constructor;
const D = runtime.dct().constructor;
const R = runtime.toint("1").constructor;
const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8");

// ترميز النص لبايتات: النصوص ما بتتغيّر بعد ما تنبني، فالنص الطويل المتكرر (جداول العناقيد) بينحفظ
const cache = new Map();
function utf8(s) {
  if (s.length < 64) return Array.from(encoder.encode(s));
  let hit = cache.get(s);
  if (!hit) {
    hit = Array.from(encoder.encode(s));
    if (cache.size > 32) cache.clear();
    cache.set(s, hit);
  }
  return hit;
}

export const rawValues = {
  // نصوص
  raw_copy: (dst, di, src, si, n) => {
    di = Number(di); si = Number(si); n = Number(n);
    for (let k = 0; k < n; k++) dst[di + k] = src[si + k];
  },
  raw_text: (b) => decoder.decode(Uint8Array.from(b)),
  raw_utf8: (s) => utf8(s),
  raw_is_text: (v) => typeof v === "string",
  raw_const: (v) => v,
  raw_fail: () => stop("runtime error"),
  // مصفوفات عناصر
  raw_arr: (n) => new Array(Number(n)).fill(0),
  raw_arr_len: (a) => a.length,
  raw_arr_get: (a, i) => a[Number(i)],
  raw_arr_set: (a, i, v) => {
    a[Number(i)] = v;
  },
  raw_arr_copy: (dst, di, src, si, n) => {
    di = Number(di); si = Number(si); n = Number(n);
    for (let k = 0; k < n; k++) dst[di + k] = src[si + k];
  },
  raw_full: () => false, // مصفوفة JS بتكبر لحالها
  // قوائم (L)
  raw_list: (a, n, z) => {
    const l = new L(a.length === Number(n) ? a : a.slice(0, Number(n)));
    l.s = Number(z) !== 0;
    return l;
  },
  raw_list_arr: (l) => l.a,
  raw_list_len: (l) => l.a.length,
  raw_list_shared: (l) => (l.s ? 1 : 0),
  raw_list_set_arr: (l, a) => {
    l.a = a;
  },
  raw_list_set_len: (l, n) => {
    l.a.length = Number(n);
  },
  raw_list_set_shared: (l, z) => {
    l.s = Number(z) !== 0;
  },
  raw_is_list: (v) => v instanceof L,
  // قواميس (D بحقول جديدة)
  raw_dict: (k, v, f, n, z) => {
    const d = new D(null);
    d.k = k; d.v = v; d.f = f; d.n = Number(n); d.z = Number(z);
    return d;
  },
  raw_dict_keys: (d) => d.k,
  raw_dict_vals: (d) => d.v,
  raw_dict_idx: (d) => d.f,
  raw_dict_len: (d) => d.n,
  raw_dict_shared: (d) => d.z,
  raw_dict_set_keys: (d, a) => {
    d.k = a;
  },
  raw_dict_set_vals: (d, a) => {
    d.v = a;
  },
  raw_dict_set_idx: (d, f) => {
    d.f = f;
  },
  raw_dict_set_len: (d, n) => {
    d.n = Number(n);
  },
  raw_dict_set_shared: (d, z) => {
    d.z = Number(z);
  },
  raw_no_idx: () => null,
  raw_is_idx: (f) => f !== null,
  raw_is_dict: (v) => v instanceof D,
  // منطقي وفراغ ونتيجة وطباعة
  raw_is_bool: (v) => typeof v === "boolean",
  raw_bool_val: (v) => (v ? 1 : 0),
  raw_is_nil: (v) => v === undefined,
  raw_is_result: (v) => v instanceof R,
  raw_res_ok: (r) => (r.ok ? 1 : 0),
  raw_res_val: (r) => r.v,
  raw_is_null: (v) => v === null,
  raw_say_line: (b) => runtime.say(decoder.decode(Uint8Array.from(b))),
};

// التصديرات اللي توقيعها مش «anyref ← anyref» بتتلفّ بدالة جافاسكربت: الشروط بترجع i32، والطباعة بلا قيمة.
const I32 = new Set(["ceq", "cne", "clt", "cle", "cgt", "cge", "cin", "b", "alen"]);
const VOID = new Set(["fail_depth", "unset"]);
const PASS = new Set(["aget", "bool"]); // الوسيط الثاني (أو الأول) i32 عند المستورد
export function adapt(exports) {
  const out = { ...exports };
  for (const name of Object.keys(exports)) {
    const base = name.replace(/_\d+$/, "");
    const fn = exports[name];
    if (typeof fn !== "function") continue;
    if (I32.has(name)) out[name] = (...a) => Number(fn(...a));
    else if (PASS.has(name)) out[name] = (...a) => fn(...a);
    else if (VOID.has(name) || base === "say") out[name] = (...a) => {
      fn(...a);
    };
  }
  return out;
}
export { flush };
