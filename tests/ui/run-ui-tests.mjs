// Runs every tests/ui test file and the tests/ui/native suite, one node --test process
// per file, and exits non zero when any file fails. LEKO_PILL_BIN picks the pill binary.
import { spawnSync } from 'node:child_process';
import { readdirSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const isTest = (name) => name.endsWith('.mjs') && !['run-ui-tests.mjs', 'pill-probe.mjs', 'built-program.mjs'].includes(name);
// A link to another test file is skipped, so no suite runs twice.
const walk = (dir) => readdirSync(dir, { withFileTypes: true }).filter((entry) => !entry.isSymbolicLink()).flatMap((entry) => (
  entry.isDirectory() ? walk(join(dir, entry.name)) : isTest(entry.name) ? [join(dir, entry.name)] : []
));
const files = walk(HERE).sort();

const failed = [];
for (const file of files) {
  const started = Date.now();
  const result = spawnSync(process.execPath, ['--test', '--test-reporter=tap', file], { encoding: 'utf8', timeout: 600_000 });
  const name = relative(join(HERE, '..', '..'), file);
  const seconds = ((Date.now() - started) / 1000).toFixed(1);
  if (result.status === 0) {
    console.log(`ok   ${name} (${seconds} s)`);
    // Name each passing test, so a check can see exactly which tests ran.
    for (const line of (result.stdout || '').split('\n')) {
      const match = line.match(/^\s*ok \d+ - (.+)$/);
      if (match) console.log(`     ok: ${match[1]}`);
    }
  } else {
    failed.push(name);
    console.log(`FAIL ${name} (${seconds} s)\n${(result.stdout || '') + (result.stderr || '')}`);
  }
}
console.log(`${files.length - failed.length} of ${files.length} ui test files passed`);
process.exit(failed.length ? 1 : 0);
