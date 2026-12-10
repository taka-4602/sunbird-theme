export interface Library {
   name: string;
   bytes: Uint8Array;
}

/** `source` is a script, or the bytes of a wasm component. */
export interface PluginSource {
   name: string;
   source: string | Uint8Array;
}

/**
 * The splits arrive as Blobs (picked Files or downloads wrapped once) and are
 * streamed into wasm memory on demand, so a 170 MB base.apk is never copied.
 */
export interface PatchRequest {
   apks: Blob[];
   libraries: Library[];
   plugins: PluginSource[] | null;
   packageName: string;
   label: string | null;
}

export type PatchReply =
   | { kind: 'log'; line: string }
   | { kind: 'apk'; apk: Blob }
   | { kind: 'error'; message: string };
