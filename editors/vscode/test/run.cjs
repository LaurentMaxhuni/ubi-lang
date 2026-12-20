const vscode = require('vscode');
const assert = require('node:assert/strict');

// Extension Development Host fixture. The workspace contains two exported
// tests, test_pass and test_fail, on separate lines.
exports.run = async () => {
  const file = vscode.Uri.joinPath(vscode.workspace.workspaceFolders[0].uri, 'tests/main.ubi');
  const doc = await vscode.workspace.openTextDocument(file);
  const editor = await vscode.window.showTextDocument(doc);
  assert.equal(doc.languageId, 'ubi');
  await vscode.extensions.getExtension('ubi-lang.ubi-lang').activate();
  for (const [line, name, expected] of [[0, 'test_pass', 0], [1, 'test_fail', 1], [0, 'tests/main.ubi', 1]]) {
    const single = name.startsWith('test_');
    const pos = new vscode.Position(line, single ? doc.lineAt(line).text.indexOf(name) + 2 : 0);
    editor.selection = new vscode.Selection(pos, pos);
    let listener, timer;
    try {
      const finished = new Promise((resolve, reject) => {
        timer = setTimeout(() => reject(Error('Timed out waiting for ' + name)), 30000);
        listener = vscode.tasks.onDidEndTaskProcess(event => {
          if (event.execution.task.name === name) resolve(event.exitCode);
        });
      });
      await vscode.commands.executeCommand(single ? 'ubi.runTest' : 'ubi.runTestFile');
      assert.equal(await finished, expected, name);
      console.log('Ubi task verified', name, expected);
    } finally {
      listener.dispose();
      clearTimeout(timer);
    }
  }
};
