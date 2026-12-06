// Tiny static server for dist/ (no deps). Usage: node scripts/serve.mjs [port]
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname } from 'node:path';
import { fileURLToPath } from 'node:url';
// NAHJ_DIST: مجلد بديل (لمقارنة قبل/بعد بنسخة قديمة مبنية)
const root = process.env.NAHJ_DIST ? process.env.NAHJ_DIST.split('\\').join('/').replace(/\/?$/, '/') : fileURLToPath(new URL('../dist/', import.meta.url));
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.png': 'image/png' };
const port = Number(process.argv[2] || 5183);
const server = createServer(async (req, res) => {
  const p = decodeURIComponent(new URL(req.url, 'http://x').pathname).replace(/\/$/, '/index.html');
  try { const b = await readFile(root + p.replace(/\.\./g, '')); res.writeHead(200, { 'content-type': types[extname(p)] || 'application/octet-stream' }); res.end(b); }
  catch { res.writeHead(404); res.end('404'); }
}).listen(port, '127.0.0.1', () => console.log('http://127.0.0.1:' + server.address().port)); // port 0: المنفذ اللي أخذه
