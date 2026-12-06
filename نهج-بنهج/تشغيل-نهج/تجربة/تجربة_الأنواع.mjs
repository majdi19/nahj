// Interface experiment (sections 3 to 7 of واجهة-التشغيل.md): the proposed WasmGC representation, built by hand.
//   timeout 120 node تجربة_الأنواع.mjs        (Node 24 headless; writes nothing)
import { Module, T, struct, array, func, op, HT } from "./ثنائي.mjs";

let fails = 0;
const say = (ok, name, detail = "") => { if (!ok) fails++; console.log((ok ? "OK   " : "FAIL ") + name + (detail !== "" ? "  -> " + detail : "")); };
const attempt = (name, fn) => { try { const r = fn(); say(true, name, r === undefined ? "" : String(r)); return r; } catch (e) { say(false, name, e.constructor.name + ": " + e.message); } };
const expectThrow = (name, fn) => { try { fn(); say(false, name, "did not throw"); } catch (e) { say(true, name, "threw " + e.constructor.name + ": " + e.message.slice(0, 80)); } };

// ---- the rec group of section 3, as written there (the order can be permuted to test "same order in every module")
const NAMES = ["nil", "bool", "int", "limbs", "big", "float", "bytes", "str", "items", "list", "dict", "result"];
function recGroup(order = NAMES) {
  const idx = Object.fromEntries(order.map((n, i) => [n, i]));
  const defs = {
    nil: () => struct([]),
    bool: () => struct([[T.i32, 0]]),
    int: () => struct([[T.i64, 0]]),
    limbs: () => array(T.i32),
    big: () => struct([[T.i32, 0], [T.ref(idx.limbs), 0]]),
    float: () => struct([[T.f64, 0]]),
    bytes: () => array(T.i8),
    str: () => struct([[T.ref(idx.bytes), 0]]),
    items: () => array(T.anyref),
    list: () => struct([[T.ref(idx.items), 1], [T.i32, 1], [T.i32, 1]]),
    dict: () => struct([[T.ref(idx.items), 1], [T.ref(idx.items), 1], [T.refnull(idx.limbs), 1], [T.i32, 1], [T.i32, 1]]),
    result: () => struct([[T.i32, 0], [T.anyref, 0]]),
  };
  return { idx, comptypes: order.map((n) => defs[n]()) };
}

// the "runtime" module a Nahj-compiled runtime would be (written by hand here)
function runtimeModule(order) {
  const m = new Module();
  const g = recGroup(order);
  m.rec(g.comptypes);
  const ty = g.idx;
  const fAA_A = m.type(func([T.anyref, T.anyref], [T.anyref]));
  const fA_I = m.type(func([T.anyref], [T.i32]));
  const fAI_I = m.type(func([T.anyref, T.i32], [T.i32]));
  const fAI_A = m.type(func([T.anyref, T.i32], [T.anyref]));
  const fII_A = m.type(func([T.i32, T.i32], [T.anyref]));
  const fI64_A = m.type(func([T.i64], [T.anyref]));
  const fA_I64 = m.type(func([T.anyref], [T.i64]));
  const fI_A = m.type(func([T.i32], [T.anyref]));
  const fA_A = m.type(func([T.anyref], [T.anyref]));
  const f_A = m.type(func([], [T.anyref]));
  const fD_A = m.type(func([T.f64], [T.anyref]));
  m.memory(40);
  m.exportMemory("mem");
  const jsAdd = m.importFunc("js", "add", fAA_A);
  const jsMk = m.importFunc("js", "mk", fD_A);

  m.func(fII_A, [[1, T.refnull(ty.bytes)], [1, T.i32]], [  // mkstr(ptr, len)
    op.local_get(1), op.array_new_default(ty.bytes), op.local_set(2),
    op.i32_const(0), op.local_set(3),
    op.block, op.loop,
    op.local_get(3), op.local_get(1), op.i32_lt_u, op.i32_eqz, op.br_if(1),
    op.local_get(2), op.local_get(3), op.local_get(0), op.local_get(3), op.i32_add, op.i32_load8_u, op.array_set(ty.bytes),
    op.local_get(3), op.i32_const(1), op.i32_add, op.local_set(3), op.br(0),
    op.end, op.end,
    op.local_get(2), op.as_non_null, op.struct_new(ty.str),
  ], "mkstr");
  m.func(fA_I, [], [op.local_get(0), op.ref_cast(HT.idx(ty.str)), op.struct_get(ty.str, 0), op.array_len], "str_len");
  m.func(fAI_I, [], [op.local_get(0), op.ref_cast(HT.idx(ty.str)), op.struct_get(ty.str, 0), op.local_get(1), op.array_get_u(ty.bytes)], "str_byte");
  m.func(fAI_I, [[1, T.refnull(ty.bytes)], [1, T.i32]], [  // str_to_mem(s, ptr) -> len
    op.local_get(0), op.ref_cast(HT.idx(ty.str)), op.struct_get(ty.str, 0), op.local_set(2),
    op.i32_const(0), op.local_set(3),
    op.block, op.loop,
    op.local_get(3), op.local_get(2), op.array_len, op.i32_lt_u, op.i32_eqz, op.br_if(1),
    op.local_get(1), op.local_get(3), op.i32_add, op.local_get(2), op.local_get(3), op.array_get_u(ty.bytes), op.i32_store8,
    op.local_get(3), op.i32_const(1), op.i32_add, op.local_set(3), op.br(0),
    op.end, op.end,
    op.local_get(3),
  ], "str_to_mem");
  const isT = (ht, then, otherwise) => [op.local_get(0), op.ref_test(ht), op.if_i32, then, op.else, otherwise, op.end];
  m.func(fA_I, [], isT(HT.i31, op.i32_const(1), isT(HT.idx(ty.str), op.i32_const(2), isT(HT.idx(ty.int), op.i32_const(3), isT(HT.idx(ty.list), op.i32_const(4), op.i32_const(0))))), "kind");
  m.func(fI64_A, [], [op.local_get(0), op.struct_new(ty.int)], "mkint");
  m.func(fA_I64, [], [op.local_get(0), op.ref_cast(HT.idx(ty.int)), op.struct_get(ty.int, 0)], "int_get");
  m.func(fI_A, [], [op.local_get(0), op.ref_i31], "i31_of");
  m.func(fA_A, [], [op.local_get(0)], "echo");
  // add(a, b): two i31 -> i31 when the sum fits, else a JS number made by js.mk; anything else -> js.add (the old JS runtime)
  m.func(fAA_A, [[1, T.i32]], [
    op.local_get(0), op.ref_test(HT.i31), op.local_get(1), op.ref_test(HT.i31), op.i32_and,
    op.if_any,
    op.local_get(0), op.ref_cast(HT.i31), op.i31_get_s, op.local_get(1), op.ref_cast(HT.i31), op.i31_get_s, op.i32_add, op.local_set(2),
    op.local_get(2), op.i32_const(0x40000000), op.i32_add, op.i32_const(-2147483648), op.i32_lt_u,
    op.if_any, op.local_get(2), op.ref_i31, op.else, op.local_get(2), op.f64_convert_i32_s, op.call(jsMk), op.end,
    op.else,
    op.local_get(0), op.local_get(1), op.call(jsAdd),
    op.end,
  ], "add");
  m.func(f_A, [], [op.i32_const(2), op.array_new_default(ty.items), op.i32_const(0), op.i32_const(0), op.struct_new(ty.list)], "list_new");
  m.func(fAA_A, [[1, T.refnull(ty.list)], [1, T.refnull(ty.items)], [1, T.i32], [1, T.refnull(ty.items)]], [  // list_push(l, x) -> l
    op.local_get(0), op.ref_cast(HT.idx(ty.list)), op.local_set(2),
    op.local_get(2), op.struct_get(ty.list, 0), op.local_set(3),
    op.local_get(2), op.struct_get(ty.list, 1), op.local_set(4),
    op.local_get(4), op.local_get(3), op.array_len, op.i32_eq,
    op.if_empty,
    op.local_get(4), op.i32_const(2), [0x6c], op.i32_const(4), op.i32_add, op.array_new_default(ty.items), op.local_set(5),   // 2*len+4
    op.local_get(5), op.i32_const(0), op.local_get(3), op.i32_const(0), op.local_get(4), op.array_copy(ty.items, ty.items),
    op.local_get(2), op.local_get(5), op.as_non_null, op.struct_set(ty.list, 0),
    op.local_get(5), op.local_set(3),
    op.end,
    op.local_get(3), op.local_get(4), op.local_get(1), op.array_set(ty.items),
    op.local_get(2), op.local_get(4), op.i32_const(1), op.i32_add, op.struct_set(ty.list, 1),
    op.local_get(2),
  ], "list_push");
  m.func(fA_I, [], [op.local_get(0), op.ref_cast(HT.idx(ty.list)), op.struct_get(ty.list, 1)], "list_len");
  m.func(fAI_A, [], [op.local_get(0), op.ref_cast(HT.idx(ty.list)), op.struct_get(ty.list, 0), op.local_get(1), op.array_get(ty.items)], "list_get");
  return m;
}

// a consumer that carries its OWN copy of the rec group (a compiled Nahj program), imports rt.str_len from the runtime
function consumerModule(order, withImports = true) {
  const m = new Module();
  const g = recGroup(order);
  m.rec(g.comptypes);
  const fA_I = m.type(func([T.anyref], [T.i32]));
  const fA_A = m.type(func([T.anyref], [T.anyref]));
  let viaImport = -1;
  if (withImports) viaImport = m.importFunc("rt", "str_len", fA_I);
  m.func(fA_I, [], [op.local_get(0), op.ref_cast(HT.idx(g.idx.str)), op.struct_get(g.idx.str, 0), op.array_len], "own_str_len");
  if (withImports) m.func(fA_I, [], [op.local_get(0), op.call(viaImport)], "via_import");
  m.importGlobal("k", "0", T.anyref);
  m.func(fA_A, [], [[0x23, 0]], "const0");
  return m;
}

const runtimeBytes = runtimeModule().bytes();
console.log("runtime module bytes:", runtimeBytes.length);

// ---------------------------------------------------------------- E1: the rec group and the module validate
attempt("E1 rec group (12 types) + runtime module validates", () => WebAssembly.validate(runtimeBytes) ? "valid" : (() => { throw new Error("invalid"); })());
const jsImports = { js: { add: (a, b) => a + b, mk: (d) => d } };
const rt = new WebAssembly.Instance(new WebAssembly.Module(runtimeBytes), jsImports).exports;

const putBytes = (s) => { const b = Buffer.from(s, "utf8"); new Uint8Array(rt.mem.buffer).set(b, 1024); return rt.mkstr(1024, b.length); };
const readStr = (v) => { const n = rt.str_len(v); return Buffer.from(new Uint8Array(rt.mem.buffer, 0, 0)).toString() + (rt.str_to_mem(v, 2000000), Buffer.from(rt.mem.buffer, 2000000, n).toString("utf8")); };

// ---------------------------------------------------------------- E2: JS can hold, pass back, and cannot read a $str
const s1 = putBytes("مرحبا");
say(typeof s1 === "object" && s1 !== null, "E2 $str reaches JS as an opaque object", "typeof=" + typeof s1 + " proto=" + Object.getPrototypeOf(s1) + " keys=" + JSON.stringify(Object.keys(s1)));
say(rt.str_len(s1) === 10, "E2 str_len(\"مرحبا\") via export = 10 UTF-8 bytes", String(rt.str_len(s1)));
say(readStr(s1) === "مرحبا", "E2 round trip through linear memory (output path)", readStr(s1));
say(rt.echo(s1) === s1, "E2 JS -> wasm -> JS keeps identity of the GC object");

// ---------------------------------------------------------------- E3: what wasm sees of today's JS values (section 1 representation)
const kindName = ["foreign", "i31", "str", "int", "list"];
const probe = (label, v) => console.log("     kind(" + label + ") = " + kindName[rt.kind(v)]);
probe("5", 5); probe("-5", -5); probe("2**30-1", 2 ** 30 - 1); probe("2**30", 2 ** 30); probe("2**40", 2 ** 40); probe("1.5", 1.5);
probe("10n**30n", 10n ** 30n); probe('"hi" (JS string)', "hi"); probe("true", true); probe("undefined", undefined); probe("{}", {});
say(rt.kind(5) === 1 && rt.kind(-5) === 1 && rt.kind(2 ** 30 - 1) === 1 && rt.kind(-(2 ** 30)) === 1, "E3 JS integers in [-2^30, 2^30-1] arrive as i31ref");
say(rt.kind(2 ** 30) === 0 && rt.kind(2 ** 40) === 0, "E3 JS safe integers outside the i31 range arrive as opaque foreign values (NOT i31, NOT $int)");
say(rt.kind("hi") === 0 && rt.kind(true) === 0 && rt.kind(10n ** 30n) === 0, "E3 JS strings, booleans, bigints arrive as opaque foreign values");
say(rt.i31_of(-1073741824) === -1073741824 && rt.i31_of(1073741823) === 1073741823, "E3 i31ref goes back to JS as a plain number");
say(rt.echo(2 ** 40) === 2 ** 40 && rt.echo("hi") === "hi" && rt.echo(10n ** 30n) === 10n ** 30n, "E3 foreign values round-trip unchanged through anyref");

// ---------------------------------------------------------------- E4: add() = small fast path in wasm, JS fallback for everything else
say(rt.add(2, 3) === 5, "E4 add(i31,i31) stays in wasm", String(rt.add(2, 3)));
say(rt.add(2 ** 30 - 1, 1) === 2 ** 30, "E4 i31 overflow leaves through js.mk as a JS number", String(rt.add(2 ** 30 - 1, 1)));
say(rt.add(2 ** 40, 1) === 2 ** 40 + 1 && rt.add("a", "b") === "ab", "E4 non-i31 operands fall back to the JS add", rt.add("a", "b"));

// ---------------------------------------------------------------- E5: lists: mutable non-null array field, growth by array.copy
let L = rt.list_new();
for (let i = 0; i < 1000; i++) L = rt.list_push(L, i % 7 === 0 ? s1 : i);
say(rt.list_len(L) === 1000 && rt.list_get(L, 7) === s1 && rt.list_get(L, 999) === 999 && rt.kind(L) === 4, "E5 $list push x1000 (growth), get, kind", "len=" + rt.list_len(L));

// ---------------------------------------------------------------- E6: wasm -> wasm linking without JS in the middle; shared rec group across modules
const consBytes = consumerModule().bytes();
const cons = attempt("E6 consumer module with its own copy of the rec group validates", () => { if (!WebAssembly.validate(consBytes)) throw new Error("invalid"); return "valid"; });
void cons;
const k0 = new WebAssembly.Global({ value: "anyref", mutable: false }, s1);
const ci = new WebAssembly.Instance(new WebAssembly.Module(consBytes), { rt: { str_len: rt.str_len }, k: { 0: k0 } }).exports;
say(ci.own_str_len(s1) === 10, "E6 ref.cast to the consumer's OWN $str accepts the runtime's $str (identical rec group = same type)", String(ci.own_str_len(s1)));
say(ci.via_import(s1) === 10, "E6 consumer calls the runtime export directly as import rt.str_len (wasm to wasm)");
say(ci.const0() === s1, "E6 a constant global of type anyref can hold a $str made by the runtime (new WebAssembly.Global)");
const swapped = ["nil", "bool", "bytes", "int", "limbs", "big", "float", "str", "items", "list", "dict", "result"];
const badBytes = consumerModule(swapped).bytes();
const bad = new WebAssembly.Instance(new WebAssembly.Module(badBytes), { rt: { str_len: rt.str_len }, k: { 0: k0 } }).exports;
expectThrow("E6 same types in a DIFFERENT order are different types: cast traps", () => bad.own_str_len(s1));
const fewer = (() => { const m = new Module(); const g = recGroup(NAMES.slice(0, 8)); m.rec(g.comptypes); const fA_I = m.type(func([T.anyref], [T.i32])); m.func(fA_I, [], [op.local_get(0), op.ref_cast(HT.idx(g.idx.str)), op.struct_get(g.idx.str, 0), op.array_len], "own_str_len"); return m.bytes(); })();
const few = new WebAssembly.Instance(new WebAssembly.Module(fewer), {}).exports;
expectThrow("E6 a SUBSET of the rec group (only the 8 types a module uses) is NOT the same type: cast traps", () => few.own_str_len(s1));

// ---------------------------------------------------------------- E7: the output path (JS cannot read $bytes)
const big = "س".repeat(500000); // 1,000,000 bytes
const bigStr = putBytesLarge(big);
function putBytesLarge(s) {
  const b = Buffer.from(s, "utf8");
  if (b.length + 3000000 > rt.mem.buffer.byteLength) rt.mem.grow(Math.ceil((b.length + 3000000 - rt.mem.buffer.byteLength) / 65536));
  new Uint8Array(rt.mem.buffer).set(b, 3000000);
  return rt.mkstr(3000000, b.length);
}
let t = performance.now();
const n1 = rt.str_to_mem(bigStr, 100);
const dec = Buffer.from(rt.mem.buffer, 100, n1).toString("utf8");
const tMem = performance.now() - t;
t = performance.now();
const bytes = Buffer.alloc(rt.str_len(bigStr));
for (let i = 0; i < bytes.length; i++) bytes[i] = rt.str_byte(bigStr, i);
const tByte = performance.now() - t;
say(dec === big && bytes.toString("utf8") === big, "E7 1 MB text out: linear-memory copy vs per-byte str_byte", "memory " + tMem.toFixed(2) + " ms, per-byte calls " + tByte.toFixed(1) + " ms (" + (tByte / tMem).toFixed(0) + "x slower)");
t = performance.now();
const nbig = rt.str_len(bigStr);
for (let i = 0; i < 300000; i++) rt.str_len(s1);
const tCall = performance.now() - t;
say(nbig === 1000000, "E7 JS to wasm call cost", (tCall / 300000 * 1e6).toFixed(0) + " ns per call");

// ---------------------------------------------------------------- E8: js-string builtins (an alternative bridge for JS strings, Node 24 / V8 13.x)
{
  const m = new Module();
  const fExt_I = m.type(func([T.externref], [T.i32]));
  const imp = m.importFunc("wasm:js-string", "length", fExt_I);
  m.func(fExt_I, [], [op.local_get(0), op.call(imp)], "jslen");
  try {
    const mod = new WebAssembly.Module(m.bytes(), { builtins: ["js-string"] });
    const inst = new WebAssembly.Instance(mod, {});
    say(inst.exports.jslen("héllo wörld") === 11, "E8 js-string builtins: wasm reads a JS string length with no JS import", String(inst.exports.jslen("héllo wörld")));
  } catch (e) { say(false, "E8 js-string builtins", e.constructor.name + ": " + e.message.slice(0, 120)); }
}

console.log(fails === 0 ? "ALL OK" : "FAILURES: " + fails);
process.exitCode = fails === 0 ? 0 : 1;
