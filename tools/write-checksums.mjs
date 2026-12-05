import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const checksumFile = 'SHA256SUMS.txt';
const [directory] = process.argv.slice(2);
if (!directory) throw new Error('Supply the directory with the release assets.');

const assets = readdirSync(directory, { withFileTypes: true })
  .filter((entry) => entry.isFile() && entry.name !== checksumFile)
  .map((entry) => entry.name)
  .sort();
if (!assets.length) throw new Error('No release assets to hash.');

const hashes = assets.map((name) => {
  const digest = createHash('sha256').update(readFileSync(join(directory, name))).digest('hex');
  return digest + '  ' + name;
});
writeFileSync(join(directory, checksumFile), hashes.join('\n') + '\n', 'utf8');
