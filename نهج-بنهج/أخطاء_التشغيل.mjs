// A runtime error of a compiled program, told as the Rust engine tells it (same code, line, column and help).
// The site comes from the module (the exported «site» global and the «P» lines); the values travel on the error.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const shown = (key) => (typeof key === "string" ? '"' + key + '"' : typeof key === "boolean" ? (key ? "صح" : "خطأ") : String(key));

// ---------------------------------------------------------------- «قصدك …؟», as the engine picks it

function distance(a, b) {
  let prev = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    const cur = new Array(b.length + 1).fill(i);
    for (let j = 1; j <= b.length; j++) cur[j] = Math.min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    prev = cur;
  }
  return prev[b.length];
}

const plain = (w) => w.replace(/[\u064B-\u0652\u0640]/g, "");

function closest(name, names) {
  const a = [...name];
  const limit = a.length <= 3 ? 1 : 2;
  const scored = [];
  for (const c of new Set(names)) {
    if (c === name) continue;
    const d = distance(a, [...c]);
    if (d <= limit && d < Math.max(a.length, 1)) scored.push([d, c]);
  }
  scored.sort((x, y) => x[0] - y[0] || (x[1] < y[1] ? -1 : x[1] > y[1] ? 1 : 0));
  return scored.slice(0, 2).map((x) => x[1]);
}

// the program's own names, the built-ins and the modules of the word table
function visibleNames(source) {
  const names = [];
  for (const m of source.matchAll(/^\s*(?:ليكن|ثابت|عرّف|عرف|عدّل|عدل)\s+([^\s=()]+)/gm)) names.push(plain(m[1]));
  try {
    const table = fs.readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "lang0", "كلمات.txt"), "utf8");
    for (const line of table.split(/\r?\n/)) {
      const [id, word] = line.split("|").map((x) => x.trim());
      if (word && (id.startsWith("fn.") || id.startsWith("mod."))) names.push(plain(word));
    }
  } catch {
    // without the table: only the program's names are offered
  }
  return names;
}

const typeNumber = (t) => t === "صحيح" || t === "عشري";

function words(e, site, source, line) {
  const at = site ? [...line].slice(site.column - 1).join("") : "";
  if (e.info?.code === "X018") {
    // the condition as written: up to the next «و»/«أو» or the end of the line
    const src = at.split(/ (?:و|أو|وإلا) /)[0].trimEnd();
    const { value, type } = e.info;
    const fix = typeNumber(type) ? `${src} لا يساوي 0` : type === "نص" ? `${src} لا يساوي ""` : type === "قائمة" || type === "قاموس" ? `عدد ${src} أكبر من 0` : `${src} يساوي ...`;
    const start = [...line].slice(0, site.column - 1).join("");
    const fixed = (start + fix + at.slice(src.length)).trim();
    return ["X018", `يجب أن يكون الشرط صح أو خطأ، والقيمة هنا ${shown(value)} (نوعها ${type}).`, `لا يُقبل مكان صح/خطأ من القيم الأخرى إلا 1 (صح) و0 (خطأ). اكتب مقارنة واضحة مثل ${fix}`, fixed];
  }
  if (site?.code === "X019" && e.message === "runtime error") {
    const kw = site.extra === "cont" ? "تابع" : "توقف";
    return ["X019", `يجب أن تكون «${kw}» داخل حلقة (لكل أو طالما).`, "استعمل «توقف» و«تابع» داخل الحلقات فقط."];
  }
  if (site?.code === "X007" && e.message === "runtime error") {
    const name = site.extra;
    if (!visibleNames(source).includes(plain(name))) return null;
    return ["X007", `لا يمكنك تغيير «${name}» داخل الدالة لأنها معرّفة خارجها.`,
      `تستعمل الدالة نسخًا من القيم. أرجع القيمة الجديدة بـ«أرجع» وخزّنها خارج الدالة، أو اكتب الدالة بـ«عدّل» لتعديل المتغير الذي تمرّره إليها (${name}).`];
  }
  if (e.info?.code === "X005") {
    const { i, n, what } = e.info;
    const help = i === 0 ? "العد بنهج من 1: الأول عنصر 1 من س، والآخر عنصر (طول س) من س."
      : i < 0 ? "لا عدّ من الآخر بالسالب، فالمواقع من 1 إلى عدد العناصر. للآخر اكتب عنصر (طول س) من س."
      : n === 0 ? `لا مواقع في ${what} لعدم وجود عناصر.` : `تبدأ المواقع من 1، وآخر موقع صالح هو ${n}.`;
    return ["X005", `الموقع ${i} خارج حدود ${what} (عدد العناصر ${n}).`, help];
  }
  if (e.info?.code === "X006") return ["X006", `لا يوجد مفتاح ${shown(e.info.key)} في القاموس.`, "تحقّق من وجود المفتاح أولًا هكذا يحتوي ق على م"];
  if (e.message === "division by zero") return ["X003", "لا يمكنك القسمة على صفر.", "المقسوم عليه صفر. افحصه قبل القسمة هكذا إذا ب != 0 فاطبع أ / ب"];
  if (site?.code === "X001" && e.message === "runtime error") {
    const name = site.extra;
    const names = visibleNames(source);
    let near = closest(name, names);
    const bare = (w) => (w.startsWith("ال") && w.length > 2 ? w.slice(2) : w);
    if (!near.length) near = closest(bare(name), names.map(bare));
    if (near.length) {
      const fixed = line.replace(name, () => near[0]).trim();
      return ["X001", `الاسم «${name}» غير معرّف.`, `هل تقصد ${near.map((c) => `«${c}»`).join(" أو ")}؟`, fixed];
    }
    return ["X001", `الاسم «${name}» غير معرّف.`, "ربما لم تعرّف الاسم أو أخطأت في كتابته. عرّفه بـ«ليكن» قبل استعماله."];
  }
  return null;
}

/** true when the error was told in Arabic */
export function report(e, site) {
  if (!site) return false;
  const file = process.env.NAHJ_SOURCE;
  const name = process.env.NAHJ_NAME ?? file ?? "";
  let source = "";
  try {
    source = fs.readFileSync(file, "utf8").replace(/^\uFEFF/, "");
  } catch {
    // no source at hand: the message goes without the line
  }
  const line = source.split(/\r?\n/)[site.row - 1] ?? "";
  const told = words(e, site, source, line);
  // the site is the last operation that could fail: it must be of the same kind as the error
  if (!told || !(site.code === told[0] || (site.code === "XM" && (told[0] === "X005" || told[0] === "X006")))) return false;
  const [code, message, help, fixed] = told;
  const out = [`خطأ [${code}]: ${message}`, `  ← ${name}، السطر ${site.row}، العمود ${site.column}`];
  if (line) out.push(`  ${site.row} │ ${line}`);
  out.push(`  شرح: ${help}`);
  if (fixed) out.push(`  مثال: ${fixed}`);
  process.stderr.write(out.join("\n") + "\n");
  return true;
}

// ---------------------------------------------------------------- the Nahj runtime: it fails without saying with what

/** Wraps a Nahj runtime entry that can be out of bounds or miss a key, so that the values travel with the error. */
export function explain(name, fn, rt) {
  if (name === "b") {
    return (x) => {
      try {
        return fn(x);
      } catch (e) {
        if (!e.info) {
          // a list or dict of the Nahj runtime is a wasm struct: show it with the runtime's own text
          const shownAs = rt.text && typeof x === "object" && x !== null ? { toString: () => rt.text(x) } : x;
          e.info = { code: "X018", value: shownAs, type: rt.typename(x) };
        }
        throw e;
      }
    };
  }
  if (!["item", "value", "remove", "put"].includes(name)) return fn;
  return (...args) => {
    try {
      return fn(...args);
    } catch (e) {
      const from = name === "put" ? args[2] : args[1];
      const at = name === "put" ? args[1] : args[0];
      const text = typeof from === "string";
      const list = rt.isList ? typeof from === "object" && from !== null && Boolean(rt.isList(from)) : from?.a !== undefined;
      if (!e.info && (name === "value" || (name === "remove" && !list))) e.info = { code: "X006", key: at };
      else if (!e.info && (text || list)) {
        const n = text || rt.isList ? Number(rt.len(from)) : from.a.length;
        const i = Number(at);
        if (i < 1 || i > n) e.info = { code: "X005", i, n, what: text ? "النص" : "القائمة" };
      }
      throw e;
    }
  };
}
