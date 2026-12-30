import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { memoryOutputErrors } from './render-memory.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const ignoredDirs = new Set(['.git', 'node_modules', 'target']);

function* markdownFiles(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const file = path.join(dir, entry.name);
    if (entry.isDirectory() && !ignoredDirs.has(entry.name)) {
      yield* markdownFiles(file);
    } else if (entry.isFile() && /\.md$/i.test(entry.name)) {
      yield file;
    }
  }
}

function withoutFences(markdown) {
  let fence;
  return markdown.split(/\r?\n/).map((line) => {
    const content = line.replace(/^(?: {0,3}> ?)+/, '');
    const marker = content.match(/^\s*(?:(?:[-+*]|\d+[.)]) +)?(\x60{3,}|~{3,})(.*)$/);
    if (fence) {
      if (marker && marker[1][0] === fence[0] && marker[1].length >= fence.length && !marker[2].trim()) {
        fence = undefined;
      }
      return '';
    }
    if (marker) {
      fence = marker[1];
      return '';
    }
    return content;
  }).join('\n');
}

// Read a Markdown destination, including angle brackets and balanced parentheses.
function markdownDestination(text) {
  const angled = text.match(/^\s*<((?:\\.|[^<>\n])*)>/);
  if (angled) return angled[1];

  let destination = '';
  let depth = 0;
  const token = /\\[^\n]|[^\s\\]/gy;
  text = text.trimStart();
  for (let match; (match = token.exec(text));) {
    const char = match[0];
    if (char === '(') depth++;
    if (char === ')') {
      if (depth === 0) break;
      depth--;
    }
    destination += char;
  }
  return destination;
}

function* destinations(markdown) {
  const content = withoutFences(markdown)
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/(?<!\x60)(\x60+)(?!\x60)[\s\S]*?(?<!\x60)\1(?!\x60)/g, 'code');

  // Keep track of nested labels so linked images contribute both destinations.
  let openLabels = 0;
  for (const match of content.matchAll(/\\[^\n]|\[|\]\(?/g)) {
    if (match[0] === '[') {
      openLabels++;
    } else if (match[0].startsWith(']') && openLabels > 0) {
      openLabels--;
      if (match[0] === '](') yield markdownDestination(content.slice(match.index + 2));
    }
  }
  for (const match of content.matchAll(/^ {0,3}\[(?:\\.|[^\]\\])+\]:[ \t]*(?:\n[ \t]*)?([^\n]+)/gm)) {
    yield markdownDestination(match[1]);
  }

  // Parse attributes within HTML tags so prose mentioning src or href is ignored.
  const tags = /<[a-z][\w-]*(?=\s|\/?>)(?:[^<>"']|"[^"]*"|'[^']*')*>/gi;
  const attrs = /\s+([^\s"'<>/=]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>\x60]+)))?/g;
  for (const [tag] of content.matchAll(tags)) {
    for (const [, name, doubleQuoted, singleQuoted, bare] of tag.matchAll(attrs)) {
      if (/^(?:src|href)$/i.test(name)) {
        yield doubleQuoted ?? singleQuoted ?? bare ?? '';
      } else if (/^srcset$/i.test(name)) {
        const sources = doubleQuoted ?? singleQuoted ?? bare ?? '';
        for (const candidate of sources.split(',')) {
          yield candidate.trim().split(/\s+/, 1)[0];
        }
      }
    }
  }
}

function unescapeLink(destination) {
  return destination.trim().replace(/\\([^\w\s])/g, '$1');
}

function isAbsoluteUrl(link) {
  return /^(?:https?:\/\/|mailto:)/i.test(link);
}

export function relativeReleaseLinks(markdown) {
  return [...destinations(markdown)].filter((destination) => !isAbsoluteUrl(unescapeLink(destination)));
}

function linkError(destination, file, releaseNote) {
  const link = unescapeLink(destination);
  if (isAbsoluteUrl(link)) return;
  if (releaseNote) return 'use an absolute URL in release notes';
  if (link.startsWith('#')) return;

  const pathname = link.split(/[?#]/, 1)[0];
  if (!pathname) return;

  let decoded;
  try {
    decoded = decodeURIComponent(pathname);
  } catch {
    return 'invalid URL encoding';
  }

  const target = decoded.startsWith('/')
    ? path.resolve(root, '.' + decoded)
    : path.resolve(path.dirname(file), decoded);
  const relative = path.relative(root, target);
  if (relative === '..' || relative.startsWith('..' + path.sep) || path.isAbsolute(relative)) {
    return 'destination is outside the repository';
  }
  if (!existsSync(target)) return 'destination does not exist';
}

function* settingsChoiceErrors(demo, english, contents) {
  const settings = contents('src-tauri/src/settings_window.rs');
  const quiet = settings.match(/const QUIET_CHOICES:[^\n]*= \[([\s\S]*?)\];/)?.[1] ?? '';
  const quietChoices = [...quiet.matchAll(/\("[^"]+", (?:None|Some\(\((\d+), (\d+)\)\))\),/g)]
    .map(([, start, end]) => start === undefined
      ? english.off
      : start.padStart(2, '0') + ':00–' + end.padStart(2, '0') + ':00');

  const zoom = contents('src-tauri/src/zoom.rs');
  const zoomOrder = zoom.match(/const ALL:[^\n]*= \[([\s\S]*?)\];/)?.[1] ?? '';
  const zoomPercent = new Map([...zoom.matchAll(/Self::(\w+) => (\d+),/g)]
    .map(([, preset, percent]) => [preset, percent]));
  const zoomChoices = [...zoomOrder.matchAll(/Self::(\w+)/g)]
    .map(([, preset]) => zoomPercent.get(preset) + '%');

  const shortcuts = settings.match(/const SHORTCUT_CHOICES:[^\n]*= \[([\s\S]*?)\];/)?.[1] ?? '';
  const shortcutLabels = new Map([...contents('src-tauri/src/shortcut.rs')
    .matchAll(/Self::(\w+) => "([^"]+)",/g)].map(([, preset, label]) => [preset, label]));
  const localizedKeys = { Ctrl: english.key_ctrl, Shift: english.key_shift, Space: english.key_space };
  const shortcutChoices = [...shortcuts.matchAll(/HotkeyPreset::(\w+)/g)].map(([, preset]) =>
    shortcutLabels.get(preset)?.split('+').map((key) => localizedKeys[key] ?? key).join('+'));

  for (const [name, expected] of [
    ['quiet-hours', quietChoices],
    ['text-size', zoomChoices],
    ['shortcut', [english.off, ...shortcutChoices]],
  ]) {
    const select = [...demo.matchAll(/<select[^>]*data-setting="([^"]+)"[^>]*>([\s\S]*?)<\/select>/g)]
      .find(([, setting]) => setting === name)?.[2] ?? '';
    const options = [...select.matchAll(/<option\b[^>]*>([^<]*)<\/option>/g)].map(([, label]) => label.trim());
    if (expected.length < 2 || expected.join() !== options.join()) {
      yield 'The website Settings demo must use the Rust choices for ' + name + '.';
    }
  }
}

// textpier.com caches these files for hours, so each link carries a hash of the
// file and an update reaches visitors at once.
function* siteVersionErrors() {
  const site = readFileSync(path.join(root, 'site/index.html'), 'utf8');
  for (const file of ['style.css', 'theme.js', 'demo.js']) {
    const contents = readFileSync(path.join(root, 'site', file), 'utf8').replace(/\r\n/g, '\n');
    const link = file + '?v=' + createHash('sha256').update(contents).digest('hex').slice(0, 8);
    if (!site.includes('="' + link + '"')) yield 'site/index.html must link to ' + link + '.';
  }
}

function* illustrationErrors() {
  const contents = (file) => readFileSync(path.join(root, file), 'utf8');
  const english = JSON.parse(contents('src-tauri/locales/en.json'));
  const site = contents('site/index.html');
  const readme = contents('README.md');

  const demos = new Map([...site.matchAll(/<article[^>]*data-demo="(\w+)"[^>]*>([\s\S]*?)<\/article>/g)]
    .map(([, name, body]) => [name, body]));
  demos.set('hero', site.match(/data-hero-desktop>([\s\S]*?)<div class="hero-demo-tools"/)?.[1] ?? '');
  const expectedLabels = {
    hero: ['close', 'open', 'reload', 'compact', 'normal_window', 'keep_on_top',
      'pause_notifications', 'resume_notifications', 'paused_until', 'tray_unread',
      'second_account', 'settings_menu', 'check_updates', 'about', 'quit',
      'mute_one_hour', 'copy_code', 'about_copied', 'mute', 'unmute',
      'whats_new', 'update_title'],
    toast: ['mute_one_hour', 'mute_eight_hours', 'mute_tomorrow', 'mute_always',
      'mute', 'copy_code', 'about_copied', 'unmute'],
    taskbar: ['pause_hour', 'resume_notifications', 'compact', 'normal_window',
      'close', 'open', 'check_updates', 'quit'],
    settings: ['settings_title', 'tab_overview', 'tab_about', 'settings_accounts', 'about_privacy',
      'count_unread_main', 'count_unread_second', 'count_muted', 'quiet_today', 'quiet_from', 'quiet_off',
      'pause_hour', 'resume_notifications', 'pause_hint', 'second_account', 'start_at_login',
      'about_up_to_date', 'automatic_updates', 'about_disclaimer', 'settings_notifications', 'notification_sound', 'sound_windows_default',
      'sound_message', 'sound_silent', 'quiet_hours', 'off', 'previews', 'muted_conversations',
      'unmute', 'unmute_all', 'muted_none', 'settings_window', 'text_size', 'mica_title_bar',
      'hide_on_lock', 'shortcut_menu', 'settings_privacy', 'hello_title', 'hello_startup',
      'hello_away_five', 'hello_away_fifteen', 'hello_every_open', 'hello_settings_hint', 'hello_previews'],
    accounts: ['hello_unlock'],
  };
  for (const [demo, expected] of Object.entries(expectedLabels)) {
    const labels = [...(demos.get(demo) ?? '').matchAll(
      /data-label="(\w+)"(?: aria-label="([^"]+)">?|[^>]*>([^<]*)<\/)/g,
    )];
    const keys = new Set(labels.map(([, key]) => key));
    for (const key of expected) {
      if (!keys.has(key)) yield 'The website ' + demo + ' demo is missing the ' + key + ' label.';
    }
    for (const [, key, accessibleName, text] of labels) {
      if (english[key] !== (accessibleName ?? text)) {
        yield 'The website ' + demo + ' demo must use the English app label for ' + key + '.';
      }
    }
  }
  yield* settingsChoiceErrors(demos.get('settings') ?? '', english, contents);

  const heroLabel = site.match(/class="desktop" role="img" aria-label="([^"]+)"/)?.[1];
  const heroAlt = readme.match(/src="docs\/images\/hero-light\.png" alt="([^"]+)"/)?.[1];
  if (!heroLabel || heroLabel !== heroAlt) yield 'The website hero label and README hero alt text must match.';

  for (const panel of ['hero', 'taskbar', 'toast', 'settings', 'accounts', 'update', 'tray']) {
    for (const theme of ['light', 'dark']) {
      const file = 'docs/images/' + panel + '-' + theme + '.png';
      const limit = panel === 'hero' ? 250_000 : 150_000;
      if (!existsSync(path.join(root, file))) {
        yield file + ' is missing.';
        continue;
      }
      if (statSync(path.join(root, file)).size >= limit) yield file + ' must be under ' + limit + ' bytes.';
    }
  }
}

function checkDocumentation() {
  let failures = 0;
  let files = 0;
  for (const file of markdownFiles(root)) {
    files++;
    const relative = path.relative(root, file).split(path.sep).join('/');
    for (const destination of destinations(readFileSync(file, 'utf8'))) {
      const error = linkError(destination, file, relative.startsWith('docs/releases/'));
      if (error) {
        console.error(relative + ': ' + JSON.stringify(destination) + ' — ' + error);
        failures++;
      }
    }
  }
  for (const error of [...siteVersionErrors(), ...illustrationErrors(), ...memoryOutputErrors()]) {
    console.error(error);
    failures++;
  }

  if (failures) {
    process.exitCode = 1;
  } else {
    console.log('Documentation links and illustrations pass (' + files + ' Markdown files).');
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  checkDocumentation();
}
