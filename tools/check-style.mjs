// Flags filler wording and other phrases the writing style rules out, in every
// Markdown file Git tracks. The style is described in CONTRIBUTING.md under
// "Writing style". Code blocks and inline code are skipped.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));

const banned = [
  /\bseamless(?:ly)?\b/i,
  /\brobust\b/i,
  /\bleverag(?:e|es|ed|ing)\b/i,
  /\bdelv(?:e|es|ing)\b/i,
  /\bcomprehensive\b/i,
  /\bcutting[- ]edge\b/i,
  /\beffortless(?:ly)?\b/i,
  /\belevat(?:e|es|ing)\b/i,
  /\bempower(?:s|ing)?\b/i,
  /\bunlock(?:s|ing)?\b/i,
  /\bstreamlin(?:e|es|ed|ing)\b/i,
  /\bsupercharg(?:e|es|ed|ing)\b/i,
  /\bgame[- ]changer\b/i,
  /\bharness(?:es|ing)?\b/i,
  /\bnavigate the\b/i,
  /\bin today'?’?s\b/i,
  /\bit'?’?s (?:important|worth) (?:to note|noting)\b/i,
  /\bin conclusion\b/i,
  /\brest assured\b/i,
  /\bwhether you'?’?re\b/i,
  /\blook no further\b/i,
  /\bdive into\b/i,
  /\ba testament to\b/i,
  /\bnot just\b[^.]{0,60}\bbut\b/i,
  /\b(?:we|our team|the developers)\b(?![-'’])/i,
  /!(?=\s|$)/,
  // Process voice instead of the maintainer's own: "was verified", "remain pending".
  /\b(?:was|were|has been|have been|is being) (?:verified|reviewed|tested|checked|validated|confirmed|exercised)\b/i,
  /\b(?:remains?|are|is) pending\b/i,
  /^#+\s*(?:overview|introduction)\s*$/i,
];

function markdownFiles() {
  const out = execFileSync('git', ['ls-files', '-z', '--', '*.md'], { cwd: root, encoding: 'utf8' });
  return out.split('\u0000').filter(Boolean).map((file) => path.join(root, file));
}

function prose(markdown) {
  let inFence = false;
  return markdown.replace(/^\uFEFF/, '').split(/\r?\n/).map((line) => {
    if (/^\s*(?:`{3,}|~{3,})/.test(line)) {
      inFence = !inFence;
      return '';
    }
    if (inFence) return '';
    return line
      .replace(/`[^`]*`/g, 'code')
      .replace(/<!--.*?-->/g, '')
      .replace(/!\[/g, '[')          // image syntax is not an exclamation mark
      .replace(/\]\([^)]*\)/g, ']')  // link targets are not prose
      .replace(/<[^>]+>/g, ' ');     // HTML tags and attributes are not prose
  });
}

let failures = 0;
for (const file of markdownFiles()) {
  const relative = path.relative(root, file).split(path.sep).join('/');
  prose(readFileSync(file, 'utf8')).forEach((line, index) => {
    for (const rule of banned) {
      const match = line.match(rule);
      if (match) {
        console.error(`${relative}:${index + 1}: "${match[0].trim() || match[0]}" (see CONTRIBUTING.md, Writing style)`);
        failures++;
      }
    }
  });
}

if (failures) process.exitCode = 1;
else console.log('Style check passes.');
