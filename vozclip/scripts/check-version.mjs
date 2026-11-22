// Fails when package.json, src-tauri/Cargo.toml and src-tauri/tauri.conf.json
// disagree on the app version. tauri.conf.json may delegate to package.json.
import { readFileSync } from 'node:fs';

const root = new URL('..', import.meta.url);
const read = (p) => readFileSync(new URL(p, root), 'utf8');

const pkg = JSON.parse(read('package.json')).version;
const cargo = read('src-tauri/Cargo.toml').match(/^version\s*=\s*"([^"]+)"/m)?.[1];
const confRaw = JSON.parse(read('src-tauri/tauri.conf.json')).version;
const conf = confRaw === '../package.json' ? pkg : confRaw;

const versions = { 'package.json': pkg, 'src-tauri/Cargo.toml': cargo, 'src-tauri/tauri.conf.json': conf };
const unique = new Set(Object.values(versions));
if (unique.size !== 1 || unique.has(undefined)) {
  console.error('Version mismatch:', versions);
  process.exit(1);
}
console.log(`version ${pkg} consistent`);
