// Build icon.ico with the simpler drawing at small sizes.
// Usage: node tools/build-icon.mjs <folder with PNGs of icon.svg> <folder with PNGs of icon-small.svg>
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const [full, small] = process.argv.slice(2);
if (!full || !small) throw new Error('Supply the folders with the full and small PNGs.');

const png = (folder, size) => {
  const data = readFileSync(path.join(folder, size + 'x' + size + '.png'));
  if (data.readUInt32BE(16) !== size || data.readUInt32BE(20) !== size) {
    throw new Error('Expected a ' + size + ' px image in ' + folder + '.');
  }
  return { size, data };
};
// Tauri uses the first entry for the window, so 32 px comes first.
const images = [
  ...[32, 16, 20, 24].map((size) => png(small, size)),
  ...[48, 64, 256].map((size) => png(full, size)),
];
const header = Buffer.alloc(6 + 16 * images.length);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(images.length, 4);
let offset = header.length;
images.forEach(({ size, data }, index) => {
  const entry = 6 + 16 * index;
  header[entry] = size % 256;
  header[entry + 1] = size % 256;
  header.writeUInt16LE(1, entry + 4);
  header.writeUInt16LE(32, entry + 6);
  header.writeUInt32LE(data.length, entry + 8);
  header.writeUInt32LE(offset, entry + 12);
  offset += data.length;
});
const icons = fileURLToPath(new URL('../src-tauri/icons/', import.meta.url));
writeFileSync(path.join(icons, 'icon.ico'), Buffer.concat([header, ...images.map(({ data }) => data)]));
writeFileSync(path.join(icons, '32x32.png'), images[0].data);
