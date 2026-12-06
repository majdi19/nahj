// نسخة «شغّل_wasm.mjs» لوحدة التشغيل الكاملة (أعداد + نصوص + قوائم + قواميس + طباعة): بتضيف العمليات الخام لقيمنا وتلف التصديرات اللي توقيعها مختلف.
// node شغّل_wasm.mjs ناتج.nw [ملف الدخل لمدخل_المترجم] [--wasm مسار.wasm]
// NAHJ_RUNTIME_WASM=وحدة.wasm: its exports override single rt functions of the same name (see واجهة-التشغيل.md).
// The .nw file is the text the Nahj-written backend prints: constants, then the wasm binary as hex.
import fs from "node:fs";
import { report, explain } from "../أخطاء_التشغيل.mjs";
import { runtime, flush, reportError, makeFloat } from "../%D9%85%D9%83%D8%AA%D8%A8%D8%A9_%D8%A7%D9%84%D8%AA%D8%B4%D8%BA%D9%8A%D9%84.mjs";
import { raw as rawNumbers, bindLimbs } from "../raw_numbers.mjs";
import { rawValues, adapt } from "./raw_%D9%82%D9%8A%D9%85.mjs";
const raw = { ...rawNumbers, ...rawValues };

const ESCAPES = { n: "\n", t: "\t", r: "\r", "\\": "\\" };

function load(path) {
  const constants = [];
  let hex = "";
  const sites = new Map();
  const text = fs.readFileSync(path, "utf8");
  const lines = text.split("\n");
  if (lines[0] !== "NOONWASM1") throw new Error("not a Nahj wasm file");
  for (const line of lines) {
    if (line.startsWith("K\t")) {
      const kind = line[2];
      const raw = line.slice(4);
      if (kind === "s") constants.push(raw.replace(/\\(.)/g, (_, c) => ESCAPES[c]));
      else if (kind === "i") {
        const big = BigInt(raw);
        const small = big <= BigInt(Number.MAX_SAFE_INTEGER) && big >= -BigInt(Number.MAX_SAFE_INTEGER);
        constants.push(small ? Number(big) : big);
      } else if (kind === "f") constants.push(makeFloat(Number(raw)));
      else if (kind === "b") constants.push(raw === "1");
      else constants.push(undefined);
    } else if (line.startsWith("W\t")) hex += line.slice(2);
    else if (line.startsWith("P\t")) {
      const [, id, row, column, code, extra] = line.split("\t");
      sites.set(Number(id), { row: Number(row), column: Number(column), code, extra });
    }
  }
  return { constants, bytes: Buffer.from(hex, "hex"), sites };
}

// a runtime module (Nahj compiled to wasm) imports the JS functions it does not replace from "rt" or "js"
const OWN = /^(lst_\d+|item|len|append|each|alen|aget)$/;
const MARKS = new Set(["s", "own"]);

function nahjRuntime() {
  const path = process.env.NAHJ_RUNTIME_WASM;
  if (!path) return {};
  // a .nw runtime module (Nahj compiled with --rtmode): its constants and the raw operations it imports
  if (path.endsWith(".nw")) {
    const { constants, bytes } = load(path);
    const module = new WebAssembly.Module(bytes);
    const imports = { rt: {}, k: {} };
    let own = null;
    for (const { module: space, name } of WebAssembly.Module.imports(module)) {
      if (space === "k") imports.k[name] = new WebAssembly.Global({ value: "anyref", mutable: false }, constants[Number(name)]);
      // the runtime's own code makes and reads lists and dicts too: those operations are its own exports, not JavaScript's
      else if (OWN.test(name)) imports.rt[name] = (...a) => own[name](...a);
      else if (MARKS.has(name)) {
        // s and own are Nahj functions too, and passing a value inside them asks for s again: the inner ask is a no-op
        let busy = false;
        imports.rt[name] = (x) => {
          if (busy) return x;
          busy = true;
          try {
            return own[name](x);
          } finally {
            busy = false;
          }
        };
      }
      else imports.rt[name] = raw[name] ?? runtime[name.replace(/_\d+$/, "")];
      if (space !== "k" && !imports.rt[name]) throw new Error("missing raw function " + name);
    }
    const { exports } = new WebAssembly.Instance(module, imports);
    bindLimbs(exports);
    own = adapt(exports);
    return own;
  }
  const module = new WebAssembly.Module(fs.readFileSync(path));
  return new WebAssembly.Instance(module, { rt: runtime, js: runtime }).exports;
}

// what the error messages ask of values: the Nahj runtime's own (its lists and dicts are wasm structs)
function nahjValues(nahj) {
  if (!nahj.is_list) return runtime;
  return { len: nahj.len, typename: nahj.typename, text: nahj.text, isList: nahj.is_list };
}

function instantiate(module, constants) {
  const nahj = nahjRuntime();
  const imports = { rt: {}, k: {} };
  for (const { module: space, name } of WebAssembly.Module.imports(module)) {
    if (space === "k") {
      imports.k[name] = new WebAssembly.Global({ value: "anyref", mutable: false }, constants[Number(name)]);
    } else {
      const base = name.replace(/_\d+$/, "");
      // a wasm export passed as an import is called wasm to wasm, without going through JS
      const fn = nahj[name] ?? runtime[base];
      if (!fn) throw new Error("missing runtime function " + name);
      imports.rt[name] = nahj[name] ? explain(base, fn, nahjValues(nahj)) : fn;
    }
  }
  return new WebAssembly.Instance(module, imports);
}

const { constants, bytes, sites } = load(process.argv[2]);
let running = null;
const dump = process.argv.indexOf("--wasm");
if (dump > 0) fs.writeFileSync(process.argv[dump + 1], bytes);
try {
  running = instantiate(new WebAssembly.Module(bytes), constants);
  running.exports.main();
  flush();
} catch (e) {
  flush();
  if (!report(e, sites.get(running?.exports.site?.value))) reportError(e);
  process.exitCode = 1;
}
