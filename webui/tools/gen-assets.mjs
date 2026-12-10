// Assembles the site's runtime assets before `astro build`:
//   ../site/pkg/*           -> src/pkg/            (patcher wasm the worker imports)
//   ../site/plugins/*       -> public/plugins/     (loader libs + plugin bundles)
//   public/plugins/index.json                      (plugin list, from each bundle's // @ banner)
//   public/version.json                            (loader version + crc32s, plugin crc32s)
//
// Run from webui/: `node tools/gen-assets.mjs`. CI calls it before pnpm build.

import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const site = join(root, '..', 'site');

const crcTable = new Int32Array(256).map((_, n) => {
   let c = n;
   for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
   return c;
});
const crc32 = (bytes) => {
   let c = ~0;
   for (const byte of bytes) c = crcTable[(c ^ byte) & 0xff] ^ (c >>> 8);
   return (c ^ ~0) >>> 0;
};

// --- patcher wasm ---
const pkg = join(root, 'src', 'pkg');
rmSync(pkg, { recursive: true, force: true });
cpSync(join(site, 'pkg'), pkg, { recursive: true });

// --- plugins + loader libs ---
const plugins = join(root, 'public', 'plugins');
rmSync(plugins, { recursive: true, force: true });
cpSync(join(site, 'plugins'), plugins, { recursive: true });
mkdirSync(join(root, 'public'), { recursive: true });

// The sunbird:manifest custom section plugin-pack writes into a component (or a nested core
// module). Same LEB scan as web/tools/bundle-plugins.ts's wasmManifest.
const wasmManifest = (bytes) => {
   const leb = (at) => {
      let value = 0;
      for (let shift = 0; ; shift += 7) {
         const byte = bytes[at++] ?? 0;
         value += (byte & 0x7f) * 2 ** shift;
         if (!(byte & 0x80)) return [value, at];
      }
   };
   const scan = (start, end) => {
      const component = bytes.readUInt16LE(start + 6) === 1;
      for (let at = start + 8; at < end;) {
         const id = bytes[at];
         const [size, body] = leb(at + 1);
         at = body + size;
         if (id === 0) {
            const [length, name] = leb(body);
            if (bytes.toString('utf8', name, name + length) === 'sunbird:manifest') {
               return JSON.parse(bytes.toString('utf8', name + length, at));
            }
         } else if (component && (id === 1 || id === 4)) {
            const found = scan(body, at);
            if (found) return found;
         }
      }
   };
   return scan(0, bytes.length);
};

// --- plugins/index.json from each bundle's // @banner lines or sunbird:manifest section ---
const index = [];
const pluginCrcs = {};
for (const name of readdirSync(plugins)) {
   if (name.endsWith('.wasm')) {
      const bytes = readFileSync(join(plugins, name));
      const manifest = wasmManifest(bytes);
      const id = name.replace(/\.wasm$/, '');
      // Unlisted plugins are dev demos; an Android-only site also skips plugins whose
      // manifest pins other platforms ("mobile"/"desktop" groups or targets like "android").
      if (
         manifest?.unlisted ||
         (manifest?.platform !== undefined &&
            ![manifest.platform].flat().some((p) => p === 'mobile' || p === 'android'))
      )
         continue;
      index.push({
         name: manifest?.name ?? id,
         description: manifest?.description ?? '',
         ...(manifest?.warning ? { warning: manifest.warning } : {}),
         format: 'wasm',
      });
      pluginCrcs[id] = crc32(bytes);
      continue;
   }
   if (!name.endsWith('.js')) continue;
   const text = readFileSync(join(plugins, name), 'utf8');
   const banner = {};
   for (const line of text.split('\n')) {
      const match = line.match(/^\/\/ @(\S+)\s*(.*)$/);
      if (!match) {
         if (line.startsWith('//') || line.trim() === '') continue;
         break;
      }
      banner[match[1]] = match[2].trim();
   }
   const id = name.replace(/\.js$/, '');
   index.push({
      name: banner.name || id,
      description: banner.description || '',
      ...(banner.warning ? { warning: banner.warning } : {}),
   });
   pluginCrcs[id] = crc32(readFileSync(join(plugins, name)));
}
index.sort((a, b) => a.name.localeCompare(b.name));
writeFileSync(join(plugins, 'index.json'), JSON.stringify(index, null, 2));

// --- loader version: the string baked into the .so by runtime/build.rs ---
const versionOf = (file) => {
   const bytes = readFileSync(file);
   const text = bytes.toString('latin1');
   const match = text.match(/20\d\d\.\d{2}\.\d{2}\.\d{4}-[0-9a-f]{7,}/);
   return match?.[0] ?? null;
};

const loaderCrcs = {};
let loaderVersion = null;
for (const name of readdirSync(plugins)) {
   if (!name.endsWith('.so')) continue;
   const file = join(plugins, name);
   loaderCrcs[name] = crc32(readFileSync(file));
   loaderVersion ??= versionOf(file);
}
if (!loaderVersion) {
   loaderVersion = execFileSync('git', ['-C', join(root, '..'), 'log', '-1', '--format=%cs-%h'], {
      encoding: 'utf8',
   }).trim();
}

writeFileSync(
   join(root, 'public', 'version.json'),
   JSON.stringify(
      { loader: loaderVersion, loader_crcs: loaderCrcs, plugins: pluginCrcs },
      null,
      2,
   ),
);

console.log(`pkg/ <- ${site}/pkg`);
console.log(`plugins/: ${index.map((p) => p.name).join(', ') || '(bundled plugins only)'}`);
console.log(`version.json: loader ${loaderVersion}`);
