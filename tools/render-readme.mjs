import { execFile } from 'node:child_process';
import { copyFile, mkdir, readFile, stat } from 'node:fs/promises';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { updateNotes } from './check-release.mjs';

const [toolsDirectory, option] = process.argv.slice(2);
if (!toolsDirectory) throw new Error('Supply the directory containing playwright-core.');

const require = createRequire(path.resolve(toolsDirectory, 'package.json'));
if (require('playwright-core/package.json').version !== '1.65.2') {
  throw new Error('Install playwright-core 1.65.2 to render the README images.');
}
const { firefox } = require('playwright-core');
const run = promisify(execFile);
const { stdout: oxipngVersion } = await run('oxipng', ['--version']);
if (oxipngVersion.trim() !== 'oxipng 9.1.5') {
  throw new Error('Install oxipng 9.1.5 to compress the README images.');
}
const root = fileURLToPath(new URL('..', import.meta.url));
const output = path.join(root, 'docs/images');
await mkdir(output, { recursive: true });

const changelog = await readFile(path.join(root, 'CHANGELOG.md'), 'utf8');
const [release, previous] = [...changelog.matchAll(/^## (v\d+\.\d+\.\d+) — /gm)].map((match) => match[1]);
if (!release || !previous) throw new Error('Add two release headings to render the update example.');
const strings = JSON.parse(await readFile(path.join(root, 'src-tauri/locales/en.json'), 'utf8'));
const values = { version: release.slice(1), current: previous.slice(1) };
const notes = updateNotes(changelog, release).split('\n').map((line) => line.slice(2));

const settingsPage = {
  lang: 'en',
  strings,
  page: 'about',
  portable: false,
  version: values.current,
  release_url: 'https://github.com/The-Minion-oOo/TextPier/releases/tag/' + release,
  choices: { sound: [], quiet_hours: [], text_size: [], shortcut: [], hello: [] },
  state: {
    automatic_updates: true,
    muted: [],
    paused_until: null,
    quiet_range: null,
    unread: [0, 0],
    update_status: strings.about_update_available.replace('{version}', values.version),
    update_action: strings.install,
    details: [
      [strings.about_app_version, values.current],
      [strings.about_windows_edition, 'Professional'],
      [strings.about_windows_version, '25H2'],
      [strings.about_architecture, 'x64'],
    ],
  },
};

const overviewPage = {
  ...settingsPage,
  page: 'overview',
  choices: {
    ...settingsPage.choices,
    quiet_hours: [['22-07', '22:00–07:00']],
    hello: [['hello-away-five', strings.hello_away_five]],
  },
  state: {
    ...settingsPage.state,
    previews_available: false,
    quiet_hours: '22-07',
    quiet_range: [22, 7],
    hello: 'hello-away-five',
    hello_available: true,
    hello_hint: strings.hello_settings_hint,
    start_at_login: true,
    unread: [2, 0],
    muted: [
      { tag: 'maya', title: 'Maya', ends: strings.muted_until.replace('{time}', 'Oct 17 19:00') },
      { tag: 'club', title: 'Book club', ends: strings.mute_always },
    ],
    update_status: strings.about_up_to_date,
  },
};

const previewOrigin = 'https://textpier.example';
const previewFiles = new Map([
  ['/tools/readme-preview.html', 'tools/readme-preview.html'],
  ['/site/index.html', 'site/index.html'],
  ['/site/style.css', 'site/style.css'],
  ['/site/icon.svg', 'site/icon.svg'],
  ['/site/demo.js', 'site/demo.js'],
  ['/site/theme.js', 'site/theme.js'],
  ['/src-tauri/settings/index.html', 'src-tauri/settings/index.html'],
  ['/src-tauri/settings/settings.css', 'src-tauri/settings/settings.css'],
  ['/src-tauri/settings/settings.js', 'src-tauri/settings/settings.js'],
  ['/src-tauri/settings/icon.png', 'src-tauri/icons/128x128.png'],
]);

const browser = await firefox.launch();
try {
  const context = await browser.newContext({
    viewport: { width: 1200, height: 900 },
    deviceScaleFactor: 2,
    reducedMotion: 'reduce',
  });
  // Serve local files and give the Settings page example data without using an app profile.
  await context.route(/^https?:\/\//, async (route) => {
    const url = new URL(route.request().url());
    const file = url.origin === previewOrigin && previewFiles.get(url.pathname);
    if (!file) return route.abort();
    const filename = path.join(root, file);
    if (file !== 'src-tauri/settings/index.html') return route.fulfill({ path: filename });
    const page = url.searchParams.get('page') === 'overview' ? overviewPage : settingsPage;
    const script = '<script>window.textPierSettings = ' + JSON.stringify(page).replaceAll('<', '\\u003c') + ';</script>';
    const html = await readFile(filename, 'utf8');
    return route.fulfill({ contentType: 'text/html; charset=utf-8', body: html.replace('<script ', script + '<script ') });
  });

  const site = await context.newPage();
  await site.goto(previewOrigin + '/site/index.html');
  await site.locator('[data-demo="toast"] [data-copy]').waitFor();
  await site.locator('.demo-frame').evaluateAll((frames) => {
    for (const frame of frames) frame.classList.add('demo-readme');
    for (const element of document.querySelectorAll('.duration-menu, [data-jump], [data-locked], .demo-verify-picture')) {
      element.hidden = false;
    }
    document.querySelector('[data-verify]').hidden = true;
  });
  const hero = site.locator('.hero > .desktop');
  const art = await hero.evaluate((desktop) => {
    return Object.fromEntries(['.tray-menu', '.win-bar', '.window', '.toast'].map((selector) => {
      const element = desktop.querySelector(selector).cloneNode(true);
      for (const control of element.querySelectorAll('[data-hero-live], [data-hero-mobile-menu], [hidden]')) control.remove();
      for (const img of element.querySelectorAll('img')) img.src = '../site/' + img.getAttribute('src');
      return [selector, element.outerHTML];
    }));
  });

  const preview = await context.newPage();
  // The quiet hours bar marks the current time. Match the clock in the other pictures.
  await preview.clock.setFixedTime(new Date(2026, 9, 17, 16, 12));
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

  const aboutPage = preview.frameLocator('#update iframe');
  const hasAboutWidth = await aboutPage.locator('body').evaluate(() => innerWidth === 420);
  if (!hasAboutWidth || await aboutPage.locator('#update-status').textContent() !== settingsPage.state.update_status) {
    throw new Error('The About tab did not render its example data.');
  }

  async function resizeWindow(selector) {
    const frame = preview.frameLocator(selector);
    const height = await frame.locator('body').evaluate(async (body) => {
      await document.fonts.ready;
      // Let the page take its natural height instead of scrolling inside the frame.
      document.documentElement.style.height = body.style.height = 'auto';
      // Keep the title bar shading. The corner shading makes the PNG too large.
      body.style.background = 'linear-gradient(var(--caption), transparent 90px), var(--page)';
      await Promise.all([...document.images].map((img) => img.decode()));
      return Math.ceil(body.getBoundingClientRect().height);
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
    await resizeWindow('#settings iframe');
    const aligned = await hero.evaluate((element) => {
      const rect = (selector) => element.querySelector(selector).getBoundingClientRect();
      const app = rect('.window');
      const toast = rect('.toast');
      const taskbar = rect('.taskbar');
      const menu = rect('.tray-menu');
      return Math.abs(app.top - toast.top) < 1 && toast.bottom <= menu.top &&
        Math.abs(app.bottom - menu.bottom) < 1 && menu.bottom <= taskbar.top &&
        taskbar.bottom <= element.getBoundingClientRect().bottom;
    });
    if (!aligned) throw new Error('The website hero window does not align with the tray menu and toast.');
    const heroWidth = await hero.evaluate((element) => Math.round(element.getBoundingClientRect().width * devicePixelRatio));
    await capture(hero, 'hero-' + theme, heroWidth, 250_000);
    for (const panel of ['taskbar', 'toast', 'accounts']) {
      const frame = site.locator('[data-demo="' + panel + '"] .demo-frame');
      await capture(frame, panel + '-' + theme, 1440, 150_000);
    }
    for (const panel of ['update', 'settings', 'tray']) {
      await capture(preview.locator('#' + panel), panel + '-' + theme, 1440, 150_000);
    }
  }
  if (option === '--social') {
    await capture(preview.locator('#social'), 'social-preview', 1280, 300_000);
    await copyFile(path.join(output, 'social-preview.png'), path.join(root, 'site/social-preview.png'));
  }
  if (oversized.length > 0) throw new Error(oversized.join('\n'));
} finally {
  await browser.close();
}
