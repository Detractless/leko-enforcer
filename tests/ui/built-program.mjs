// Finds a built Leko program for the off-screen tests, so they also run in a work copy that
// has no finished release build.
import { existsSync, statSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');

/**
 * The path of the program `name`: the one `envName` gives, else the release build when it
 * exists, else the newer of the two test builds. With no build at all it is the release path,
 * so a test fails with its own "must build" line.
 */
export function builtProgram(name, envName, root = ROOT, env = process.env) {
  if (env[envName]) return env[envName];
  const release = resolve(root, 'target/release', name);
  if (existsSync(release)) return release;
  const testBuilds = ['target/ladder/debug', 'target/ladder/release']
    .map((dir) => resolve(root, dir, name))
    .filter((path) => existsSync(path))
    .sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs);
  return testBuilds[0] || release;
}
