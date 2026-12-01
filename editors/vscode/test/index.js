'use strict';
// Loads every test file when the directory itself is run, as `node --test editors/vscode/test` does on Node 22 and later.

const fs = require('fs');
const path = require('path');

if (path.resolve(process.argv[1] || '') === __dirname) {
  for (const f of fs.readdirSync(__dirname).filter((n) => n.endsWith('.test.js')).sort()) require(path.join(__dirname, f));
}
