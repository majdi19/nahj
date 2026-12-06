// تزاوج الأقواس والاقتباس (قطعة بتنشال، انظر قرارات/قطع.md): بتكتب «(» فبيطلع «()» والمؤشر بنص، وبتكتب «)» فوق الإغلاق فبتعدّي عليه،
// وبتكتب «"» فبيطلع «""»، وBackspace بين الزوج بيمسح الاثنين. ما بتزاوج الفاصلة العليا (').
// ما في إعداد: للشيل شيل الاستدعاء من EXTS بـmain.js (أو افتح الصفحة بـ?pairs=off).
import { Prec, EditorState } from '@codemirror/state';
import { keymap } from '@codemirror/view';
import { closeBrackets, closeBracketsKeymap } from '@codemirror/autocomplete';

const BRACKETS = ['(', '[', '{', '"'];

/** إضافات كودميرور: فاضية إذا off */
export const pairsExtension = (off = false) => (off ? [] : [
  closeBrackets(),
  EditorState.languageData.of(() => [{ closeBrackets: { brackets: BRACKETS } }]),
  Prec.high(keymap.of(closeBracketsKeymap)),
]);
