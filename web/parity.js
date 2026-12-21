// The browser side of web/parity.sh: runs each file through the wasm build in Node and prints the
// line for it, with the memory the module grew to. A panic ends one file, not the run.
'use strict';
const fs = require('fs');
const path = require('path');
const [pkg, ...files] = process.argv.slice(2);
const module_path = path.resolve(pkg, 'universal_save_editor.js');

function fresh() {
  delete require.cache[module_path];
  return require(module_path);
}

let app = fresh();
for (const file of files) {
  const log = console.error;
  let said = '';
  console.error = (s) => { said += s; };
  let line;
  let mb = 0;
  try {
    line = app.parity(path.basename(file), fs.readFileSync(file));
    mb = Math.round((app.__wasm || {}).memory ? app.__wasm.memory.buffer.byteLength / 1048576 : 0);
  } catch (e) {
    line = 'crash ' + (said || e.message).replace(/\s+/g, ' ');
  }
  console.error = log;
  process.stdout.write(`${line}\t${mb}\t${file}\n`);
  // A fresh module for every file: memory use is per file, and a crash leaves nothing behind.
  app = fresh();
}
