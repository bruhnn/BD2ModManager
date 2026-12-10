import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const RELEASE_URL = process.env.PREVIEW_RELEASE_URL ?? 'https://github.com/bruhnn/BD2ModPreview/releases/latest/download';
const FOLDER_OUTPUT = 'public/preview';
// the first Preview that keeps the mod thumbnail frames inside its cutscene files
const MIN_PREVIEW_VERSION = '1.3.0';

async function download(name) {
    const response = await fetch(`${RELEASE_URL}/${name}`);
    if (!response.ok) {
        throw new Error(`Could not download ${name}: HTTP ${response.status}`);
    }
    return Buffer.from(await response.arrayBuffer());
}

function versionParts(version) {
    return version.split('-')[0].split('.').map(Number);
}

function isNewer(version, than) {
    const [a, b] = [versionParts(version), versionParts(than)];
    for (let i = 0; i < 3; i++) {
        if (a[i] !== b[i]) return a[i] > b[i];
    }
    return false;
}

function extract(zipPath, destination) {
    if (process.platform === 'win32') {
        execFileSync('tar', ['-xf', zipPath, '-C', destination]);
    } else {
        execFileSync('unzip', ['-q', zipPath, '-d', destination]);
    }
}

const manifest = JSON.parse((await download('manifest.json')).toString());
const managerVersion = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).version;

if (isNewer(manifest.min_manager_version, managerVersion)) {
    throw new Error(`Preview ${manifest.version} needs BD2ModManager ${manifest.min_manager_version}, this is ${managerVersion}`);
}

if (isNewer(MIN_PREVIEW_VERSION, manifest.version)) {
    throw new Error(`Preview ${manifest.version} is older than ${MIN_PREVIEW_VERSION}, which the mod thumbnails need. Set PREVIEW_RELEASE_URL to a newer Preview release.`);
}

const zip = await download('preview.zip');
const hash = createHash('sha256').update(zip).digest('hex');
if (hash !== manifest.zip_sha256.toLowerCase()) {
    throw new Error(`preview.zip does not match its manifest (sha256 ${hash})`);
}

const zipPath = join(mkdtempSync(join(tmpdir(), 'bd2-preview-')), 'preview.zip');
writeFileSync(zipPath, zip);

rmSync(FOLDER_OUTPUT, { recursive: true, force: true });
mkdirSync(FOLDER_OUTPUT, { recursive: true });
extract(zipPath, FOLDER_OUTPUT);

console.log(`Downloaded Preview ${manifest.version} into ${FOLDER_OUTPUT}`);
