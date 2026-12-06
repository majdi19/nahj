// ناتج «lang0 verify» → { kind: 'proved' | 'failed' | 'unknown' | 'empty' | 'error', rows }. بلا DOM.
// مشترك بين أمر «تحقّق» (panel.js) و«العرض» (src/show). «مُثبت» بس إذا المتحقق رجّع صفر، وفي دالة وحدة عالأقل متحقق منها،
// وما في ولا ✗ ولا ؟. الأسطر بتنعرض متل ما طلعت، إلا: اسم الملف المؤقت (بيصير «السطر N»)، وقائمة الافتراضات (فيها
// أسماء لاتينية: بتتلخّص).

const ASSUMED = 'يفترض البرهان انتهاء البرنامج وأن المدخلات أعداد صحيحة أو قيم منطقية.';
const NO_SOLVER = 'برنامج البرهان «زي ثري» غير متاح في هذه النسخة من المحرر.';
const NO_SOLVER_HELP = 'لتشغيل البرهان ضع «زي ثري» (z3) في مجلد z3 بجوار المحرر. تعمل بقية وظائف المحرر دونه.';
const BROKEN_SOLVER = 'تعذّر تشغيل برنامج البرهان «زي ثري»، فلا نتيجة.';
const MAX_ERRORS = 3;
const arabic = (s) => s.replace(/\s*\[[A-Z]\d+\]/g, '').replace(/\bZ3\b/g, 'برنامج البرهان');
const say = (kind, ...texts) => ({ kind, rows: texts.map((text, i) => (i ? { cls: 'sv-note', text } : { text })) });
const digits = (s) => +s.replace(/[٠-٩]/g, (d) => '٠١٢٣٤٥٦٧٨٩'.indexOf(d));
const where = (line) => { const m = /^\s*←.*السطر\s+([0-9٠-٩]+)(?:،\s*العمود\s+([0-9٠-٩]+))?/.exec(line); return m && { line: digits(m[1]), col: digits(m[2] || '1') }; };

/** أخطاء بالبرنامج نفسه (على stderr): العنوان، ومكانه (رابط)، وشرحه */
function programErrors(stderr) {
  const rows = [];
  for (const block of stderr.split(/^(?=خطأ)/m).filter((b) => b.startsWith('خطأ [')).slice(0, MAX_ERRORS)) {
    const [title, ...rest] = block.split(/\r?\n/);
    rows.push({ cls: 'sv-bad', text: arabic(title) });
    const at = rest.map(where).find(Boolean);
    if (at) rows.push(at);
    const help = rest.map((l) => l.trim()).find((l) => l.startsWith('شرح:'));
    if (help) rows.push({ cls: 'sv-sub', text: arabic(help) });
  }
  return rows;
}

export function verifyReport(raw) {
  if (raw.launchError) return say('error', arabic(raw.launchError));
  if (raw.stopped) return say('error', 'أُلغي البرهان.');
  if (raw.timedOut) return say('error', 'توقّف البرهان بعد تجاوز دقيقة، دون نتيجة.');
  const stderr = raw.stderr || '', stdout = raw.stdout || '';
  if (raw.code === 2 && /N(AHJ|OON)_Z3/.test(stderr)) return say('error', NO_SOLVER, NO_SOLVER_HELP);
  if (stdout.includes('تعذّر تشغيل Z3')) return say('error', BROKEN_SOLVER, NO_SOLVER_HELP);
  const rows = [];
  let assumptions = false;
  for (const line of stdout.split(/\r?\n/)) {
    if (assumptions) { if (!line.trim()) assumptions = false; continue; }
    if (line.startsWith('افتراضات البرهان')) { assumptions = true; rows.push({ cls: 'sv-note', text: ASSUMED }); continue; }
    if (!line.trim()) continue;
    const at = where(line);
    if (at) { rows.push(at); continue; }
    const cls = line.startsWith('✓') ? 'sv-ok' : line.startsWith('✗') ? 'sv-bad' : line.startsWith('؟') ? 'sv-unsure' : /^\s+✓/.test(line) ? 'sv-sub' : line.startsWith('الخلاصة:') ? 'sv-total' : '';
    rows.push({ cls, text: arabic(line.trim()) });
  }
  const has = (c) => rows.some((r) => r.cls === c);
  if (has('sv-bad')) return { kind: 'failed', rows };
  if (has('sv-unsure')) return { kind: 'unknown', rows };
  if (raw.code === 0 && has('sv-ok')) return { kind: 'proved', rows };
  if (raw.code === 0 && stdout.startsWith('لا توجد دوال لها شروط تحقق')) return { kind: 'empty', rows };
  if (raw.code === 0) return { kind: 'unknown', rows };
  const errors = programErrors(stderr);
  if (errors.length) return { kind: 'error', rows: [{ text: 'يحتوي البرنامج على أخطاء منعته من الوصول إلى البرهان.' }, ...errors] };
  if (stderr.includes('cargo build')) return say('error', 'المفسّر بجوار المحرر لا يتضمن أداة البرهان.');
  return say('error', 'توقّف البرهان قبل ظهور النتيجة.');
}
