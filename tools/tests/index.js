const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const { createHash, generateKeyPairSync, sign } = require('node:crypto');
const { mkdtempSync, readFileSync, rmdirSync, unlinkSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { before, test } = require('node:test');
const { runInNewContext } = require('node:vm');

let checkRelease;
let latestPublishedVersion;
let updateNotes;
let updateManifest;
let scoopManifest;
let verifyUpdaterSignature;
const updaterConfig = {
  pubkey: 'sample-public-key',
  requireSignedVersion: true,
  endpoints: ['https://github.com/The-Minion-oOo/TextPier/releases/latest/download/latest.json'],
};

before(async () => {
  ({ checkRelease, latestPublishedVersion, updateNotes, updateManifest, scoopManifest, verifyUpdaterSignature } = await import('../check-release.mjs'));
});

function check(overrides = {}) {
  return checkRelease({
    manifest: '[package]\r\nname = "textpier"\r\nversion = "0.1.0"\r\n',
    config: { plugins: { updater: updaterConfig } },
    changelog: '## Next release\r\n\r\n## v0.1.0 — 2026-12-03\r\n\r\n- Open Messages.',
    readNotes(relative) {
      assert.equal(relative, 'docs/releases/v0.1.0.md');
      return '[Downloads](https://github.com/The-Minion-oOo/TextPier/releases/latest)';
    },
    ...overrides,
  });
}

test('inherits the Cargo version when the Tauri override is absent', () => {
  assert.equal(check(), '0.1.0');
  assert.equal(check({
    config: { version: '0.1.0', plugins: { updater: updaterConfig } },
    tag: 'v0.1.0',
  }), '0.1.0');
});

test('publishes a separate setup URL and signature for each Windows architecture', () => {
  const tag = 'v0.4.0';
  const changelog = '## v0.4.0 — 2026-12-06\n\n- Add ARM64 installers.';
  const publishedAt = '2026-12-06T12:00:00.000Z';
  const signatures = {
    'TextPier_0.4.0_x64-setup.exe': 'sample-x64-signature\n',
    'TextPier_0.4.0_arm64-setup.exe': 'sample-arm64-signature\n',
  };
  const releases = 'https://github.com/The-Minion-oOo/TextPier/releases/download/v0.4.0/';
  assert.deepEqual(updateManifest(tag, changelog, (setup) => signatures[setup], publishedAt), {
    version: '0.4.0',
    notes: '• Add ARM64 installers.',
    pub_date: publishedAt,
    platforms: {
      'windows-x86_64': {
        signature: signatures['TextPier_0.4.0_x64-setup.exe'],
        url: releases + 'TextPier_0.4.0_x64-setup.exe',
      },
      'windows-aarch64': {
        signature: signatures['TextPier_0.4.0_arm64-setup.exe'],
        url: releases + 'TextPier_0.4.0_arm64-setup.exe',
      },
    },
  });
  for (const missing of Object.keys(signatures)) {
    assert.throws(
      () => updateManifest(tag, changelog, (setup) => setup === missing ? undefined : signatures[setup], publishedAt),
      /The updater signature is missing/,
    );
  }
});

test('accepts only a signature for this setup, version and key', () => {
  const signer = () => {
    const { publicKey, privateKey } = generateKeyPairSync('ed25519');
    const id = Buffer.from('12345678');
    const raw = publicKey.export({ format: 'der', type: 'spki' }).subarray(-32);
    const encode = (lines) => Buffer.from(lines.join('\n') + '\n').toString('base64');
    return {
      key: encode(['untrusted comment: sample', Buffer.concat([Buffer.from('Ed'), id, raw]).toString('base64')]),
      sign(setup, comment) {
        const signature = sign(null, createHash('blake2b512').update(setup).digest(), privateKey);
        const global = sign(null, Buffer.concat([signature, Buffer.from(comment)]), privateKey);
        return encode([
          'untrusted comment: sample',
          Buffer.concat([Buffer.from('ED'), id, signature]).toString('base64'),
          'trusted comment: ' + comment,
          global.toString('base64'),
        ]);
      },
    };
  };
  const { key, sign: signSetup } = signer();
  const setup = Buffer.from('sample setup');
  const comment = 'timestamp:1\tfile:sample\tversion:0.4.0';
  const signature = signSetup(setup, comment);
  assert.equal(verifyUpdaterSignature(setup, signature, key, '0.4.0'), true);
  assert.equal(verifyUpdaterSignature(setup, signature, key, '0.4.1'), false);
  assert.equal(verifyUpdaterSignature(Buffer.from('other setup'), signature, key, '0.4.0'), false);
  assert.equal(verifyUpdaterSignature(setup, signature, signer().key, '0.4.0'), false);
  const edited = Buffer.from(signature, 'base64').toString().replace('version:0.4.0', 'version:0.4.1');
  assert.equal(verifyUpdaterSignature(setup, Buffer.from(edited).toString('base64'), key, '0.4.1'), false);
  assert.equal(verifyUpdaterSignature(setup, 'sample-signature', key, '0.4.0'), false);
});

test('keeps the updater key in a job without repository access', () => {
  const workflow = readFileSync(join(__dirname, '../../.github/workflows/release.yml'), 'utf8').replaceAll('\r\n', '\n');
  const jobs = Object.fromEntries(workflow.slice(workflow.indexOf('\njobs:\n')).split(/\n(?=  [a-z]+:\n)/).slice(1)
    .map((job) => [job.trim().split(':')[0], job]));
  assert.deepEqual(Object.keys(jobs), ['build', 'sign', 'release']);
  for (const [name, job] of Object.entries(jobs)) {
    assert.equal(job.includes('secrets.TAURI_SIGNING_PRIVATE_KEY'), name === 'sign');
  }
  assert.match(jobs.sign, /^    permissions: \{\}$/m);
});

test('builds a Scoop manifest for both published portable ZIPs', () => {
  const version = '0.4.0';
  const hashes = {
    'TextPier_0.4.0_x64_portable.zip': 'a'.repeat(64),
    'TextPier_0.4.0_arm64_portable.zip': 'b'.repeat(64),
  };
  const manifest = scoopManifest(version, (name) => hashes[name]);
  const root = 'https://github.com/The-Minion-oOo/TextPier/releases/download/';
  assert.deepEqual(manifest.architecture, {
    '64bit': { url: root + 'v0.4.0/TextPier_0.4.0_x64_portable.zip', hash: hashes['TextPier_0.4.0_x64_portable.zip'] },
    arm64: { url: root + 'v0.4.0/TextPier_0.4.0_arm64_portable.zip', hash: hashes['TextPier_0.4.0_arm64_portable.zip'] },
  });
  assert.equal(manifest.persist, 'data');
  assert.equal(manifest.checkver, 'github');
  assert.equal(manifest.autoupdate.architecture.arm64.url, root + 'v$version/TextPier_$version_arm64_portable.zip');
  assert.equal(manifest.autoupdate.hash.url, root + 'v$version/SHA256SUMS.txt');
  assert.throws(() => scoopManifest(version, () => undefined), /verified hash is missing/);

  const readScoop = () => JSON.stringify(manifest);
  assert.equal(check({ readScoop, publishedVersion: version }), '0.1.0');
  assert.throws(() => check({ readScoop, publishedVersion: '0.3.5' }), /latest published TextPier version/);
  delete manifest.architecture.arm64;
  assert.throws(() => check({ readScoop, publishedVersion: version }), /published arm64 ZIP and SHA-256/);
});

test('requires the published x64 setup in every website download link', () => {
  const link = (version, name = 'x64-setup.exe') => '<a href="https://github.com/The-Minion-oOo/TextPier/releases/download/v' +
    version + '/TextPier_' + version + '_' + name + '">Download</a>';
  const site = (...links) => check({ publishedVersion: '0.0.9', readSite: () => links.join('\n') });
  assert.equal(site(link('0.0.9'), link('0.0.9')), '0.1.0');
  for (const links of [[], [link('0.0.8')], [link('0.0.9'), link('0.1.0')], [link('0.0.9', 'x64_en-US.msi')]]) {
    assert.throws(() => site(...links), /latest published x64 setup/);
  }
});

test('requires the version from the Cargo package section', () => {
  assert.throws(
    () => check({ manifest: '[package]\nname = "textpier"\n[dependencies]\nversion = "0.1.0"\n' }),
    /Set a version/,
  );
});

test('rejects a mismatched Tauri version and release tag', () => {
  assert.throws(() => check({ config: { version: '0.1.1' } }), /Tauri version must match/);
  assert.throws(() => check({ tag: 'v0.1.1' }), /tag must be v0\.1\.0/);
});

test('requires the published version in each winget manifest when preparing a newer release', () => {
  const readWinget = (file) => {
    assert.match(file, /^packaging\/winget\/TextPier\.TextPier/);
    return "PackageVersion: '0.0.9'\r\nManifestVersion: 1.28.0\r\n";
  };
  assert.equal(check({ readWinget, publishedVersion: '0.0.9' }), '0.1.0');
  assert.equal(check({ readWinget: () => 'PackageVersion: 0.1.0\n', publishedVersion: '0.1.0' }), '0.1.0');
  assert.throws(() => check({ readWinget }), /Supply the latest published TextPier version/);

  for (const suffix of ['TextPier.yaml', 'installer.yaml', 'locale.en-US.yaml']) {
    for (const contents of ['PackageVersion: 0.1.0\n', 'PackageVersion: 0.0.8\n', 'ManifestVersion: 1.28.0\n']) {
      assert.throws(
        () => check({ publishedVersion: '0.0.9', readWinget: (file) => file.endsWith(suffix) ? contents : readWinget(file) }),
        /Set PackageVersion to 0\.0\.9 in packaging\/winget\//,
      );
    }
  }
});

test('reads the latest stable public release from this GitHub repository', async () => {
  const response = { tag_name: 'v0.0.9', draft: false, prerelease: false };
  assert.equal(await latestPublishedVersion(async (url, options) => {
    assert.equal(url, 'https://api.github.com/repos/The-Minion-oOo/TextPier/releases/latest');
    assert.deepEqual(options.headers, { Accept: 'application/vnd.github+json' });
    return Response.json(response);
  }, ''), '0.0.9');
  assert.equal(await latestPublishedVersion(async (_url, options) => {
    assert.equal(options.headers.Authorization, 'Bearer sample-token');
    return Response.json(response);
  }, 'sample-token'), '0.0.9');
  for (const invalid of [{ draft: true }, { prerelease: true }, { tag_name: 'v0.1.0-beta' }]) {
    await assert.rejects(
      latestPublishedVersion(async () => Response.json({ ...response, ...invalid }), ''),
      /must be public and have a stable version tag/,
    );
  }
  await assert.rejects(latestPublishedVersion(async () => new Response(null, { status: 503 }), ''), /HTTP 503/);
});

test('writes an LF-terminated checksum list for release asset fixtures', () => {
  const directory = mkdtempSync(join(tmpdir(), 'textpier-checksums-'));
  const setup = join(directory, 'setup.exe');
  const msi = join(directory, 'installer.msi');
  const sums = join(directory, 'SHA256SUMS.txt');
  try {
    writeFileSync(setup, 'abc');
    writeFileSync(msi, 'hello');
    writeFileSync(sums, 'old checksums\r\n');
    execFileSync(process.execPath, [join(__dirname, '../write-checksums.mjs'), directory]);
    assert.deepEqual(readFileSync(sums), Buffer.from(
      '2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824  installer.msi\n' +
      'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  setup.exe\n',
    ));
  } finally {
    for (const file of [setup, msi, sums]) {
      try {
        unlinkSync(file);
      } catch (error) {
        if (error.code !== 'ENOENT') throw error;
      }
    }
    rmdirSync(directory);
  }
});

test('requires the updater public key', () => {
  assert.throws(() => check({ config: {} }), /Set the Tauri updater public key/);
  assert.throws(
    () => check({ config: { plugins: { updater: { ...updaterConfig, pubkey: ' ' } } } }),
    /Set the Tauri updater public key/,
  );
});

test('requires the updater to verify the signed version', () => {
  for (const requireSignedVersion of [undefined, false, 'true']) {
    assert.throws(
      () => check({ config: { plugins: { updater: { ...updaterConfig, requireSignedVersion } } } }),
      /Require version-bound Tauri updater signatures/,
    );
  }
});

test('requires this repository as the only updater endpoint', () => {
  for (const endpoints of [
    [],
    ['https://github.com/example/TextPier/releases/latest/download/latest.json'],
    [...updaterConfig.endpoints, 'https://example.com/latest.json'],
  ]) {
    assert.throws(
      () => check({ config: { plugins: { updater: { ...updaterConfig, endpoints } } } }),
      /Set the updater endpoint/,
    );
  }
});

test('requires a dated heading for the current version', () => {
  assert.throws(() => check({ changelog: '## Next release\n\n## v0.1.0\n' }), /dated v0\.1\.0 heading/);
});

test('requires a change under the tagged changelog heading', () => {
  const changelog = [
    '## Next release',
    '- A future change.',
    '## v0.1.0 — 2026-12-03',
    '-  ',
    '## v0.0.9 — 2026-12-02',
    '- A previous change.',
  ].join('\n');
  assert.throws(() => check({ changelog }), /at least one change under v0\.1\.0/);
});

test('formats only the requested changelog bullets for the update manifest', () => {
  const changelog = [
    '## Next release',
    '- An unrelated change.',
    '## v0.1.0 — 2026-12-03',
    '- Keep the pairing profile.  ',
    '- Show version details.',
    '## v0.0.9 — 2026-12-02',
    '- An older change.',
  ].join('\r\n');
  assert.equal(
    updateNotes(changelog, 'v0.1.0'),
    '• Keep the pairing profile.\n• Show version details.',
  );
});

test('requires release notes', () => {
  assert.throws(() => check({ readNotes: () => undefined }), /Add release notes/);
});

test('rejects relative Markdown, reference and HTML links', () => {
  for (const notes of [
    '[Guide](../INSTALL.md)',
    '[Jump](#install)',
    '[Guide][install]\n\n[install]: ../INSTALL.md',
    '<img src="images/icon.png">',
  ]) {
    assert.throws(() => check({ readNotes: () => notes }), /Use absolute URLs/);
  }
});

test('ignores links shown as examples inside code fences', () => {
  const fence = String.fromCharCode(96).repeat(3);
  assert.equal(
    check({ readNotes: () => [fence, '[Guide](../INSTALL.md)', fence].join('\n') }),
    '0.1.0',
  );
});

test('the illustrated tray menu follows the app menu and English labels', () => {
  const tray = readFileSync(join(__dirname, '../../src-tauri/src/tray.rs'), 'utf8');
  const english = JSON.parse(readFileSync(join(__dirname, '../../src-tauri/locales/en.json'), 'utf8'));
  const site = readFileSync(join(__dirname, '../../site/index.html'), 'utf8');
  const builder = tray.match(/^fn build_menu\([\s\S]*?^}/m);
  assert.ok(builder, 'Could not find the Rust tray menu builder');

  const keys = new Map();
  for (const [, item, key] of builder[0].matchAll(
    /let (\w+) = (?:Check)?MenuItem::with_id\(\s*app,\s*\w+,\s*locale\.text\("(\w+)"\)/g,
  )) {
    keys.set(item, key);
  }
  for (const [, item, submenu] of builder[0].matchAll(/let \((\w+), \w+\) = (\w+)::build\(app\)\?;/g)) {
    const definition = tray.match(new RegExp('^impl ' + submenu + ' \\{[\\s\\S]*?^}', 'm'));
    const label = definition?.[0].match(/Submenu::new\(app,\s*locale\.text\("(\w+)"\)/);
    assert.ok(label, 'Could not find the label for ' + submenu);
    keys.set(item, label[1]);
  }

  const order = builder[0].match(/let menu = Menu::with_items\(\s*app,\s*&\[([\s\S]*?)\]/);
  assert.ok(order, 'Could not find the tray menu item order');
  const items = order[1].split(',').map((item) => item.trim()).filter(Boolean);
  for (const [, item, index] of builder[0].matchAll(/menu\.insert\((&\w+), (\d+)\)\?;/g)) {
    items.splice(Number(index), 0, item);
  }
  const expected = items.map((item) => {
    if (item === '&PredefinedMenuItem::separator(app)?') return '';
    const key = keys.get(item.slice(1));
    assert.ok(key && english[key], 'Could not find the English label for ' + item);
    return english[key];
  });
  const illustration = site.match(/<div[^>]*id="hero-menu"[^>]*>([\s\S]*?)<\/div>/);
  assert.ok(illustration, 'Could not find the website tray menu');
  const rows = [...illustration[1].matchAll(/<span (?:data-label="\w+"|class="sep")>([^<]*)<\/span>/g)];
  assert.deepEqual(
    rows.map(([, label]) => label.trim()),
    expected,
  );
});

test('Settings keeps save warnings across tabs and requests memory only for About', () => {
  const script = readFileSync(join(__dirname, '../../src-tauri/settings/settings.js'), 'utf8');
  const strings = JSON.parse(readFileSync(join(__dirname, '../../src-tauri/locales/en.json'), 'utf8'));
  const elements = new Map();
  function element(key) {
    if (!elements.has(key)) elements.set(key, {
      textContent: '', style: {}, dataset: {}, setAttribute() {}, replaceChildren() {}, append() {},
      addEventListener() {}, getAttribute: () => key, querySelector: element,
    });
    return elements.get(key);
  }
  const calls = [];
  const state = { unread: [0, 0], muted: [], quiet_range: null, unsaved: true };
  const window = {
    textPierSettings: { live: true, strings, page: 'overview', state },
    location: { set href(url) { calls.push(url); } },
    addEventListener(name, handler) { this[name] = handler; },
  };
  const document = {
    documentElement: {}, querySelector: element, getElementById: element,
    createElement: () => element(Symbol()),
    querySelectorAll: (key) => key === '[role=tab]' ? ['overview', 'about'].map(element) : [],
  };
  let timer;
  runInNewContext(script, {
    document, window, ResizeObserver: class { observe() {} }, setInterval() {},
    setTimeout(callback) { timer = callback; }, clearTimeout() { timer = undefined; },
  });
  window.focus();
  assert.equal(timer, undefined);
  assert.equal(element('save-warning').hidden, false);
  assert.equal(element('span').textContent, strings.settings_unsaved);
  window.textPierSettingsOpen('about');
  timer();
  for (let i = 0; i < 100; i++) window.textPierSettingsRender({ ...state, unread: [i, 0] });
  assert.deepEqual(calls, ['textpier-settings://refresh-details']);
  assert.equal(element('save-warning').hidden, false);
  window.focus();
  timer();
  assert.equal(calls.length, 2);
  window.textPierSettingsOpen('overview');
  assert.equal(timer, undefined);
  window.textPierSettingsRender({ ...state, unsaved: false });
  assert.equal(element('save-warning').hidden, true);
  window.textPierSettingsRender({ ...state, unsaved: false, read_only: true });
  assert.equal(element('button').hidden, true);
  assert.equal(element('span').textContent, strings.settings_unreadable);
});

test('the Messages bridge leaves the Google sign-in page alone', () => {
  const script = readFileSync(join(__dirname, '../../src-tauri/inject/bridge.js'), 'utf8');
  class Notification {}

  function runBridge(origin) {
    const calls = [];
    const window = {
      location: { origin },
      Notification,
      __TAURI_INTERNALS__: {
        invoke(command, args) {
          calls.push([command, args?.count]);
        },
      },
    };
    window.top = window;
    runInNewContext(script, {
      window,
      location: window.location,
      document: { head: {}, title: '(4) Messages' },
      MutationObserver: class {
        observe() {}
      },
      clearTimeout() {},
      setTimeout(callback) {
        callback();
      },
    });
    return { calls, notification: window.Notification };
  }

  const signIn = runBridge('https://accounts.google.com');
  assert.deepEqual(signIn.calls, []);
  assert.equal(signIn.notification, Notification);

  const messages = runBridge('https://messages.google.com');
  assert.deepEqual(messages.calls, [['set_unread', 4]]);
  assert.notEqual(messages.notification, Notification);
});

test('the native app registers no dialog or notification page-script plugin', () => {
  const source = readFileSync(join(__dirname, '../../src-tauri/src/main.rs'), 'utf8');
  assert.doesNotMatch(source, /\btauri_plugin_(?:dialog|notification)\s*::/);
});
