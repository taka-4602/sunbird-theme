import init, { Build } from '../pkg/patcher_web.js';
import type { PatchReply, PatchRequest } from '../lib/protocol';

// tsconfig carries the DOM lib for the page, whose postMessage wants a target origin.
const scope = self as unknown as {
   onmessage: ((event: MessageEvent<PatchRequest>) => void) | null;
   postMessage(reply: PatchReply): void;
};

const ready = init();

/** Splits arrive as Blobs the wasm streams on demand with FileReaderSync, so they are never copied into wasm memory at once. */
scope.onmessage = async ({ data: request }) => {
   await ready;
   const build = new Build();

   try {
      for (const apk of request.apks) build.addApkBlob(apk);

      if (request.plugins) {
         for (const { name, bytes } of request.libraries) build.addLibrary(name, bytes);
         for (const { name, source } of request.plugins) {
            if (typeof source === 'string') build.addPlugin(name, source);
            else build.addWasmPlugin(name, source);
         }
      }

      const apk = build.mergeBlobs(request.packageName, request.label, (line: string) =>
         scope.postMessage({ kind: 'log', line }),
      );
      scope.postMessage({ kind: 'apk', apk });
   } catch (error) {
      scope.postMessage({
         kind: 'error',
         message: error instanceof Error ? error.message : String(error),
      });
   } finally {
      build.free();
   }
};
