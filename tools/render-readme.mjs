import { mkdir, stat } from 'node:fs/promises';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const [toolsDirectory] = process.argv.slice(2);
if (!toolsDirectory) throw new Error('Supply the directory containing playwright-core.');

const require = createRequire(path.resolve(toolsDirectory, 'package.json'));
if (require('playwright-core/package.json').version !== '1.65.2') {
  throw new Error('Install playwright-core 1.65.2 to render the README images.');
}
const { chromium } = require('playwright-core');
const root = fileURLToPath(new URL('..', import.meta.url));
const output = path.join(root, 'docs/images');
await mkdir(output, { recursive: true });

const browser = await chromium.launch({ channel: 'chrome', headless: true });
try {
  const page = await browser.newPage({
    viewport: { width: 1340, height: 900 },
    deviceScaleFactor: 2,
    offline: true,
  });
  await page.goto(pathToFileURL(path.join(root, 'site/index.html')).href);
  const illustrations = await page.evaluate(() => {
    const art = {};
    for (const name of ['stage', 'desktop', 'toast']) {
      const original = document.querySelector('.' + name);
      const clone = original.cloneNode(true);
      for (const image of clone.querySelectorAll('img')) image.src = '../site/icon.svg';
      art[name] = clone.outerHTML;
    }
    return art;
  });
  await page.goto(pathToFileURL(path.join(root, 'tools/readme-preview.html')).href);
  await page.evaluate(({ stage, desktop, toast }) => {
    const hero = document.querySelector('#hero');
    hero.innerHTML = desktop;
    hero.firstElementChild.insertAdjacentHTML('afterbegin', stage);
    const [open, reload] = hero.querySelectorAll('.tray-menu > span');
    open.textContent = 'Open TextPier';
    reload.textContent = 'Reload';
    document.querySelector('#toast').innerHTML = toast;
  }, illustrations);
  await page.evaluate(async () => {
    await document.fonts.ready;
    await Promise.all([...document.images].map((image) => image.decode()));
  });

  async function capture(selector, filename) {
    const file = path.join(output, filename + '.png');
    await page.locator(selector).screenshot({ path: file, animations: 'disabled' });
    if ((await stat(file)).size >= 300_000) throw new Error(filename + ' exceeds 300 KB.');
  }

  for (const theme of ['light', 'dark']) {
    await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' });
    for (const panel of ['hero', 'tray', 'update', 'about', 'toast']) {
      await capture('#' + panel, panel + '-' + theme);
    }
  }
  await page.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' });
  await capture('#social', 'social-preview');
} finally {
  await browser.close();
}
