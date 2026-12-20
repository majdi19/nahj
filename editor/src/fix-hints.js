// «كيف أصلحها»: لكل تشخيص جملة قصيرة بالفصحى ومثال صحيح، من جدول بالمحرر (المحرّك ما بيتغيّر). المفتاح رمز التشخيص،
// وبعده نص الرسالة إذا الرمز الواحد إله أكثر من حالة، وإلا نص عام للرمز ثم لعائلته (حرفه الأول).
// كل الأمثلة بتنشغّل فعلًا بفحص scripts/fix-hints-test.mjs. كلمات اللغة من الجدول (W)، ما بتنكتب هون.
// وكمان «ناقص مش غلط»: التشخيص اللي سببه إنه السطر خلص قبل ما يكتمل (isIncomplete) بينعرض تلميحًا هادئًا لا خطأ أحمر.
import { W } from './generated-words.js';

const IF = W('kw.if'), ELSE = W('kw.else'), LET = W('kw.let'), CONST = W('kw.const'), SAY = W('kw.say'), AND = W('kw.and');
const FOR = W('kw.for'), FROM = W('kw.from'), TO = W('kw.to'), IN = W('kw.in'), WHILE = W('kw.while'), DEFINE = W('kw.define');
const RETURN = W('kw.return'), MATCH = W('kw.match'), CASE = W('kw.case'), REPEAT = W('kw.repeat'), TIMES = W('kw.times');
const LIST = W('kw.list'), DICT = W('kw.dict'), IS = W('ctx.is'), WITH = W('kw.with'), TYPE = W('kw.type'), HAS = W('kw.has');
const USE = W('kw.use'), BREAK = W('kw.break'), TRUE = W('kw.true'), EQUALS = W('kw.equals'), EMPTY = W('ctx.empty');
const MODIFY = W('kw.modify'), MATH = W('mod.math');

const lines = (...l) => l.join('\n');
/** حشوة النص: `{الاسم}` داخل علامتي اقتباس */
const hole = (name) => '{' + name + '}';

// ───────────── أمثلة مشتركة (برنامج كامل صغير يشتغل لحاله) ─────────────
const EX = {
  say: `${SAY} "مرحبا"`,
  math: `${SAY} (1 + 2) * 3`,
  letOne: `${LET} العمر = 15`,
  letTwo: lines(`${LET} أ = 1`, `${LET} ب = 2`),
  use: lines(`${LET} العمر = 15`, `${SAY} العمر`),
  letBoth: `${LET} أ = 1 ${AND} ب = 2`,
  join: `${SAY} "العمر" ${AND} 15`,
  ifBlock: lines(`${LET} العمر = 20`, `${IF} العمر > 18`, `    ${SAY} "راشد"`),
  ifEq: lines(`${LET} س = 3`, `${IF} س ${EQUALS} 3`, `    ${SAY} "ثلاثة"`),
  ifElse: lines(`${LET} س = 3`, `${IF} س > 5`, `    ${SAY} "كبير"`, `${ELSE} ${IF} س > 1`, `    ${SAY} "متوسط"`, ELSE, `    ${SAY} "صغير"`),
  ifOneLine: `${IF} ${TRUE} ${W('kw.then_say')} "نعم"`,
  forRange: lines(`${FOR} رقم ${FROM} 1 ${TO} 3`, `    ${SAY} رقم`),
  whileBlock: lines(`${LET} س = 1`, `${WHILE} س < 4`, `    ${SAY} س`, `    س = س + 1`),
  repeat: lines(`${REPEAT} 3 ${TIMES}`, `    ${SAY} "مرحبا"`),
  define: lines(`${DEFINE} ضعف س`, `    ${RETURN} س * 2`, `${SAY} ضعف 4`),
  defineTwo: lines(`${DEFINE} جمع أ ${WITH} ب`, `    ${RETURN} أ + ب`, `${SAY} جمع 2 ${WITH} 3`),
  match: lines(`${LET} س = 2`, `${MATCH} س`, `    ${CASE} 1`, `        ${SAY} "واحد"`, `    ${ELSE}`, `        ${SAY} "غير ذلك"`),
  type: lines(`${TYPE} طالب ${HAS} اسم ${AND} علامة`, `${LET} ط = طالب ${HAS} اسم "سامي" ${AND} علامة 70`, `${SAY} علامة ط`),
  list: lines(`${LET} ق = ${LIST} 1 ${AND} 2 ${AND} 3`, `${SAY} ق`),
  emptyList: `${LET} ق = ${LIST} ${EMPTY}`,
  dict: lines(`${LET} ق = ${DICT} "أ" ${IS} 1`, `${SAY} ق`),
  useModule: lines(`${USE} ${MATH}`, `${SAY} ${W('fn.sqrt')} 16 ${FROM} ${MATH}`),
  string: `${SAY} "مرحبا"`,
  holes: lines(`${LET} الاسم = "سامي"`, `${SAY} "أهلا ${hole('الاسم')}"`),
  path: `${LET} المسار = "C:/ملفات/أ.txt"`,
  breakInLoop: lines(`${FOR} رقم ${FROM} 1 ${TO} 5`, `    ${IF} رقم ${EQUALS} 3`, `        ${BREAK}`, `    ${SAY} رقم`),
};

// العنوان اللي ناقصه جسم → مثال من نوعه
const BY_HEADER = () => [
  [IF, EX.ifBlock], [WHILE, EX.whileBlock], [FOR, EX.forRange], [REPEAT, EX.repeat], [DEFINE, EX.define], [MODIFY, EX.define],
  [MATCH, EX.match], [CASE, EX.match], [ELSE, EX.ifElse], [TYPE, EX.type],
];
const firstWord = (text) => (text || '').trim().split(/\s+/)[0] || '';
const headerExample = (word) => (BY_HEADER().find(([w]) => w === word) || [null, null])[1];
/** مثال حسب أول كلمة بالسطر (للسطر الناقص قيمة) */
function lineExample(text) {
  const w = firstWord(text);
  if (w === SAY) return EX.join;
  if (w === LET || w === CONST) return EX.letOne;
  if (w === RETURN) return EX.define;
  return headerExample(w) || EX.letOne;
}

// ───────────── «ليكن أ و ب»: تعريف متغيرين ─────────────
const NAME = /^[\p{L}_][\p{L}\p{M}\p{N}_]*$/u;
/** أسماء سطر «ليكن س و ص» (بلا «=»)، أو null */
function namesOf(text) {
  const t = (text || '').replace(/(#|--).*$/, '').trim();
  const parts = t.split(/\s+/);
  if (parts[0] !== LET && parts[0] !== CONST) return null;
  const names = parts.slice(1).join(' ').split(new RegExp(`\\s+${AND}\\s+|\\s*،\\s*`, 'u')).map((x) => x.trim());
  return names.length >= 2 && names.length <= 4 && names.every((n) => NAME.test(n)) ? { word: parts[0], names } : null;
}
const clean = (check, src) => { try { return !!check && !check(src).some((d) => d.severity !== 'warning'); } catch { return false; } };
/** مثال بأسماء المستخدم إذا بيمرق من الفحص، وإلا بأسماء «أ» و«ب». صيغة السطر الواحد بتظهر بس إذا المحرّك الحالي بيقبلها. */
function twoNames(text, check) {
  const found = namesOf(text);
  const build = (word, names) => {
    const given = names.map((n, i) => n + ' = ' + (i + 1));
    const one = word + ' ' + given.join(' ' + AND + ' ');
    if (clean(check, one)) return { text: 'لتعريف أكثر من متغير أعط كل اسم قيمته:', example: one };
    const many = lines(...given.map((g) => word + ' ' + g));
    return { text: `لتعريف أكثر من متغير اكتب كل واحد في سطر «${word}» مستقل، وأعط كلًّا منها قيمة:`, example: many };
  };
  if (found) {
    const own = build(found.word, found.names);
    if (clean(check, own.example)) return own;
  }
  return build(LET, ['أ', 'ب']);
}

// ───────────── الجدول ─────────────
// القاعدة: [الرمز، نمط الرسالة أو null، الجملة، المثال (نص أو دالة من السطر)]. أول قاعدة مطابقة بتغلب.
const R = (code, when, text, example = '') => ({ code, when, text, example });
const RULES = [
  // ── المعجم ──
  R('L001', null, 'في السطر رمز مخفي لا يظهر. امسح السطر ثم اكتبه من جديد بيدك.', EX.string),
  R('L002', null, 'استعمل أربع مسافات في أول السطر بدل زر الجدولة.', EX.ifBlock),
  R('L003', null, 'اجعل مسافات أول السطر مساوية لمسافات سطر سابق (مضاعفات الأربعة).', EX.ifElse),
  R('L004', null, 'الاسم لا يبدأ برقم. ابدأه بحرف:', lines(`${LET} عدد1 = 5`, `${SAY} عدد1`)),
  R('L005', null, 'اكتب العدد العشري برقم قبل النقطة ورقم بعدها:', `${LET} السعر = 2.5`),
  R('L006', null, 'العدد أكبر من المسموح. اكتب عددًا أصغر:', `${LET} العدد = 1000000`),
  R('L007', null, 'أغلق النص بعلامة اقتباس " في آخره على السطر نفسه:', EX.string),
  R('L008', null, 'الشرطة \\ داخل النص لها معنى خاص. في مسارات الملفات اكتب / بدلها:', EX.path),
  R('L009', null, 'أغلق القوس { داخل النص بالقوس }:', EX.holes),
  R('L010', null, 'احذف القوس الزائد، أو أضف القوس الذي يفتحه:', EX.math),
  R('L011', null, 'اكتب كل أمر في سطر مستقل بلا فاصلة منقوطة:', lines(`${SAY} 1`, `${SAY} 2`)),
  R('L012', null, 'احذف هذا الرمز، فهو لا يُستعمل في اللغة. مثال على سطر صحيح:', EX.math),
  // ── البنية ──
  R('P001', /بعد اسم المتغير[^.]*والموجود (كلمة «و»|فاصلة)/, '', (text, check) => twoNames(text, check)),
  R('P001', /«=» بعد اسم المتغير/, 'ضع «=» بعد الاسم ثم القيمة:', EX.letOne),
  R('P001', /^كان المتوقع اسم المتغير/, `اكتب بعد «${LET}» اسمًا يبدأ بحرف، ثم «=»، ثم القيمة:`, EX.letOne),
  R('P001', /^كان المتوقع قيمة أو تعبير/, 'أكمل السطر بقيمة: عدد، أو نص بين علامتي اقتباس، أو اسم.', (text) => lineExample(text)),
  R('P001', /^كان المتوقع نهاية السطر، والموجود علامة «=»/, 'في السطر الواحد إسناد واحد. اكتب كل إسناد في سطر:', EX.letTwo),
  R('P001', /^كان المتوقع نهاية السطر/, `احذف الزائد أو انقله إلى سطر جديد. ولطباعة أكثر من شيء افصل بينها بكلمة «${AND}»:`, EX.join),
  R('P001', /اسم متغير الحلقة|بعد اسم المتغير، والموجود/, `اكتب حلقة «${FOR}» كاملة: الاسم، ثم «${FROM}» و«${TO}» أو «${IN}»:`, EX.forRange),
  R('P001', /معاملات الدالة/, `افصل بين مدخلات الدالة بحرف جر مثل «${WITH}»:`, EX.defineTwo),
  R('P001', /اسم الدالة/, `اكتب بعد «${DEFINE}» اسم الدالة ثم مدخلاتها، وتحتها سطرًا مزاحًا:`, EX.define),
  R('P001', /اسم الوحدة/, `اكتب اسم الوحدة بعد «${USE}»:`, EX.useModule),
  R('P001', /اسم النوع|بعد اسم النوع|اسم حقل/, `اكتب اسم النوع ثم «${HAS}» ثم أسماء حقوله:`, EX.type),
  R('P001', new RegExp(`«${LIST}» وحدها`), `اكتب العناصر بعد «${LIST}» مفصولة بكلمة «${AND}»:`, EX.list),
  R('P001', new RegExp(`«${DICT}» وحدها`), `اكتب بعد «${DICT}» كل مفتاح ثم «${IS}» ثم قيمته:`, EX.dict),
  R('P001', /في سطر الشرط/, 'على سطر الشرط أمر واحد بسيط، أو اكتب الأوامر تحته بمسافة:', EX.ifBlock),
  R('P001', new RegExp(`«${CASE}»`), `سطر «${CASE}» يكون مزاحًا تحت سطر «${MATCH}»:`, EX.match),
  R('P001', null, 'راجع آخر السطر: ربما ينقصه شيء أو فيه شيء زائد.', (text) => lineExample(text)),
  R('P002', null, 'احذف النقطتين، فسطر العنوان ينتهي بآخره:', EX.ifBlock),
  R('P003', /==/, 'في تعريف المتغير استعمل «=» واحدة:', EX.letOne),
  R('P003', null, `للمقارنة في الشرط اكتب «${EQUALS}» أو «==»، لا «=»:`, EX.ifEq),
  R('P004', /\[/, 'أغلق كل قوس «[» بقوس «]»:', lines(`${LET} ق = [10، 20]`, `${SAY} ق[1]`)),
  R('P004', null, 'أغلق كل قوس فتحته بقوس «)»:', EX.math),
  R('P005', null, 'احذف المسافات من أول السطر؛ لا إزاحة إلا بعد سطر عنوان:', EX.letTwo),
  R('P006', /تابع لـ«/, 'ابدأ هذا السطر بأربع مسافات (ضع المؤشر في أوله واضغط Tab):', null),
  R('P006', null, 'اكتب تحت سطر العنوان سطرًا يبدأ بأربع مسافات:', null),
  R('P007', null, `ضع «${ELSE}» بعد كتلة «${IF}» مباشرة وبمحاذاتها:`, EX.ifElse),
  R('P009', null, 'ضع قبل «=» اسم متغير، لا عددًا ولا عملية حسابية:', lines(`${LET} س = 1`, `س = 5`)),
  R('P010', null, `لا تُسلسل مقارنتين. اربط بينهما بكلمة «${AND}»:`, lines(`${LET} س = 5`, `${IF} س > 1 ${AND} س < 10`, `    ${SAY} س`)),
  R('P012', null, 'اكتب اسمًا أو عملية داخل القوسين { }:', EX.holes),
  R('P013', null, `النص بعد «${CASE}» يُكتب كما هو بلا أقواس { }:`, lines(`${LET} ر = "نعم"`, `${MATCH} ر`, `    ${CASE} "نعم"`, `        ${SAY} 1`, `    ${ELSE}`, `        ${SAY} 0`)),
  R('P014', null, 'هذه كلمة محجوزة للغة. اختر اسمًا آخر:', EX.use),
  R('P015', null, 'هذه كلمة محجوزة. اختر اسمًا آخر:', EX.use),
  R('P018', null, 'قسّم التعبير الطويل إلى أسطر، وضع كل جزء في متغير:', lines(`${LET} أ = 1 + 2`, `${LET} ب = أ * 3`, `${SAY} ب`)),
  R('P020', null, 'اكتب «+=» وأخواتها في سطر مستقل:', lines(`${LET} س = 0`, `س += 1`, `${SAY} س`)),
  R('P021', /الفاصلة/, `افصل بين العناصر بكلمة «${AND}»:`, EX.list),
  R('P021', /المعقوفة/, `لا أقواس معقوفة. اكتب «${DICT}» ثم المفاتيح والقيم:`, EX.dict),
  R('P021', /نقطة/, 'اسم الحقل يُكتب قبل اسم الشيء بلا نقطة:', EX.type),
  R('P021', null, 'احذف هذه العلامة، فهي لا تُستعمل هنا.', EX.math),
  R('P022', null, `اترك مسافة بعد كلمة «${AND}»:`, lines(`${LET} الاسم = "سامي"`, `${SAY} "أهلا" ${AND} الاسم`)),
  R('P023', null, 'الاسم المبدوء بـ«ال» قيمة وليس دالة. استدعِ الدالة باسمها ثم أعطها القيمة:', lines(`${LET} الاسم = "سامي"`, `${SAY} ${W('fn.len')} الاسم`)),
  R('P024', null, 'اكتب بالكلمة الحالية المذكورة في الرسالة، بلا أقواس ولا نقطتين:', EX.ifBlock),
  R('P025', null, `شرط الدالة يأتي في السطر الذي يلي «${DEFINE}» مباشرة:`, lines(`${DEFINE} مربع ن`, `    ${W('ctx.requires')} ن > 0`, `    ${RETURN} ن * ن`, `${SAY} مربع 4`)),
  R('P026', null, `هذه الكلمة تأتي بعد شرط «${IF}» على السطر نفسه:`, EX.ifOneLine),
  R('P027', null, `للشرط البديل اكتب «${ELSE} ${IF}»:`, EX.ifElse),
  R('P028', null, `للفرع البديل اكتب «${ELSE}»:`, EX.ifElse),
  R('P029', null, `اكتب الشرط بكلمة «${IF}»:`, EX.ifBlock),
  R('P030', null, `أكمل التعبير الشرطي بكلمة «${ELSE}» وقيمة ثانية:`, lines(`${LET} س = 7`, `${SAY} "كبير" ${IF} س > 5 ${ELSE} "صغير"`)),
  R('P031', null, `بعد «${W('ctx.then')}» اسم دالة فقط، وضع الأنبوب كله بين قوسين:`, lines(`${DEFINE} ضعف س`, `    ${RETURN} س * 2`, `${SAY} (7 ${W('ctx.then')} ضعف)`)),
  R('P032', null, 'لا تجعل تعريفين يعتمد كلٌّ منهما على الآخر:', lines(`${LET} ضلع = 5`, `${LET} مساحة = ضلع * ضلع`, `${SAY} مساحة`)),
  R('P033', null, `داخل الكتلة استعمل «${LET}»:`, lines(`${IF} ${TRUE}`, `    ${LET} س = 1`, `    ${SAY} س`)),
  R('P037', null, `استعمل «${LET}» لأن القيمة ستتغير:`, EX.use),
  R('P038', null, 'هذا الاسم مستعمل. اختر اسمًا آخر:', EX.use),
  R('P042', null, '', (text, check) => twoNames(text, check)),
  R('P043', null, 'لا تقبل هذه الصيغة أكثر من قيمة بعد «=». أعط كل اسم قيمته:', EX.letBoth),
  R('P044', null, 'اكتب كل اسم مرة واحدة، وإن قصدت المقارنة فاكتب «==»:', EX.ifEq),
  R('P040', null, 'هذه الدالة لا تعيد قيمة. اجعلها تعيد قيمة إن أردت استعمالها:', EX.define),
  // ── تنبيهات ──
  R('R001', null, `للعدّ نزولًا اكتب «${W('kw.down')}»:`, lines(`${FOR} س ${FROM} 5 ${W('kw.down')} ${TO} 1`, `    ${SAY} س`)),
  R('R002', null, 'للعدد العشري استعمل النقطة، ولعددين اترك مسافة بعد الفاصلة:', lines(`${SAY} 3.5`, `${SAY} 3، 5`)),
  R('R004', null, 'قد يكون هذا خطأ في كتابة اسم سابق. صحّحه، أو أبقه إن كان متغيرًا جديدًا:', EX.use),
  R('R005', null, 'من هذا الموضع صارت كلمة العدد اسمًا من عندك. وإن أردت أن تبقى عددًا فاختر اسمًا آخر:', lines(`${LET} خمسة_ = 100`, `${SAY} خمسة_ ${AND} خمسة`)),
  R('R003', null, 'في مسارات الملفات استعمل / بدل الشرطة \\:', EX.path),
  R('R007', null, 'احذف النقطتين، فسطر العنوان ينتهي بآخره (الأمر «نسّق» يحذفهما):', EX.ifBlock),
  R('R006', null, 'ضع أقواسًا ليبقى معنى البرنامج المكتوب لنهج 0.1:', lines(`${DEFINE} زد س ${WITH} ص`, `    ${RETURN} س + ص`, `${SAY} زد 1 ${WITH} (2 * 3)`)),
  R('S001', null, 'أرسل الطلب كله في سطر واحد.'),
  // ── أثناء التشغيل ──
  R('X000', null, 'هذا عطل في المفسّر وليس منك. بسّط البرنامج وأبلغنا عنه.'),
  R('X001', null, 'عرّف الاسم قبل استعماله، وتأكد من كتابته:', EX.use),
  R('X002', null, `تأكد من نوع القيمة: العمليات الحسابية للأعداد، وللربط مع النص استعمل «${AND}»:`, EX.join),
  R('X003', null, 'لا قسمة على صفر. افحص المقسوم عليه قبل القسمة:', lines(`${LET} ب = 4`, `${IF} ب != 0`, `    ${SAY} 8 / ب`)),
  R('X004', null, 'الناتج أكبر من المسموح. استعمل أعدادًا أصغر:', `${SAY} 10 ^ 2`),
  R('X005', null, 'مواقع القائمة تبدأ من 1 ولا تتجاوز عدد عناصرها:', lines(`${LET} ق = ${LIST} 10 ${AND} 20`, `${SAY} ${W('fn.item')} 1 ${FROM} ق`)),
  R('X006', null, 'افحص وجود المفتاح قبل قراءته:', lines(`${LET} ق = ${DICT} "أ" ${IS} 1`, `${IF} ${W('fn.contains')} ق ${W('kw.on')} "أ"`, `    ${SAY} ${W('fn.value')} "أ" ${FROM} ق`)),
  R('X007', null, `ما يتغيّر عرّفه بكلمة «${LET}» لا «${CONST}»:`, lines(`${LET} س = 1`, `س = 2`, `${SAY} س`)),
  R('X008', null, 'أعطِ الدالة من القيم بعدد مدخلاتها:', EX.defineTwo),
  R('X009', null, 'لا يُستدعى إلا اسم دالة. تأكد من الاسم:', EX.define),
  R('X010', null, 'تأكد من اسم الحقل أو الدالة كما عُرّف:', EX.type),
  R('X011', null, `أضف فرع «${ELSE}» لبقية القيم:`, EX.match),
  R('X012', null, `عالج حالة الفشل قبل أن توقف البرنامج؛ ابحث عن «${W('kw.try')}» في «الدليل».`),
  R('X013', null, 'أعطِ قيمة من النوع المطلوب في الرسالة.'),
  R('X014', null, `الدالة التي تغيّر ما تأخذه تُعرّف بكلمة «${MODIFY}»:`, lines(`${MODIFY} زد س`, `    س = س + 1`, `${LET} ن = 1`, `زد ن`, `${SAY} ن`)),
  R('X015', null, 'الدالة تستدعي نفسها بلا توقف. أضف شرطًا ينهي التكرار:', lines(`${DEFINE} عد ن`, `    ${IF} ن ${EQUALS} 0`, `        ${RETURN} 0`, `    ${RETURN} عد (ن - 1)`, `${SAY} عد 3`)),
  R('X016', null, 'البرنامج ينتظر جوابًا. شغّله من جديد واكتب الجواب حين يسأل.'),
  R('X017', null, 'تأكد من اسم الوحدة:', EX.useModule),
  R('X018', null, 'ضع بعد الشرط مقارنة نتيجتها صحيحة أو خاطئة:', EX.ifBlock),
  R('X019', new RegExp(`«${RETURN}»`), `«${RETURN}» لا تكون إلا داخل دالة:`, EX.define),
  R('X019', null, 'هذا الأمر لا يكون إلا داخل حلقة:', EX.breakInLoop),
  R('X020', null, 'تأكد من مسار الملف، وأنه نص غير فارغ:', EX.path),
  R('X021', null, 'أعطِ الدالة قيمًا تحقق شرطها.'),
  R('X022', null, 'صحّح الدالة حتى تحقق ضمانها.'),
  R('X027', null, 'استعمل قيمة تتسع في العرض المطلوب، أو عرضًا أكبر.'),
  R('X028', null, 'لا تستعمل المخزن بعد تحريره.'),
  R('P047', null, 'خذ العنصر في متغير، وعدّله، ثم أعده إلى مكانه:', lines(`${LET} ج = [[1، 2]]`, `${LET} صف = ج[1]`, `صف[1] = 30`, `ج[1] = صف`, `${SAY} ج`)),
  R('P048', null, 'العد بنهج من 1 ولا عدّ من الآخر بالسالب: الأول س[1] والآخر س[طول س]:', lines(`${LET} س = [10، 20، 30]`, `${SAY} س[1] ${AND} س[${W('fn.len')} س]`)),
  R('R008', null, 'المدى في نهج شامل الطرفين، فهذه الحلقة لا تصل إلى آخر عنصر. اكتب إلى طول س:', lines(`${LET} س = [1، 2، 3]`, `${FOR} ي ${FROM} 1 ${TO} ${W('fn.len')} س`, `    ${SAY} س[ي]`)),
  R('X029', null, 'استعمل بيانات أصغر، وتأكد أن الحلقة تنتهي:', EX.forRange),
];
// لا قاعدة للرمز: نص عام لعائلته
const FAMILY = {
  L: ['في السطر رمز أو نص غير مفهوم. قارنه بمثال صحيح:', EX.say],
  P: ['راجع ترتيب الكلمات في هذا السطر، وقارنه بأمثلة «الدليل».', ''],
  R: ['هذا تنبيه: تأكد أن البرنامج يفعل ما تقصده.', ''],
  X: ['راجع القيم المستعملة في هذا السطر أثناء التشغيل.', ''],
  T: ['هذا الجزء لا يتحوّل إلى بايثون بعد. يمكنك تشغيل البرنامج كما هو.', ''],
  A: ['راجع نوع القيمة ومكتبة الأمر المذكور في الرسالة.', ''],
};
const GENERIC = ['راجع هذا السطر، وقارنه بأمثلة «الدليل».', ''];

/** السطر خلص قبل ما يكتمل (مش غلط، ناقص) */
export function isIncomplete(d) {
  if (!d || d.severity === 'warning') return false;
  const m = d.message || '';
  if (/والموجود نهاية (السطر|الملف)\.$/.test(m)) return true;
  if (d.code === 'P006') return !/تابع لـ«/.test(m);
  if (d.code === 'P004') return /غير مغلق/.test(m);
  if (d.code === 'L007' || d.code === 'L009') return true;
  return d.code === 'P001' && /وحدها لا تكفي/.test(m);
}

/**
 * «كيف أصلحها» لتشخيص d: { text, example, ownHelp }. lineText: نص سطر التشخيص، check(src): فحص المحرّك (لصيغة بأسماء المستخدم).
 * ownHelp: شرح المحرّك بيحل محله شرحنا (أخطاء الصياغة بقاعدة خاصة). غير هيك شرح المحرّك بيضل لأنه فيه أسماء وتفاصيل.
 */
export function fixFor(d, lineText = '', check = null) {
  const code = d?.code || '';
  const rule = RULES.find((r) => r.code === code && (!r.when || r.when.test(d.message || '')));
  if (!rule) {
    const [text, example] = FAMILY[code[0]] || GENERIC;
    return { text, example, ownHelp: false };
  }
  let { text, example } = rule;
  if (typeof example === 'function') {
    const made = example(lineText, check);
    if (typeof made === 'string') example = made;
    else ({ text, example } = made);
  }
  if (example === null) { // P006: المثال حسب كلمة العنوان
    const word = (d.message.match(/«([^»]+)»/) || [])[1];
    example = headerExample(word) || EX.ifBlock;
  }
  const parse = code[0] === 'L' || code[0] === 'P';
  // أسماء المحرّك بشرحه (الكلمة الجديدة، الاسم القريب…) ما بتضيع
  return { text, example, ownHelp: parse && !['P023', 'P024', 'P040'].includes(code), dropSuggestion: rule.text === '' };
}

/** للفحص: كل جملة ومثال ممكن يظهروا من الجدول بلا سطر مستخدم */
export function allEntries(check = null) {
  const out = [];
  for (const r of RULES) {
    if (typeof r.example === 'function') {
      for (const line of ['', `${SAY} 1 +`, IF, WHILE, FOR, REPEAT, DEFINE, MATCH, `${LET} س =`, `${LET} أحمد ${AND} أسعد`]) {
        const made = r.example(line, check);
        out.push({ code: r.code, text: typeof made === 'string' ? r.text : made.text, example: typeof made === 'string' ? made : made.example });
      }
    } else if (r.example === null) for (const [, ex] of BY_HEADER()) out.push({ code: r.code, text: r.text, example: ex });
    else out.push({ code: r.code, text: r.text, example: r.example });
  }
  for (const [k, [text, example]] of Object.entries(FAMILY)) out.push({ code: k, text, example });
  return out;
}
