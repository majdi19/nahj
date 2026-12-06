#!/bin/sh
# كل الحزم الموجودة بالتتابع (متصفح واحد بكل مرة): sh scripts/run-suites.sh [أسماء]. الناتج الكامل بملف لكل حزمة بـ$OUT (الافتراضي /tmp).
# يطلب خادم الاختبارات ومتصفح Chrome منافذ حرة من نظام التشغيل لتفادي تعارض الاختبارات المتزامنة.
# PORT_SHIFT القديم ما إله لزوم: لو حدا مرّره بيتجاهل.
cd "$(dirname "$0")/.."
OUT=${OUT:-/tmp}
for s in ${@:-verify beginner-e2e e2e console-e2e stop-ask-e2e hover-division-e2e lessons-e2e learn-e2e form-e2e workspace-e2e loss-e2e live-colour-test lint-bg-test typing-e2e bidi-e2e linedir-e2e caret-e2e caret-bidi-e2e complete-match-test complete-e2e align-e2e game-e2e input-e2e nuqta-e2e learner-e2e live-values-test live-values-e2e debug-test debug-e2e publish-e2e showcase-e2e prove-e2e phone-e2e panel-e2e fix-hints-test gentle-errors-e2e colour-find-test colour-picker-e2e}; do
  timeout 600 node scripts/$s.mjs > "$OUT/suite-$s.log" 2>&1
  echo "$s exit=$? $(grep -c '^PASS' "$OUT/suite-$s.log") pass, $(grep -c '^FAIL' "$OUT/suite-$s.log") fail" >> "$OUT/suites-summary.log"
done
echo ALLDONE >> "$OUT/suites-summary.log"
