import { readFile, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import path from 'node:path';

const [toolsDirectory] = process.argv.slice(2);
if (!toolsDirectory) throw new Error('Supply the directory containing playwright-core.');

const require = createRequire(path.resolve(toolsDirectory, 'package.json'));
if (require('playwright-core/package.json').version !== '1.65.2') {
  throw new Error('Install playwright-core 1.65.2 to render installer artwork.');
}
const { chromium } = require('playwright-core');
const artwork = new URL('../assets/installer/', import.meta.url);
const icon = await readFile(new URL('../icon.svg', artwork));
const embeddedIcon = `data:image/svg+xml;base64,${icon.toString('base64')}`;

function bitmap(width, height, rgba) {
  const stride = Math.ceil(width * 3 / 4) * 4;
  const headerSize = 54;
  const file = Buffer.alloc(headerSize + stride * height);
  file.write('BM');
  file.writeUInt32LE(file.length, 2);
  file.writeUInt32LE(headerSize, 10);
  file.writeUInt32LE(40, 14);
  file.writeInt32LE(width, 18);
  file.writeInt32LE(height, 22);
  file.writeUInt16LE(1, 26);
  file.writeUInt16LE(24, 28);
  file.writeUInt32LE(stride * height, 34);

  // BMP rows run bottom to top, with blue first and each row padded to four bytes.
  for (let row = 0; row < height; row += 1) {
    for (let column = 0; column < width; column += 1) {
      const from = (row * width + column) * 4;
      const to = headerSize + (height - 1 - row) * stride + column * 3;
      file[to] = rgba[from + 2];
      file[to + 1] = rgba[from + 1];
      file[to + 2] = rgba[from];
    }
  }
  return file;
}

const pages = [
  ['nsis-header', 150, 57],
  ['nsis-sidebar', 164, 314],
  ['wix-banner', 493, 58],
  ['wix-dialog', 493, 312],
];
const browser = await chromium.launch({ channel: 'chrome', headless: true });
try {
  const page = await browser.newPage();
  for (const [name, width, height] of pages) {
    const source = await readFile(new URL(`${name}.svg`, artwork), 'utf8');
    const svg = source.replace('href="../icon.svg"', `href="${embeddedIcon}"`);
    const imageUrl = `data:image/svg+xml;base64,${Buffer.from(svg).toString('base64')}`;
    const rgba = await page.evaluate(async ({ imageUrl, width, height }) => {
      const image = new Image();
      image.src = imageUrl;
      await image.decode();
      if (image.naturalWidth !== width || image.naturalHeight !== height) {
        throw new Error(`Expected a ${width} × ${height} source image.`);
      }
      const canvas = document.createElement('canvas');
      canvas.width = width;
      canvas.height = height;
      const context = canvas.getContext('2d', { alpha: false });
      context.fillStyle = '#fff';
      context.fillRect(0, 0, width, height);
      context.drawImage(image, 0, 0);
      return Array.from(context.getImageData(0, 0, width, height).data);
    }, { imageUrl, width, height });
    await writeFile(new URL(`${name}.bmp`, artwork), bitmap(width, height, rgba));
  }
} finally {
  await browser.close();
}
