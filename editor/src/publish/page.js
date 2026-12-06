// «انشر»: قالب الصفحة الواحدة. كل إشي جوّا الملف (بلا fetch ولا سكربت من ملف)، حتى تشتغل بنقرتين (file://) وعلى أي استضافة.
// الهروب: بيانات البرنامج JSON وكل «<» فيها < (فـ</script> و<!-- بالكود ما بيقطعوا الصفحة، والنص بيرجع بايت ببايت)،
// وكود المشغّل والعامل «</script» فيه بيصير «<\/script».
const html = (s) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const json = (v) => JSON.stringify(v).replace(/</g, '\\u003c');
const script = (s) => s.replace(/<\/(script)/gi, '<\\/$1').replace(/<!--/g, '<\\!--');

/** data: { name, src, modules: [{ name, text, file }] }. wasm: base64 لـlang0 مضغوطًا gzip. */
export function buildPage({ title, project, data, css, player, worker, wasm }) {
  return `<!doctype html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark">
<meta name="generator" content="nahj">
<meta name="nahj-project" content="${html(project)}">
<title>${html(title)}</title>
<style>
${css}</style>
</head>
<body>
<header>
<h1 id="title" dir="auto">${html(title)}</h1>
<button id="again" type="button" disabled>شغّل من جديد</button>
<button id="halt" type="button" hidden>أوقف البرنامج</button>
</header>
<main>
<div id="out" role="log" aria-live="polite" aria-label="ناتج البرنامج"></div>
<form id="ask" autocomplete="off" hidden>
<input id="answer" type="text" dir="auto" enterkeyhint="send" autocapitalize="off" spellcheck="false" aria-label="جوابك" placeholder="اكتب جوابك">
<button type="submit">أرسل</button>
</form>
<div id="errors"></div>
<p id="status" role="status">لحظة، جارٍ تجهيز البرنامج…</p>
<noscript><p>تحتاج هذه الصفحة إلى جافاسكربت لتشغيل البرنامج.</p></noscript>
</main>
<footer>كُتب بلغة نهج</footer>
<script type="application/json" id="nahj-data">${json(data)}</script>
<script type="application/octet-stream" id="nahj-wasm">${wasm}</script>
<script type="text/plain" id="nahj-worker">${script(worker)}</script>
<script>
${script(player)}</script>
</body>
</html>
`;
}
