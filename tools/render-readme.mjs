import { execFile } from 'node:child_process';
import { mkdir, readFile, stat } from 'node:fs/promises';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { promisify } from 'node:util';
import { updateNotes } from './check-release.mjs';

const [toolsDirectory, option] = process.argv.slice(2);
if (!toolsDirectory) throw new Error('Supply the directory containing playwright-core.');

const require = createRequire(path.resolve(toolsDirectory, 'package.json'));
if (require('playwright-core/package.json').version !== '1.65.2') {
  throw new Error('Install playwright-core 1.65.2 to render the README images.');
}
const { chromium, firefox } = require('playwright-core');
const run = promisify(execFile);
const { stdout: oxipngVersion } = await run('oxipng', ['--version']);
if (oxipngVersion.trim() !== 'oxipng 9.1.5') {
  throw new Error('Install oxipng 9.1.5 to compress the README images.');
}
const root = fileURLToPath(new URL('..', import.meta.url));
const projectUrl = (name) => pathToFileURL(path.join(root, name)).href;
const output = path.join(root, 'docs/images');
await mkdir(output, { recursive: true });

const changelog = await readFile(path.join(root, 'CHANGELOG.md'), 'utf8');
const [release, previous] = [...changelog.matchAll(/^## (v\d+\.\d+\.\d+) — /gm)].map((match) => match[1]);
if (!release || !previous) throw new Error('Add two release headings to render the update example.');
const strings = JSON.parse(await readFile(path.join(root, 'src-tauri/locales/en.json'), 'utf8'));
const values = { version: release.slice(1), current: previous.slice(1) };
const notes = updateNotes(changelog, release).split('\n').map((line) => line.slice(2));
const shortcut = 'Ctrl+Alt+Shift+M';

const settings = {
  lang: 'en',
  strings,
  choices: {
    sound: [['windows-default', strings.sound_windows_default]],
    quiet_hours: [['22-07', '22:00–07:00']],
    text_size: [['100', '100%']],
    shortcut: [['ctrl-alt-shift-m', shortcut]],
    hello: [['hello-away-five', strings.hello_away_five]],
  },
  state: {
    previews: false,
    previews_available: false,
    sound: 'windows-default',
    quiet_hours: '22-07',
    text_size: '100',
    mica: true,
    mica_available: true,
    hide_on_lock: true,
    shortcut: 'ctrl-alt-shift-m',
    hello: 'hello-away-five',
    hello_available: true,
    hello_hint: strings.hello_settings_hint,
    second_account: true,
    has_second_profile: true,
    start_at_login: false,
    automatic_updates: true,
    clear_main_cache: true,
    clear_second_cache: true,
    muted: [
      { tag: '0123456789abcdef', title: 'Maya', ends: strings.muted_until.replace('{time}', 'Oct 17 19:00') },
      { tag: 'fedcba9876543210', title: 'Book club (2)', ends: strings.mute_always },
    ],
  },
  portable: false,
};

const about = {
  ...strings,
  language: 'en',
  app_name: 'TextPier',
  version: values.current,
  status: strings.about_update_available.replace('{version}', values.version),
  update_action: strings.install,
  shortcut_value: shortcut,
  sound_value: strings.sound_windows_default,
  quiet_value: strings.off,
  login_value: strings.off,
  mica_value: strings.about_on,
  release_url: 'https://github.com/The-Minion-oOo/TextPier/releases/tag/' + release,
};

const previewOrigin = 'https://textpier.example';
const previewFiles = new Map([
  ['/tools/readme-preview.html', 'tools/readme-preview.html'],
  ['/site/style.css', 'site/style.css'],
  ['/site/icon.svg', 'site/icon.svg'],
  ['/src-tauri/settings/index.html', 'src-tauri/settings/index.html'],
  ['/src-tauri/settings/settings.css', 'src-tauri/settings/settings.css'],
  ['/src-tauri/settings/settings.js', 'src-tauri/settings/settings.js'],
  ['/src-tauri/about/index.html', 'src-tauri/about/index.html'],
  ['/src-tauri/about/about.css', 'src-tauri/about/about.css'],
  ['/src-tauri/about/about.js', 'src-tauri/about/about.js'],
  ['/src-tauri/about/icon.png', 'src-tauri/icons/128x128.png'],
]);

const browser = await firefox.launch();
try {
  const context = await browser.newContext({
    viewport: { width: 1200, height: 900 },
    deviceScaleFactor: 2,
    reducedMotion: 'reduce',
  });
  // Supply the same initialization data as the local windows without using an app profile.
  await context.route(/^https?:\/\//, async (route) => {
    const url = new URL(route.request().url());
    const file = url.origin === previewOrigin && previewFiles.get(url.pathname);
    if (!file) return route.abort();
    const data = {
      'src-tauri/settings/index.html': ['textPierSettings', settings],
      'src-tauri/about/index.html': ['textPierAbout', about],
    }[file];
    const filename = path.join(root, file);
    if (!data) return route.fulfill({ path: filename });
    const [global, value] = data;
    const script = '<script>window.' + global + ' = ' + JSON.stringify(value).replaceAll('<', '\\u003c') + ';</script>';
    const html = await readFile(filename, 'utf8');
    return route.fulfill({ contentType: 'text/html; charset=utf-8', body: html.replace('<script ', script + '<script ') });
  });

  const site = await context.newPage();
  await site.goto(projectUrl('site/index.html'));
  const hero = site.locator('.hero > .desktop');
  const art = await hero.evaluate((desktop) => {
    return Object.fromEntries(['.toast', '.tray-menu', '.taskbar', '.win-bar'].map((selector) => {
      const element = desktop.querySelector(selector).cloneNode(true);
      for (const img of element.querySelectorAll('img')) img.src = '../site/' + img.getAttribute('src');
      return [selector, element.outerHTML];
    }));
  });

  const preview = await context.newPage();
  await preview.goto(previewOrigin + '/tools/readme-preview.html');
  await preview.evaluate(({ art, strings, values, notes }) => {
    for (const template of document.querySelectorAll('[data-site-art]')) {
      template.outerHTML = art[template.dataset.siteArt];
    }
    for (const bar of document.querySelectorAll('[data-window-title]')) {
      bar.innerHTML = art['.win-bar'];
      const chrome = bar.firstElementChild;
      const title = chrome.querySelector('.win-title');
      const label = bar.dataset.windowTitle;
      title.lastChild.textContent = ' ' + (strings[label] ?? label);
      bar.replaceChildren(...chrome.childNodes);
    }
    const toast = document.querySelector('#toast > .toast');
    toast.querySelector('.toast-duration').after(document.querySelector('.duration-menu'));
    for (const element of document.querySelectorAll('[data-text]')) {
      element.textContent = strings[element.dataset.text].replace(/\{(\w+)\}/g, (match, name) => values[name] ?? match);
    }
    const changes = document.querySelector('#update ul');
    for (const note of notes) {
      const item = document.createElement('li');
      item.textContent = note;
      changes.append(item);
    }
  }, { art, strings, values, notes });

  const settingsPage = preview.frameLocator('#settings iframe');
  const aboutPage = preview.frameLocator('#update iframe');
  const hasSettingsViewport = await settingsPage.locator('body').evaluate(() => innerWidth === 520 && innerHeight === 640);
  const hasAboutWidth = await aboutPage.locator('body').evaluate(() => innerWidth === 420);
  const selections = await settingsPage.locator('[data-setting]').evaluateAll((fields) => {
    return Object.fromEntries(fields.map((field) => [
      field.dataset.setting,
      field.type === 'checkbox' ? field.checked : field.selectedOptions[0]?.textContent,
    ]));
  });
  if (!hasSettingsViewport || !hasAboutWidth || selections['quiet-hours'] !== '22:00–07:00' ||
      selections.hello !== strings.hello_away_five || !selections['second-account'] ||
      await settingsPage.locator('#muted-list li').count() !== 2 ||
      await aboutPage.locator('.update p').textContent() !== about.status) {
    throw new Error('The bundled Settings or About page did not render its example data.');
  }

  async function resizeWindow(selector) {
    const frame = preview.frameLocator(selector);
    const height = await frame.locator('main').evaluate(async (content) => {
      await document.fonts.ready;
      await Promise.all([...document.images].map((img) => img.decode()));
      return Math.ceil(content.getBoundingClientRect().height);
    });
    await preview.locator(selector).evaluate((iframe, height) => { iframe.height = height; }, height);
  }

  const oversized = [];
  async function capture(element, filename, width, limit) {
    const file = path.join(output, filename + '.png');
    const png = await element.screenshot({ path: file, animations: 'disabled' });
    if (png.readUInt32BE(16) !== width) throw new Error(filename + ' did not render at the expected width.');
    if (png.length >= limit) await run('oxipng', ['-o', '4', file]);
    const { size } = await stat(file);
    if (size >= limit) oversized.push(filename + ' is ' + size + ' bytes; limit is ' + limit + '.');
    console.log(filename + '.png: ' + size + ' bytes');
  }

  for (const theme of ['light', 'dark']) {
    await site.emulateMedia({ colorScheme: theme });
    await preview.emulateMedia({ colorScheme: theme });
    await resizeWindow('#update iframe');
    const aligned = await hero.evaluate((element) => {
      const rect = (selector) => element.querySelector(selector).getBoundingClientRect();
      const app = rect('.window');
      const toast = rect('.toast');
      const taskbar = rect('.taskbar');
      return Math.abs(app.top - rect('.tray-menu').top) < 1 &&
        Math.abs(app.bottom - toast.bottom) < 1 && toast.bottom <= taskbar.top &&
        taskbar.bottom <= element.getBoundingClientRect().bottom;
    });
    if (!aligned) throw new Error('The website hero window does not align with the tray menu and toast.');
    const heroWidth = await hero.evaluate((element) => Math.round(element.getBoundingClientRect().width * devicePixelRatio));
    await capture(hero, 'hero-' + theme, heroWidth, 250_000);
    for (const panel of ['taskbar', 'toast', 'settings', 'accounts', 'update', 'tray']) {
      await capture(preview.locator('#' + panel), panel + '-' + theme, 1440, 150_000);
    }
  }
  if (oversized.length > 0) throw new Error(oversized.join('\n'));
} finally {
  await browser.close();
}

if (option === '--social') {
  const chrome = await chromium.launch({ channel: 'chrome', headless: true });
  try {
    const page = await chrome.newPage({ deviceScaleFactor: 2, offline: true, colorScheme: 'dark' });
    await page.goto(projectUrl('tools/readme-preview.html'));
    await page.locator('#social').screenshot({ path: path.join(output, 'social-preview.png') });
  } finally {
    await chrome.close();
  }
}
