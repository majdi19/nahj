// «استخدم لوحة»: الرسم. بالمتصفح الدوال جوّا محرك النشر (lang0-publish.wasm، ميزة lawha)، وبسطر الأوامر حزمة حزم/لوحة.
import { SPELLINGS } from './generated-words.js';

export const CANVAS_LIB = 'لوحة';
const USE = new RegExp(`^[ \\t]*(?:${SPELLINGS('kw.use').join('|')})[ \\t]+${CANVAS_LIB}(?![\\p{L}\\p{N}_])`, 'mu');
/** هل بالنص سطر «استخدم لوحة»؟ */
export const usesCanvas = (src) => USE.test(String(src).replace(/[\u064B-\u0652\u0640]/g, ''));
