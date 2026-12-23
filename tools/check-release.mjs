import { createHash, createPublicKey, verify } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { relativeReleaseLinks } from './check-docs.mjs';

const stableVersion = /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)$/;
const updateEndpoint = 'https://github.com/The-Minion-oOo/TextPier/releases/latest/download/latest.json';
const releaseDownloads = 'https://github.com/The-Minion-oOo/TextPier/releases/download';
const releaseEndpoint = 'https://api.github.com/repos/The-Minion-oOo/TextPier/releases/latest';
const releaseHeading = /^## (v\d+\.\d+\.\d+) — \d{4}-\d{2}-\d{2}[ \t]*$/;
const root = fileURLToPath(new URL('..', import.meta.url));
const wingetDirectory = 'packaging/winget';
const scoopPath = 'bucket/textpier.json';
const sitePath = 'site/index.html';
const wingetFiles = [
  'TextPier.TextPier.yaml',
  'TextPier.TextPier.installer.yaml',
  'TextPier.TextPier.locale.en-US.yaml',
];

function cargoVersion(manifest) {
  const lines = manifest.split(/\r?\n/);
  const start = lines.findIndex((line) => /^[ \t]*\[package\][ \t]*(?:#.*)?$/.test(line));
  if (start === -1) throw new Error('src-tauri/Cargo.toml has no [package] section.');

  for (const line of lines.slice(start + 1)) {
    if (/^[ \t]*\[/.test(line)) break;
    const version = line.match(/^[ \t]*version[ \t]*=[ \t]*(["'])([^"']+)\1[ \t]*(?:#.*)?$/);
    if (version && stableVersion.test(version[2])) return version[2];
  }
  throw new Error('Set a version in X.Y.Z format in src-tauri/Cargo.toml.');
}

const portableArchitectures = [['64bit', 'x64'], ['arm64', 'arm64']];

function portableName(version, architecture) {
  return 'TextPier_' + version + '_' + architecture + '_portable.zip';
}

function portableUrl(version, architecture) {
  return releaseDownloads + '/v' + version + '/' + portableName(version, architecture);
}

export function scoopManifest(version, sha256) {
  if (!stableVersion.test(version)) throw new Error('Supply a stable version for the Scoop manifest.');
  const architecture = {};
  const updates = {};
  for (const [key, bundle] of portableArchitectures) {
    const name = portableName(version, bundle);
    const hash = sha256(name);
    if (!/^[a-f0-9]{64}$/i.test(hash)) throw new Error('The verified hash is missing for ' + name + '.');
    architecture[key] = { url: portableUrl(version, bundle), hash: hash.toLowerCase() };
    updates[key] = { url: portableUrl('$version', bundle) };
  }
  return {
    version,
    description: 'An unofficial Windows app for Google Messages for Web.',
    homepage: 'https://github.com/The-Minion-oOo/TextPier',
    license: 'MIT',
    architecture,
    bin: 'textpier.exe',
    shortcuts: [['textpier.exe', 'TextPier']],
    persist: 'data',
    checkver: 'github',
    autoupdate: {
      architecture: updates,
      hash: {
        url: releaseDownloads + '/v$version/SHA256SUMS.txt',
        regex: '$sha256\\s+\\*?$basename',
      },
    },
  };
}

export function updateNotes(changelog, tag) {
  const lines = changelog.split(/\r?\n/);
  const heading = lines.findIndex((line) => {
    const match = line.match(releaseHeading);
    return match && match[1] === tag;
  });
  if (heading === -1) {
    throw new Error('Add a dated ' + tag + ' heading to CHANGELOG.md.');
  }

  const bullets = [];
  for (const line of lines.slice(heading + 1)) {
    if (/^##[ \t]/.test(line)) break;
    const bullet = line.match(/^-[ \t]+(\S.*)$/);
    if (bullet) bullets.push('• ' + bullet[1].trimEnd());
  }
  if (!bullets.length) {
    throw new Error('Add at least one change under ' + tag + ' in CHANGELOG.md.');
  }
  return bullets.join('\n');
}

// Check a Tauri updater signature: a base64 minisign file that also signs the app version.
export function verifyUpdaterSignature(setup, signature, publicKey, version) {
  const lines = (text) => Buffer.from(text.trim(), 'base64').toString('utf8').split(/\r?\n/);
  const key = Buffer.from(lines(publicKey)[1] ?? '', 'base64');
  const [, encoded, comment, global] = lines(signature);
  const signed = Buffer.from(encoded ?? '', 'base64');
  const trusted = comment?.match(/^trusted comment: (.*)$/)?.[1];
  if (key.length !== 42 || signed.length !== 74 || trusted === undefined ||
      signed.toString('latin1', 0, 2) !== 'ED' || !signed.subarray(2, 10).equals(key.subarray(2, 10))) {
    return false;
  }
  const ed25519 = createPublicKey({
    key: Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), key.subarray(10)]),
    format: 'der',
    type: 'spki',
  });
  const digest = createHash('blake2b512').update(setup).digest();
  return verify(null, digest, ed25519, signed.subarray(10)) &&
    verify(null, Buffer.concat([signed.subarray(10), Buffer.from(trusted)]), ed25519,
      Buffer.from(global ?? '', 'base64')) &&
    trusted.split('\t').includes('version:' + version);
}

export function updateManifest(tag, changelog, readSignature, publishedAt) {
  const version = tag?.slice(1);
  if (!tag?.startsWith('v') || !stableVersion.test(version)) {
    throw new Error('Supply a stable release tag to build latest.json.');
  }
  const platforms = {};
  for (const [platform, architecture] of [
    ['windows-x86_64', 'x64'],
    ['windows-aarch64', 'arm64'],
  ]) {
    const setup = 'TextPier_' + version + '_' + architecture + '-setup.exe';
    const signature = readSignature(setup);
    if (!signature?.trim()) throw new Error('The updater signature is missing for ' + setup + '.');
    platforms[platform] = {
      url: releaseDownloads + '/' + tag + '/' + setup,
      signature,
    };
  }
  return { version, notes: updateNotes(changelog, tag), pub_date: publishedAt, platforms };
}

export function checkRelease({ manifest, config, changelog, readNotes, readWinget, readScoop, readSite, publishedVersion, tag }) {
  const version = cargoVersion(manifest);
  if (Object.hasOwn(config, 'version') && config.version !== version) {
    throw new Error('The Tauri version must match the Cargo package version.');
  }

  const updater = config.plugins?.updater;
  if (typeof updater?.pubkey !== 'string' || !updater.pubkey.trim()) {
    throw new Error('Set the Tauri updater public key.');
  }
  if (updater.requireSignedVersion !== true) {
    throw new Error('Require version-bound Tauri updater signatures.');
  }
  if (!Array.isArray(updater.endpoints) || updater.endpoints.length !== 1 ||
      updater.endpoints[0] !== updateEndpoint) {
    throw new Error('Set the updater endpoint to this repository’s latest.json release asset.');
  }

  const expectedTag = 'v' + version;
  if (tag !== undefined && tag !== expectedTag) {
    throw new Error('The tag must be ' + expectedTag + '.');
  }

  if (readWinget) {
    if (!stableVersion.test(publishedVersion)) {
      throw new Error('Supply the latest published TextPier version before checking the winget manifests.');
    }
    for (const file of wingetFiles) {
      const relative = wingetDirectory + '/' + file;
      const versions = [...readWinget(relative).matchAll(
        /^PackageVersion:[ \t]+(["']?)(\d+\.\d+\.\d+)\1[ \t]*(?:#.*)?\r?$/gm,
      )];
      if (versions.length !== 1 || versions[0][2] !== publishedVersion) {
        throw new Error('Set PackageVersion to ' + publishedVersion + ' in ' + relative + '.');
      }
    }
  }
  if (readScoop) {
    const scoop = JSON.parse(readScoop(scoopPath));
    if (!stableVersion.test(publishedVersion) || scoop.version !== publishedVersion) {
      throw new Error('Set the Scoop manifest to the latest published TextPier version.');
    }
    for (const [key, bundle] of portableArchitectures) {
      const entry = scoop.architecture?.[key];
      if (entry?.url !== portableUrl(publishedVersion, bundle) || !/^[a-f0-9]{64}$/i.test(entry?.hash)) {
        throw new Error('Set the published ' + bundle + ' ZIP and SHA-256 in the Scoop manifest.');
      }
    }
  }
  if (readSite) {
    const setup = releaseDownloads + '/v' + publishedVersion + '/TextPier_' + publishedVersion + '_x64-setup.exe';
    const links = [...readSite(sitePath).matchAll(/href="([^"]*\/releases\/download\/[^"]*)"/g)].map((match) => match[1]);
    if (!stableVersion.test(publishedVersion) || links.length === 0 || links.some((link) => link !== setup)) {
      throw new Error('Point the download links in ' + sitePath + ' to the latest published x64 setup.');
    }
  }

  updateNotes(changelog, expectedTag);

  const notesPath = 'docs/releases/' + expectedTag + '.md';
  const notes = readNotes(notesPath);
  if (!notes?.trim()) throw new Error('Add release notes at ' + notesPath + '.');
  if (relativeReleaseLinks(notes).length > 0) {
    throw new Error('Use absolute URLs in ' + notesPath + '.');
  }

  return version;
}

function read(relative, optional = false) {
  try {
    return readFileSync(path.join(root, relative), 'utf8');
  } catch (error) {
    if (optional && error.code === 'ENOENT') return;
    throw new Error('Could not read ' + relative + '.');
  }
}

export async function latestPublishedVersion(request = fetch, token = process.env.GITHUB_TOKEN) {
  const headers = { Accept: 'application/vnd.github+json' };
  if (token) headers.Authorization = 'Bearer ' + token;
  const response = await request(releaseEndpoint, {
    headers,
    signal: AbortSignal.timeout(10_000),
  });
  if (!response.ok) {
    throw new Error('Could not check the latest published TextPier release. HTTP ' + response.status + '.');
  }
  const release = await response.json();
  const version = typeof release?.tag_name === 'string' && release.tag_name.startsWith('v')
    ? release.tag_name.slice(1)
    : '';
  if (release?.draft !== false || release.prerelease !== false || !stableVersion.test(version)) {
    throw new Error('The latest TextPier release must be public and have a stable version tag.');
  }
  return version;
}

async function run(tag) {
  let config;
  try {
    config = JSON.parse(read('src-tauri/tauri.conf.json'));
  } catch {
    throw new Error('Set valid JSON in src-tauri/tauri.conf.json.');
  }
  const readWinget = existsSync(path.join(root, wingetDirectory)) ? read : undefined;
  const readScoop = existsSync(path.join(root, scoopPath)) ? read : undefined;
  return checkRelease({
    manifest: read('src-tauri/Cargo.toml'),
    config,
    changelog: read('CHANGELOG.md'),
    readNotes: (relative) => read(relative, true),
    readWinget,
    readScoop,
    readSite: read,
    publishedVersion: await latestPublishedVersion(),
    tag,
  });
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const [argument, tag, assetDirectory] = process.argv.slice(2);
    if (argument === '--update-notes') {
      if (!tag) throw new Error('Supply a release tag to print update notes.');
      console.log(updateNotes(read('CHANGELOG.md'), tag));
    } else if (argument === '--write-update-manifest') {
      if (!assetDirectory) throw new Error('Supply the directory holding the installers.');
      const { pubkey } = JSON.parse(read('src-tauri/tauri.conf.json')).plugins.updater;
      const manifest = updateManifest(tag, read('CHANGELOG.md'), (setup) => {
        const file = path.join(assetDirectory, setup);
        if (!existsSync(file)) {
          throw new Error('The update setup is missing for ' + setup + '.');
        }
        if (!existsSync(file + '.sig')) return undefined;
        const signature = readFileSync(file + '.sig', 'utf8');
        if (!verifyUpdaterSignature(readFileSync(file), signature, pubkey, tag.slice(1))) {
          throw new Error('The updater signature does not match ' + setup + '.');
        }
        return signature;
      }, new Date().toISOString());
      writeFileSync(path.join(assetDirectory, 'latest.json'), JSON.stringify(manifest, null, 2) + '\n');
    } else if (argument === '--write-scoop-manifest') {
      if (!tag?.startsWith('v') || !assetDirectory) {
        throw new Error('Supply the published tag and the directory holding its verified ZIPs.');
      }
      const sums = readFileSync(path.join(assetDirectory, 'SHA256SUMS.txt'), 'utf8').split(/\r?\n/);
      const manifest = scoopManifest(tag.slice(1), (name) => {
        const checksum = createHash('sha256').update(readFileSync(path.join(assetDirectory, name))).digest('hex');
        if (!sums.includes(checksum + '  ' + name)) throw new Error('The ZIP hash differs for ' + name + '.');
        return checksum;
      });
      const destination = path.join(root, scoopPath);
      mkdirSync(path.dirname(destination), { recursive: true });
      writeFileSync(destination, JSON.stringify(manifest, null, 2) + '\n');
    } else {
      console.log('Release checks pass for v' + await run(argument) + '.');
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
