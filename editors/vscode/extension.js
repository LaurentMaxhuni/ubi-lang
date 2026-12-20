'use strict';

const vscode = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');

let client;

exports.activate = async context => {
  const settings = vscode.workspace.getConfiguration('ubi');
  const command = settings.get('serverPath');
  const args = settings.get('serverArgs', []);
  context.subscriptions.push(vscode.commands.registerCommand('ubi.runTest', async () => {
    const editor = vscode.window.activeTextEditor;
    if (!editor || editor.document.languageId !== 'ubi') return;
    const doc = editor.document;
    const folder = vscode.workspace.getWorkspaceFolder(doc.uri);
    const range = doc.getWordRangeAtPosition(editor.selection.active);
    const name = range && doc.getText(range);
    if (!folder || !name?.startsWith('test_') || doc.isDirty)
      return vscode.window.showWarningMessage('Open the project folder, save the file and place the cursor on a test_ name.');
    const entry = require('node:path').relative(folder.uri.fsPath, doc.uri.fsPath).replaceAll('\\', '/');
    const run = new vscode.ProcessExecution(command, [...args, 'test', entry, '--function', name], {
      cwd: folder.uri.fsPath
    });
    await vscode.tasks.executeTask(new vscode.Task(
      {type: 'ubi', entry, name}, folder, name, 'Ubi', run
    ));
  }));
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
