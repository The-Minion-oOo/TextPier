import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const section = /<!-- memory-table:start -->[\s\S]*?<!-- memory-table:end -->/;
const headline = /<!-- memory-summary:start -->[\s\S]*?<!-- memory-summary:end -->/;

function compareVersions(left, right) {
  const parts = (version) => version.slice(1).split('.').map(Number);
  const a = parts(left);
  const b = parts(right);
  return b[0] - a[0] || b[1] - a[1] || b[2] - a[2];
}

function readings() {
  const records = JSON.parse(readFileSync(path.join(root, 'docs/performance/memory.json'), 'utf8'));
  const seen = new Set();
  for (const record of records) {
    const validNumber = (value) => Number.isFinite(value) && value > 0;
    const validVersion = /^\d+\.\d+\.\d+(\.\d+)?$/;
    const key = [record.version, record.architecture ?? record.source].join('/');
    if (!/^v\d+\.\d+\.\d+$/.test(record.version) || seen.has(key)) {
      throw new Error('Invalid or repeated memory record for ' + key);
    }
    seen.add(key);
    if (record.source === 'my PC, phone paired') {
      if (!validNumber(record.textPierMB) || (record.edgeMB !== undefined && !validNumber(record.edgeMB))) {
        throw new Error('Invalid paired reading for ' + key);
      }
      continue;
    }
    const runner = { x64: 'windows-latest', arm64: 'windows-11-arm' }[record.architecture];
    if (!runner || record.runner !== runner || !/^[a-z0-9-]+$/i.test(record.runnerImage ?? '') ||
        !validVersion.test(record.runnerImageVersion ?? '') ||
        ![record.setupMB, record.installedMB, record.windowsBuild].every(validNumber)) {
      throw new Error('Invalid runner or setup values for ' + key);
    }
    for (const app of [record.textpier, record.edge]) {
      if (!validVersion.test(app.engineVersion) || !validNumber(app.launchMS)) {
        throw new Error('Invalid launch values for ' + key);
      }
      for (const sample of [app.open, app.background]) {
        if (![sample.totalMB, sample.appMB, sample.processes].every(validNumber) ||
            !Number.isFinite(sample.childMB) || sample.childMB < 0) {
          throw new Error('Invalid process readings for ' + key);
        }
      }
    }
  }
  return records.sort((a, b) => compareVersions(a.version, b.version) ||
    (a.architecture === 'x64' ? -1 : b.architecture === 'x64' ? 1 : 0));
}

function writeTable(records, paired) {
  const rows = [
    '| Version | Architecture | TextPier (MB) | In tray (MB) | Processes | Launch (s) | Setup (MB) | Edge app (MB) | My PC, phone paired (MB) |',
    '| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |',
  ];
  const versionsShown = new Set();
  for (const row of records) {
    const { textpier, edge, version, architecture, setupMB } = row;
    const own = versionsShown.has(version) ? undefined : paired.get(version);
    versionsShown.add(version);
    const actual = own ? 'TextPier ' + own.textPierMB + (own.edgeMB ? ', Edge ' + own.edgeMB : '') : '—';
    rows.push('| ' + [version, architecture, textpier.open.totalMB, textpier.background.totalMB,
      textpier.open.processes, (textpier.launchMS / 1000).toFixed(2),
      setupMB, edge.open.totalMB, actual].join(' | ') + ' |');
  }
  return rows.join('\n');
}

function chart(records) {
  const versions = [...new Set(records.map((row) => row.version))].reverse();
  const ceiling = Math.max(50, Math.ceil(Math.max(0, ...records.map((row) => row.textpier.open.totalMB)) / 50) * 50);
  const x = (version) => Math.round(65 + 486 * versions.indexOf(version) / Math.max(1, versions.length - 1));
  const y = (value) => Math.round(170 - 120 * value / ceiling);
  const labels = versions.map((version) =>
    '  <text x="' + x(version) + '" y="192" text-anchor="middle">' + version + '</text>');
  const series = ['x64', 'arm64'].flatMap((arch) => {
    const points = records.filter((row) => row.architecture === arch).reverse()
      .map((row) => [x(row.version), y(row.textpier.open.totalMB)]);
    return [
      '  <polyline class="' + arch + '" points="' + points.map((point) => point.join(',')).join(' ') + '"/>',
      ...points.map(([x, y]) => '  <circle class="' + arch + '" cx="' + x + '" cy="' + y + '" r="4"/>'),
    ];
  });
  return [
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 205" role="img" aria-labelledby="title">',
    '  <title id="title">TextPier private working set on Windows runners by release, in MB</title>',
    '  <style>',
    '    svg { --surface:#f7f5f1; --text:#183038; --line:#bbc9c9; --x64:#246e7e; --arm:#96421c; }',
    '    @media (prefers-color-scheme: dark) { svg { --surface:#121c20; --text:#edf2f4; --line:#567076; --x64:#7dd4df; --arm:#ffb588; } }',
    '    text { fill:var(--text); font:12px "Segoe UI",sans-serif; }',
    '    line { stroke:var(--line); }',
    '    polyline { fill:none; stroke-width:2; }',
    '    polyline.x64 { stroke:var(--x64); }',
    '    polyline.arm64 { stroke:var(--arm); }',
    '    circle.x64 { fill:var(--x64); }',
    '    circle.arm64 { fill:var(--arm); }',
    '  </style>',
    '  <rect width="600" height="205" rx="12" fill="var(--surface)"/>',
    '  <text x="20" y="26">Private working set (MB)</text>',
    '  <circle class="x64" cx="455" cy="22" r="4"/><text x="466" y="26">x64</text>',
    '  <circle class="arm64" cx="520" cy="22" r="4"/><text x="531" y="26">ARM64</text>',
    '  <line x1="58" x2="570" y1="50" y2="50"/><text x="21" y="54">' + ceiling + '</text>',
    '  <line x1="58" x2="570" y1="170" y2="170"/><text x="33" y="174">0</text>',
    ...labels, ...series, '</svg>', '',
  ].join('\n');
}

export function memoryOutputs() {
  const all = readings();
  const records = all.filter((row) => row.architecture);
  const paired = new Map(all.filter((row) => row.source === 'my PC, phone paired')
    .map((row) => [row.version, row]));
  const latest = records.find((row) => row.architecture === 'x64');
  const summary = latest
    ? 'On the same x64 Windows runner, ' + latest.version + ' used ' + latest.textpier.open.totalMB +
      ' MB and the Edge app used ' + latest.edge.open.totalMB +
      ' MB for signed-out Messages. See the [memory measurements](docs/PERFORMANCE.md).'
    : '[Memory measurements](docs/PERFORMANCE.md) compare TextPier with the Edge app on the same runner.';
  const replaceSection = (file, marker, name, content) => {
    const before = readFileSync(path.join(root, file), 'utf8').replace(/\r\n/g, '\n');
    if (!marker.test(before)) throw new Error('Missing memory section in ' + file);
    return before.replace(marker, '<!-- ' + name + ':start -->\n\n' + content + '\n\n<!-- ' + name + ':end -->');
  };
  return new Map([
    ['docs/PERFORMANCE.md', replaceSection('docs/PERFORMANCE.md', section, 'memory-table', writeTable(records, paired))],
    ['README.md', replaceSection('README.md', headline, 'memory-summary', summary)],
    ['docs/performance/memory.svg', chart(records)],
  ]);
}

export function* memoryOutputErrors() {
  for (const [file, expected] of memoryOutputs()) {
    if (readFileSync(path.join(root, file), 'utf8').replace(/\r\n/g, '\n') !== expected) {
      yield 'Run node tools/render-memory.mjs to refresh ' + file + '.';
    }
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  for (const [file, contents] of memoryOutputs()) writeFileSync(path.join(root, file), contents);
}
