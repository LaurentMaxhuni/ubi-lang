'use strict';

const vscode = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');

let client;

exports.activate = async context => {
  const settings = vscode.workspace.getConfiguration('ubi');
  const command = settings.get('serverPath');
  const args = settings.get('serverArgs', []);
  async function runTests(single) {
    const editor = vscode.window.activeTextEditor;
    if (!editor || editor.document.languageId !== 'ubi') return;
    const doc = editor.document;
    const folder = vscode.workspace.getWorkspaceFolder(doc.uri);
    const range = doc.getWordRangeAtPosition(editor.selection.active);
    const name = range && doc.getText(range);
    if (!folder || doc.isDirty)
      return vscode.window.showWarningMessage('Open the project folder and save the test file.');
    if (single && !name?.startsWith('test_'))
      return vscode.window.showWarningMessage('Place the cursor on a test_ name.');
    const entry = require('node:path').relative(folder.uri.fsPath, doc.uri.fsPath).replaceAll('\\', '/');
    const selection = single ? ['--function', name] : [];
    const label = single ? name : entry;
    const run = new vscode.ProcessExecution(command, [...args, 'test', entry, ...selection], {
      cwd: folder.uri.fsPath
    });
    await vscode.tasks.executeTask(new vscode.Task(
      {type: 'ubi', entry, name: label}, folder, label, 'Ubi', run
    ));
  }
  context.subscriptions.push(
    vscode.commands.registerCommand('ubi.runTest', () => runTests(true)),
    vscode.commands.registerCommand('ubi.runTestFile', () => runTests(false))
  );
  client = new LanguageClient('ubi', 'Ubi', {
    command,
    args: [...args, 'lsp'],
    // The default stdio transport preserves argv. Explicit stdio adds "--stdio".
    options: { cwd: require('node:os').homedir(), shell: false }
  }, {
    documentSelector: [{ scheme: 'file', language: 'ubi' }]
  });
  await client.start();
};

exports.deactivate = () => client?.stop();
