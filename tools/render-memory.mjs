import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const section = /<!-- memory-table:start -->[\s\S]*?<!-- memory-table:end -->/;
const headline = /<!-- memory-summary:start -->[\s\S]*?<!-- memory-summary:end -->/;
const comparisonRow = /^\| \*\*Memory, phone paired\*\* \|.*\|$/m;
const comparisonNote = /^<sub>The memory row .*<\/sub>$/m;

function compareVersions(left, right) {
  const parts = (version) => version.slice(1).split('.').map(Number);
  const a = parts(left);
  const b = parts(right);
  return b[0] - a[0] || b[1] - a[1] || b[2] - a[2];
}

function readings() {
  const releases = JSON.parse(readFileSync(path.join(root, 'docs/performance/memory.json'), 'utf8'));
  const records = [];
  for (const [index, release] of releases.entries()) {
    const { version, measurements } = release;
    if (!/^v\d+\.\d+\.\d+$/.test(version) || !Array.isArray(measurements) || !measurements.length ||
        (index > 0 && compareVersions(releases[index - 1].version, version) >= 0)) {
      throw new Error('Invalid, repeated or unsorted memory release ' + version);
    }
    records.push(...measurements.map((measurement) => ({ ...measurement, version })));
  }
  const seen = new Set();
  const validNumber = (value) => Number.isFinite(value) && value > 0;
  const validVersion = /^\d+\.\d+\.\d+(?:\.\d+)?$/;
  const validSample = (sample) => sample &&
    [sample.totalMB, sample.appMB, sample.processes].every(validNumber) &&
    Number.isFinite(sample.childMB) && sample.childMB >= 0;
  const validEngines = (app) => {
    const versions = app?.engineVersions ?? [app?.engineVersion];
    return Array.isArray(versions) && versions.length > 0 &&
      versions.every((version) => typeof version === 'string' && validVersion.test(version));
  };
  const validApp = (app) => validEngines(app) && validSample(app.open);
  const validWindows = (record) => /^Windows 1[01]$/.test(record.windowsVersion);
  for (const record of records) {
    const key = [record.version, record.architecture, record.source].join('/');
    if (!['x64', 'arm64'].includes(record.architecture) || seen.has(key) || 'windowsBuild' in record) {
      throw new Error('Invalid or repeated memory record for ' + key);
    }
    seen.add(key);
    if (record.source === 'my PC, phone paired') {
      if (!validWindows(record) || !validApp(record.textpier) || (record.edge && !validApp(record.edge))) {
        throw new Error('Invalid paired reading for ' + key);
      }
      if (record.sameSession) {
        const { textpier, edge } = record.sameSession;
        const range = record.textpierRangeMB;
        if (!Array.isArray(range) || range.length !== 2 || !range.every(validNumber) || range[0] > range[1] ||
            ![textpier?.totalMB, textpier?.processes, edge?.withoutExtensionsMB, edge?.withExtensionsMB,
              edge?.processes].every(validNumber) || textpier.totalMB < range[0] || textpier.totalMB > range[1] ||
            edge.withoutExtensionsMB > edge.withExtensionsMB || edge.includesSharedBackgroundProcesses !== true) {
          throw new Error('Invalid same-session comparison for ' + key);
        }
      }
      continue;
    }
    if (record.source !== 'clean install, signed out' || typeof record.runnerImage !== 'string' ||
        !/^[a-z0-9-]+$/i.test(record.runnerImage) || 'windowsVersion' in record ||
        ![record.setupMB, record.installedMB].every(validNumber)) {
      throw new Error('Invalid runner or setup values for ' + key);
    }
    for (const app of [record.textpier, record.edge]) {
      if (!validApp(app) || !validSample(app.background)) {
        throw new Error('Invalid process readings for ' + key);
      }
    }
  }
  return records.sort((a, b) => compareVersions(a.version, b.version) ||
    b.architecture.localeCompare(a.architecture));
}

function writeTable(records) {
  const rows = [
    '| Version | Architecture | Runner image | TextPier (MB) | In tray (MB) | Processes | Setup (MB) | Installed (MB) | Edge app (MB) |',
    '| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |',
  ];
  for (const row of records) {
    const { textpier, edge, version, architecture, runnerImage, setupMB, installedMB } = row;
    rows.push('| ' + [version, architecture, runnerImage, textpier.open.totalMB, textpier.background.totalMB,
      textpier.open.processes, setupMB, installedMB, edge.open.totalMB].join(' | ') + ' |');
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
  const records = all.filter((row) => row.source === 'clean install, signed out');
  const paired = all.filter((row) => row.source === 'my PC, phone paired');
  const latest = records.find((row) => row.architecture === 'x64');
  const latestPaired = paired.find((row) => row.sameSession) ?? paired[0];
  const comparison = latestPaired?.sameSession;
  const summary = [
    latest && 'On the same x64 Windows runner, ' + latest.version + ' used ' + latest.textpier.open.totalMB +
      ' MB and the Edge app used ' + latest.edge.open.totalMB + ' MB for signed-out Messages.',
    latestPaired && 'On my PC with my phone paired, ' + latestPaired.version + ' used ' +
      (comparison ? comparison.textpier.totalMB + ' MB while the Edge app used ' +
        comparison.edge.withoutExtensionsMB + ' MB without its extensions.' : latestPaired.textpier.open.totalMB + ' MB.'),
    'See the [memory measurements](docs/PERFORMANCE.md).',
  ].filter(Boolean).join(' ');
  const pairedReadings = paired.map((row) => {
    const label = '- ' + row.version + ' (' + row.architecture + ')';
    if (!row.sameSession) {
      return label + ' used ' + row.textpier.open.totalMB + ' MB in TextPier' +
        (row.edge ? ' and ' + row.edge.open.totalMB + ' MB in the Edge app.' : '.');
    }
    const { textpier, edge } = row.sameSession;
    const [minimum, maximum] = row.textpierRangeMB;
    return label + ' used ' + minimum + ' to ' + maximum + ' MB in TextPier across readings. ' +
      'With both apps showing the same account in one session, TextPier used ' + textpier.totalMB +
      ' MB (' + textpier.processes + ' processes). The Edge app used ' + edge.withoutExtensionsMB +
      ' MB excluding extension processes and ' + edge.withExtensionsMB + ' MB including them (' +
      edge.processes + ' processes total). Both Edge figures include its shared background processes.';
  });
  const table = [writeTable(records), '### My PC, phone paired',
    pairedReadings.join('\n') || 'No paired measurements yet.'].join('\n\n');
  const replaceSection = (file, marker, name, content) => {
    const before = readFileSync(path.join(root, file), 'utf8').replace(/\r\n/g, '\n');
    if (!marker.test(before)) throw new Error('Missing memory section in ' + file);
    return before.replace(marker, '<!-- ' + name + ':start -->\n\n' + content + '\n\n<!-- ' + name + ':end -->');
  };
  const readme = replaceSection('README.md', headline, 'memory-summary', summary);
  if (!comparisonRow.test(readme) || !comparisonNote.test(readme)) {
    throw new Error('Missing the memory comparison row or note in README.md');
  }
  const row = '| **Memory, phone paired** | ' + (comparison ?
    '**' + comparison.textpier.totalMB + ' MB** | ' + comparison.edge.withoutExtensionsMB + ' MB in Edge' :
    'Not measured | Not measured') + ' | Not measured |';
  const note = comparison
    ? '<a href="docs/PERFORMANCE.md">one ' + latestPaired.version +
      " session on my PC</a>, excluding Edge's extensions."
    : '<a href="docs/PERFORMANCE.md">paired readings</a> when both apps are measured in one session.';
  const caption = '<sub>The memory row uses ' + note +
    ' Windows 11 can add a copy button to some browser notifications.</sub>';
  return new Map([
    ['docs/PERFORMANCE.md', replaceSection('docs/PERFORMANCE.md', section, 'memory-table', table)],
    ['README.md', readme.replace(comparisonRow, row).replace(comparisonNote, caption)],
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
