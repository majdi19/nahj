// Tiny client: launches the lang0-lsp server (stdio) for .nahj files (and the old .noon and .l0).
const fs = require('fs');
const path = require('path');
const vscode = require('vscode');
const { LanguageClient, TransportKind } = require('vscode-languageclient/node');

let client;

function findServer(context) {
  const exe = process.platform === 'win32' ? 'lang0-lsp.exe' : 'lang0-lsp';
  const configured = vscode.workspace.getConfiguration('lang0').get('serverPath');
  const candidates = [];
  if (configured) candidates.push(configured);
  candidates.push(context.asAbsolutePath(path.join('server', exe))); // bundled in the .vsix
  for (const f of vscode.workspace.workspaceFolders || []) {
    for (const rel of [['lang0', 'target', 'release'], ['target', 'release'], ['lang0', 'target', 'debug']]) {
      candidates.push(path.join(f.uri.fsPath, ...rel, exe));
    }
  }
  return candidates.find((p) => fs.existsSync(p));
}

async function activate(context) {
  const server = findServer(context);
  if (!server) {
    vscode.window.showWarningMessage(
      'نهج: برنامج الخادم lang0-lsp غير موجود. التلوين يعمل، أما الأخطاء والإكمال فلا. حدّد المسار بالإعداد lang0.serverPath.'
    );
    return;
  }
  client = new LanguageClient(
    'lang0',
    'نهج',
    { command: server, transport: TransportKind.stdio },
    { documentSelector: [{ scheme: '*', language: 'lang0' }] }
  );
  await client.start();
}

function deactivate() {
  return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate };
