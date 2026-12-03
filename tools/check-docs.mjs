import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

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

  if (failures) {
    process.exitCode = 1;
  } else {
    console.log('Documentation links pass (' + files + ' Markdown files).');
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  checkDocumentation();
}
