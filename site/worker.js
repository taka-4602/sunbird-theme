// Runs the patcher wasm in a worker so mergeBlobs can stream the split
// APKs with FileReaderSync. Posts {kind:"log"|"apk"|"error"} back.
import init, { Build } from './pkg/patcher_web.js';

const LIBRARIES = [
   ['plugins/libphoenix-android-arm64.so', 'libplm.so'],
   ['plugins/libphoenix-android-armv7.so', 'libplm.so'],
   ['plugins/libshadowhook_nothing-arm64.so', 'libshadowhook_nothing.so'],
   ['plugins/libshadowhook_nothing-armv7.so', 'libshadowhook_nothing.so'],
];

onmessage = async ({ data }) => {
   try {
      await init();
      const build = new Build();
      for (const blob of data.apks) build.addApkBlob(blob);
      for (const [url, name] of LIBRARIES) {
         const res = await fetch(url);
         if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
         build.addLibrary(name, new Uint8Array(await res.arrayBuffer()));
      }
      for (const name of data.plugins ?? []) {
         const res = await fetch(`plugins/${name}.js`);
         if (!res.ok) throw new Error(`${name}.js: HTTP ${res.status}`);
         build.addPlugin(name, await res.text());
      }
      const apk = build.mergeBlobs(data.packageName || null, null, (line) =>
         postMessage({ kind: 'log', line }),
      );
      postMessage({ kind: 'apk', apk });
   } catch (err) {
      postMessage({ kind: 'error', message: String(err?.message ?? err) });
   }
};
