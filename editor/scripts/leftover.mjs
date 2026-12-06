// عمليات lang0.exe اللي بتخص هاد التشغيل بس: أحفاد العملية المفحوصة، أو اللي ملفها التنفيذي من مجلدها
// (بيلقط اليتيمة اللي مات أبوها). عمليات lang0 تبعت جلسات تانية من مجلدات تانية ما بتنحسب.
import { spawnSync } from 'node:child_process';
import { dirname, resolve } from 'node:path';

const PS = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; ConvertTo-Json -Compress @(Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,ExecutablePath)";
const norm = (p) => resolve(p).toLowerCase();

export function leftover(rootPid, exe, name = 'lang0.exe') {
  const r = spawnSync('powershell', ['-NoProfile', '-Command', PS], { windowsHide: true, encoding: 'utf8', maxBuffer: 32 << 20, timeout: 30000 });
  const all = JSON.parse(r.stdout); // فشل الاستعلام بيرمي، وما بينحسب «ولا عملية»
  const mine = new Set([rootPid]);
  for (let grew = true; grew;) {
    grew = false;
    for (const p of all) if (!mine.has(p.ProcessId) && mine.has(p.ParentProcessId)) { mine.add(p.ProcessId); grew = true; }
  }
  const dir = norm(dirname(exe));
  return all.filter((p) => p.Name.toLowerCase() === name && (mine.has(p.ProcessId) || (p.ExecutablePath && norm(dirname(p.ExecutablePath)) === dir))).map((p) => p.ProcessId);
}
