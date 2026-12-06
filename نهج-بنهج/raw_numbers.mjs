// The raw operations of the number runtime written in Nahj (تشغيل-نهج), on the CURRENT value representation (JS values):
// numbers and big integers are JS number / BigInt, floats are F objects. Only representation access lives here; the
// arithmetic, carries, division and dispatch are the Nahj code. Moving to WasmGC structs replaces these with instructions.
import { runtime, makeFloat, isFloat, isList, stop } from "./%D9%85%D9%83%D8%AA%D8%A8%D8%A9_%D8%A7%D9%84%D8%AA%D8%B4%D8%BA%D9%8A%D9%84.mjs";

const SAFE = BigInt(Number.MAX_SAFE_INTEGER);
const I31 = 1073741824;
const view = new DataView(new ArrayBuffer(8));

const canonical = (b) => (b <= SAFE && b >= -SAFE ? Number(b) : b);

// limbs are a wasm array: JS reaches them through the module's own exports (bound after instantiation)
let H = null;
export const bindLimbs = (exports) => {
  H = exports;
};

function magnitude(v) {
  let b = BigInt(v);
  if (b < 0n) b = -b;
  const limbs = [];
  while (b > 0n) {
    limbs.push(Number(b % 10000n));
    b /= 10000n;
  }
  const out = H.limb_new(limbs.length);
  limbs.forEach((x, i) => H.limb_set(out, i, x));
  return out;
}

const toFloat = (f) => (view.setFloat64(0, f.v), view);

export const raw = {
  raw_kind: (v) => {
    if (typeof v === "number") return v >= -I31 && v < I31 ? 0 : 1;
    if (typeof v === "bigint") return v >= -9223372036854775808n && v <= 9223372036854775807n ? 1 : 2;
    if (isFloat(v)) return 3;
    if (typeof v === "string") return 4;
    // lists of the full runtime are wasm structs: the module says which is one
    return isList(v) || (typeof v === "object" && H?.is_list?.(v)) ? 5 : 6;
  },
  raw_big: (sign, a) => {
    let b = 0n;
    for (let i = H.limb_len(a) - 1; i >= 0; i--) b = b * 10000n + BigInt(H.limb_get(a, i));
    return canonical(Number(sign) < 0 ? -b : b);
  },
  raw_sign: (v) => (v < 0 ? -1 : 1),
  raw_mag: magnitude,
  raw_hi: (f) => toFloat(f).getUint32(0),
  raw_lo: (f) => toFloat(f).getUint32(4),
  raw_join: (hi, lo) => {
    view.setUint32(0, Number(hi));
    view.setUint32(4, Number(lo));
    return makeFloat(view.getFloat64(0));
  },
  raw_floor: (f) => makeFloat(Math.floor(f.v)),
  raw_fadd: (a, b) => makeFloat(a.v + b.v),
  raw_fsub: (a, b) => makeFloat(a.v - b.v),
  raw_fmul: (a, b) => makeFloat(a.v * b.v),
  raw_fdiv: (a, b) => makeFloat(a.v / b.v),
  raw_flt: (a, b) => a.v < b.v,
  raw_feq: (a, b) => a.v === b.v,
  raw_itof: (n) => makeFloat(Number(n)),
  raw_fpow: (a, b) => runtime.pow(a, b),
  raw_bytes: (n) => new Array(Number(n)).fill(0),
  raw_len: (a) => a.length,
  raw_byte: (a, i) => a[Number(i)],
  raw_put: (a, i, v) => {
    a[Number(i)] = Number(v);
  },
  raw_zero_division: () => stop("division by zero"),
  raw_too_big: () => stop("the result is over the size limit"),
  raw_not_number: () => stop("this operation needs numbers"),
  // text and list operands stay with the JS runtime (they move with the text and list pieces)
  raw_js_add: (a, b) => runtime.add(a, b),
  raw_js_mul: (a, b) => runtime.mul(a, b),
};
