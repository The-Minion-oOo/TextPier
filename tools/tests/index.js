const assert = require('node:assert/strict');
const { before, test } = require('node:test');

let checkRelease;
before(async () => {
  ({ checkRelease } = await import('../check-release.mjs'));
});

function check(overrides = {}) {
  return checkRelease({
    manifest: '[package]\r\nname = "textpier"\r\nversion = "0.1.0"\r\n',
    config: {},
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
  assert.equal(check({ config: { version: '0.1.0' }, tag: 'v0.1.0' }), '0.1.0');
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

test('requires a dated heading for the current version', () => {
  assert.throws(() => check({ changelog: '## Next release\n\n## v0.1.0\n' }), /dated v0\.1\.0 heading/);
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
