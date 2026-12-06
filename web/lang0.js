// Glue for lang0.wasm (core: run, check, seed, clock, echo) and lang0-tools.wasm (tools: toPython, format).
// Raw C ABI, no wasm-bindgen. Works in browsers and Node (ESM).
//
// The tools module is optional and lazy: it is fetched only when someone first needs it.
//   const l = await loadLang0(coreSource, { tools: './lang0-tools.wasm' });  // `tools`: URL string, bytes, or () => Promise<bytes|Response>
//   await l.loadTools();                       // downloads + instantiates lang0-tools.wasm once (idempotent)
//   l.toPython(src, flags); l.format(src);     // synchronous after loadTools(); before it they answer { ok:false, needsTools:true }
// `toPythonAsync` / `formatAsync` do both steps for callers that can wait.
//
// Streaming output: pass `{ onOut(bytes: Uint8Array) }` to loadLang0 and it is called with what a program prints WHILE it runs
// (the wasm imports `env.nahj_out`). A worker uses it to keep the partial output when an endless loop is stopped by killing the worker.
const enc = new TextEncoder(), dec = new TextDecoder();

async function instantiate(source, imports = {}) {
  if (typeof source === 'string') return (await WebAssembly.instantiateStreaming(fetch(source), imports)).instance;
  return (await WebAssembly.instantiate(source, imports)).instance;
}

// Calls an export that takes (ptr,len,...) and returns a packed [u32 LE length][UTF-8 JSON] buffer.
function makeCaller(x) {
  const put = (s) => {
    const b = enc.encode(s);
    const p = x.alloc(b.length);
    new Uint8Array(x.memory.buffer, p, b.length).set(b);
    return [p, b.length];
  };
  const take = (rp) => {
    const len = new DataView(x.memory.buffer).getUint32(rp, true);
    const json = dec.decode(new Uint8Array(x.memory.buffer, rp + 4, len));
    x.dealloc(rp, 4 + len);
    return JSON.parse(json);
  };
  return { put, take };
}

export async function loadLang0(source /* URL string, Response promise, or bytes */, opts = {}) {
  let x = null;
  const imports = { env: { nahj_out(ptr, len) { if (opts.onOut && x) opts.onOut(new Uint8Array(x.memory.buffer, ptr, len).slice()); } } };
  x = (await instantiate(source, imports)).exports;
  const { put, take } = makeCaller(x);

  // ───── tools module (lazy) ─────
  let tx = null, toolsPromise = null;
  const needsTools = (extra) => ({ ok: false, needsTools: true, diags: [], ...extra });
  async function loadTools() {
    if (tx) return true;
    if (!toolsPromise) {
      toolsPromise = (async () => {
        let t = opts.tools;
        if (typeof t === 'function') t = await t();
        if (t == null) throw new Error('lang0-tools.wasm غير محدد: مرّر { tools } لـ loadLang0');
        tx = (await instantiate(t, imports)).exports;
        return true;
      })().catch((e) => { toolsPromise = null; throw e; });
    }
    return toolsPromise;
  }
  const toolsCall = (fn, src, ...rest) => {
    const { put: tput, take: ttake } = makeCaller(tx);
    const [sp, sl] = tput(src);
    const rp = tx[fn](sp, sl, ...rest);
    tx.dealloc(sp, sl);
    return ttake(rp);
  };

  return {
    // run(src, stdin) -> { ok, stdout, diagnostics }
    run(src, stdin = '') {
      const [sp, sl] = put(src), [ip, il] = put(stdin);
      if (x.set_clock) x.set_clock(Date.now() / 1000, BigInt(-new Date().getTimezoneOffset() * 60));
      const rp = x.run(sp, sl, ip, il);
      x.dealloc(sp, sl); x.dealloc(ip, il);
      return take(rp);
    },
    // sessionRun(src, stdin) -> same report as run (plus needsInput:true when the answers ran out), but the program's
    // top-level names stay in the session for replEval. Falls back to run() on an older wasm.
    sessionRun(src, stdin = '') {
      if (!x.session_run) return this.run(src, stdin);
      const [sp, sl] = put(src), [ip, il] = put(stdin);
      if (x.set_clock) x.set_clock(Date.now() / 1000, BigInt(-new Date().getTimezoneOffset() * 60));
      const rp = x.session_run(sp, sl, ip, il);
      x.dealloc(sp, sl); x.dealloc(ip, il);
      return take(rp);
    },
    // replEval(src, dry) -> { ok, stdout, value (string|null), def, incomplete, diags }; dry = only tell if the text is an unfinished block
    replEval(src, dry = false, stdin = '') {
      if (!x.repl_eval) return { ok: false, stdout: '', value: null, def: false, incomplete: false, diags: [], diagnostics: 'الجلسة غير متاحة بهذا الإصدار', unsupported: true };
      const [sp, sl] = put(src);
      let rp;
      if (stdin && x.repl_eval_in) { // الأجوبة لـ«اسأل» داخل السطر (واحد لكل سطر)
        const [ip, il] = put(stdin);
        rp = x.repl_eval_in(sp, sl, dry ? 1 : 0, ip, il);
        x.dealloc(ip, il);
      } else rp = x.repl_eval(sp, sl, dry ? 1 : 0);
      x.dealloc(sp, sl);
      return take(rp);
    },
    replReset() { if (x.repl_reset) x.repl_reset(); },
    // Only in a wasm built with the `lawha` feature (lang0-publish.wasm): what the last run or session line drew with «لوحة»,
    // as { nums: Float64Array of records, strings: colours and texts }, or null when it drew nothing (lang0/src/stdlib/lawha.rs).
    takeDraw() {
      if (!x.draw_len) return null;
      const n = x.draw_len();
      if (!n) return null;
      const nums = new Float64Array(x.memory.buffer, x.draw_ptr(), n).slice();
      return { nums, strings: take(x.draw_strings()) };
    },
    // check(src) -> { ok, diags: [{severity, code, message, help, suggestion, line, col, endLine, endCol, from, to}] }
    check(src) {
      const [sp, sl] = put(src);
      const rp = x.check(sp, sl);
      x.dealloc(sp, sl);
      return take(rp);
    },
    // toPython(src, flags) -> { ok, python, diags }.  flags: 1 = contest mode, 2 = strict.  Needs the tools module.
    toPython(src, flags = 0) {
      if (!tx) return needsTools({ python: '' });
      return toolsCall('to_python', src, flags);
    },
    // format(src) -> { ok, text, diags }.  Needs the tools module.
    format(src) {
      if (!tx) return needsTools({ text: src });
      return toolsCall('format', src);
    },
    // formatStyle(src, style) -> { ok, text, diags }.  style: 'short' | 'prose' (anything else = the plain formatter). Needs the tools module.
    formatStyle(src, style) {
      if (!tx) return needsTools({ text: src });
      return toolsCall('format_style', src, style === 'short' ? 1 : style === 'prose' ? 2 : 0);
    },
    loadTools,
    get toolsLoaded() { return !!tx; },
    async toPythonAsync(src, flags = 0) { await loadTools(); return this.toPython(src, flags); },
    async formatAsync(src) { await loadTools(); return this.format(src); },
    setSeed(n) { x.set_seed(BigInt(n)); },
    // Only in a wasm built with the `packs` feature (lang0-publish.wasm, the editor's «انشر»): a source for `استخدم name`
    // kept in memory, and the names a program imports with one word.
    addModule(name, src) {
      if (!x.add_module) return false;
      const [np, nl] = put(name), [sp, sl] = put(src);
      const ok = x.add_module(np, nl, sp, sl);
      x.dealloc(np, nl); x.dealloc(sp, sl);
      return !!ok;
    },
    usedModules(src) {
      if (!x.used_modules) return null;
      const [sp, sl] = put(src);
      const rp = x.used_modules(sp, sl);
      x.dealloc(sp, sl);
      return take(rp);
    },
    // 0 = «اسأل» لا تطبع الجواب (الافتراضي)، 1 = تطبعه بعد السؤال، 2 = تطبعه بين U+E000 وU+E001 ليلوّنه المحرر
    setEchoInput(mode) { if (x.set_echo_input) x.set_echo_input(mode); },
    /** true = the bytecode VM (default; the tree interpreter still runs what it cannot compile), false = the tree interpreter. Returns false when this wasm has no `set_vm`. */
    setVm(on) { if (x.set_vm) { x.set_vm(on ? 1 : 0); return true; } return false; },
  };
}
