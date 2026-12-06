// «صياغة»: زر واحد بيبدّل البرنامج بين الصياغة المختصرة والمسرودة. المنطق هون صافي (بلا واجهة) عشان ينفحص بنود.
// fmt(src, style) -> { ok, text, diags }، من وحدة الأدوات (lang0-tools.wasm).

/** يحدد الاتجاه: لو النص أصلًا مسرود (التنسيق المسرود ما بيغيّره) يروح مختصر، وغير هيك يروح مسرود. */
export function toggleForm(fmt, src) {
  const prose = fmt(src, 'prose');
  if (!prose.ok) return refuse(prose);
  const to = prose.text === src.replace(/\r\n?/g, '\n') ? 'short' : 'prose';
  const r = to === 'short' ? fmt(src, 'short') : prose;
  return r.ok ? { ok: true, to, text: r.text } : refuse(r);
}

function refuse(r) {
  const d = (r.diags || [])[0];
  const where = d && d.line ? ' (السطر ' + d.line + ')' : '';
  return { ok: false, refusal: 'تعذّر تبديل الصياغة لوجود خطأ في الكود' + where + '. أصلحه أولًا ثم حاول مجددًا.' };
}
