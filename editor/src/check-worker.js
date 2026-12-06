// عامل الفحص للملفات الكبيرة (lint-bg.js): نفس check تبعت lang0.wasm، برّا خيط الواجهة. نسخة لحاله من المحرّك،
// فما بيلمس جلسة «نهج›» ولا بيستنّى برنامج شغّال.
import { loadLang0 } from '../../web/lang0.js';

const ready = fetch('./lang0.wasm').then((r) => r.arrayBuffer()).then((b) => loadLang0(b));
self.onmessage = async (e) => {
  const { id, src } = e.data;
  try {
    const lang = await ready;
    self.postMessage({ id, diags: lang.check(src).diags });
  } catch (err) {
    self.postMessage({ id, error: String(err) });
  }
};
