#!/usr/bin/env node
// يشغّل برنامج نهج بلا Rust أبدًا: «البذرة» (مترجم نهج مترجَم لـwasm) بتترجمه على node، وبعدين node بيشغّل الناتج.
//
//   node نهج-wasm.mjs برنامج.nahj              ترجمة وتشغيل
//   node نهج-wasm.mjs --نهج-رن برنامج.nahj      نفسه، ومكتبة التشغيل المكتوبة بنهج (أعداد، نصوص، قوائم، قواميس، طباعة)
//   node نهج-wasm.mjs --ترجم برنامج.nahj        يطبع الناتج المترجَم (NOONWASM1) بلا تشغيل
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const runner = path.join(here, "شغّل_wasm.mjs");
const seed = path.join(here, "بذرة", "مترجم.nw");
// the runtime written in Nahj (numbers, texts, lists, dictionaries, printing) and its loader
const nahjRuntime = path.join(here, "بذرة", "تشغيل_كامل.nw");
const nahjRunner = path.join(here, "تشغيل-نهج", "شغّل_كامل.mjs");
const diagnoser = path.join(here, "بذرة", "تشخيص.nw");

const args = process.argv.slice(2);
const flag = (name) => {
  const i = args.indexOf(name);
  if (i < 0) return false;
  args.splice(i, 1);
  return true;
};
const inNahj = flag("--نهج-رن");
const compileOnly = flag("--ترجم");
if (args.length !== 1) {
  process.stderr.write("الاستعمال: node نهج-wasm.mjs [--نهج-رن] [--ترجم] برنامج.nahj\n");
  process.exit(2);
}
const file = path.resolve(args[0]);
if (!fs.existsSync(file)) {
  process.stderr.write("الملف مش موجود: " + args[0] + "\n");
  process.exit(2);
}

// the environment of the compiler step never overrides the runtime: the seed runs exactly as it was made
const clean = { ...process.env };
delete clean.NAHJ_RUNTIME_WASM;
const compiled = spawnSync(process.execPath, [runner, seed, file], { env: clean, maxBuffer: 1 << 28 });
if (compiled.status !== 0) {
  // the common mistakes are told the way the Rust engine tells them (تشخيص.nahj, compiled by the same seed)
  const found = spawnSync(process.execPath, [runner, diagnoser, file], { env: clean, maxBuffer: 1 << 24 });
  const message = found.status === 0 ? found.stdout.toString("utf8") : "";
  // the compiler stops with `أوقف "رسالة"`, which is a missing-key error whose key is the message: tell it as it is
  const stopped = /لا يوجد مفتاح "([^"]+)" في القاموس/.exec(compiled.stderr.toString("utf8"));
  if (message) process.stderr.write(message.replace("FILE", () => args[0]));
  else if (stopped) process.stderr.write("خطأ: " + stopped[1] + "\n");
  else process.stderr.write("خطأ: ما قدرت أترجم البرنامج، وما عرفت أحدد الغلط. راجع المسافات والأقواس والكلمات.\n");
  process.exit(1);
}
if (compileOnly) {
  process.stdout.write(compiled.stdout);
  process.exit(0);
}
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "nahj-wasm-"));
const out = path.join(dir, "برنامج.nw");
let status = 1;
try {
  fs.writeFileSync(out, compiled.stdout);
  const named = { ...clean, NAHJ_SOURCE: file, NAHJ_NAME: args[0] };
  const env = inNahj ? { ...named, NAHJ_RUNTIME_WASM: nahjRuntime } : named;
  status = spawnSync(process.execPath, [inNahj ? nahjRunner : runner, out], { env, stdio: "inherit" }).status ?? 1;
} finally {
  fs.rmSync(dir, { recursive: true, force: true });
}
process.exit(status);
