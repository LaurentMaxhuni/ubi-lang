'use strict';

const vscode = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');

let client;

exports.activate = async () => {
  const command = vscode.workspace.getConfiguration('ubi').get('serverPath');
  client = new LanguageClient('ubi', 'Ubi', {
    command,
    args: ['lsp'],
    // The default stdio transport preserves argv. Explicit stdio adds "--stdio".
    options: { cwd: require('node:os').homedir(), shell: false }
  }, {
    documentSelector: [{ scheme: 'file', language: 'ubi' }]
  });
  await client.start();
};

exports.deactivate = () => client?.stop();
