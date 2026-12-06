import { mkdir, readFile, stat } from 'node:fs/promises';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { updateNotes } from './check-release.mjs';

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
const changelog = await readFile(path.join(root, 'CHANGELOG.md'), 'utf8');
const [release, previous] = [...changelog.matchAll(/^## (v\d+\.\d+\.\d+) — /gm)].map((match) => match[1]);
if (!release || !previous) throw new Error('Add two release headings to render the update example.');
const strings = JSON.parse(await readFile(path.join(root, 'src-tauri/locales/en.json'), 'utf8'));
const values = { version: release.slice(1), current: previous.slice(1), shortcut: 'Ctrl+Alt+Shift+M' };
const notes = updateNotes(changelog, release).split('\n').map((line) => line.slice(2));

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
    for (const name of ['desktop', 'toast']) {
      const original = document.querySelector('.' + name);
      const clone = original.cloneNode(true);
      for (const image of clone.querySelectorAll('img')) image.src = '../site/icon.svg';
      art[name] = clone.outerHTML;
    }
    return art;
  });
  await page.goto(pathToFileURL(path.join(root, 'tools/readme-preview.html')).href);
  await page.evaluate(({ art: { desktop, toast }, strings, values, notes }) => {
    const hero = document.querySelector('#hero');
    hero.innerHTML = desktop;
    document.querySelector('#tray').append(hero.querySelector('.tray-menu').cloneNode(true));
    document.querySelector('#toast').innerHTML = toast;

    const text = (key) => strings[key].replace(/\{(\w+)\}/g, (match, name) => values[name] ?? match);
    function appendText(container, tag, content) {
      const element = document.createElement(tag);
      element.textContent = content;
      container.append(element);
    }
    for (const element of document.querySelectorAll('[data-text]')) {
      element.textContent = text(element.dataset.text);
    }
    const about = document.querySelector('[data-paragraphs]');
    for (const paragraph of text(about.dataset.paragraphs).split('\n\n')) appendText(about, 'p', paragraph);
    const changes = document.querySelector('#update ul');
    for (const note of notes) appendText(changes, 'li', note);
  }, { art: illustrations, strings, values, notes });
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
    const aligned = await page.locator('#hero').evaluate((hero) => {
      const appWindow = hero.querySelector('.window').getBoundingClientRect();
      const tray = hero.querySelector('.tray-menu').getBoundingClientRect();
      const toast = hero.querySelector('.toast').getBoundingClientRect();
      const taskbar = hero.querySelector('.taskbar').getBoundingClientRect();
      const desktop = hero.querySelector('.desktop').getBoundingClientRect();
      return Math.abs(appWindow.top - tray.top) < 1 && Math.abs(appWindow.bottom - toast.bottom) < 1 &&
        toast.bottom <= taskbar.top && taskbar.bottom <= desktop.bottom;
    });
    if (!aligned) throw new Error('The hero window does not align with the tray menu and toast.');
    for (const panel of ['hero', 'tray', 'update', 'about', 'toast']) {
      await capture('#' + panel, panel + '-' + theme);
    }
  }
  await page.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' });
  await capture('#social', 'social-preview');
} finally {
  await browser.close();
}
