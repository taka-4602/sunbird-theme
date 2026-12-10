/* tslint:disable */
/* eslint-disable */

export class Build {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * A split backed by a browser `Blob`, streamed on demand by [`Self::merge_blobs`].
     */
    addApkBlob(apk: Blob): void;
    /**
     * A split of any kind, told apart by its contents.
     */
    addApk(bytes: Uint8Array | number[]): void;
    addFridaScript(name: string, code: string): void;
    /**
     * A library for the plugin runtime, the loader under `patcher::LOADER`.
     * Without any, only the access patches go in.
     */
    addLibrary(name: string, bytes: Uint8Array | number[]): void;
    addPlugin(name: string, source: string): void;
    /**
     * A wasm component plugin, `plugins/<name>.wasm` on the site.
     */
    addWasmPlugin(name: string, bytes: Uint8Array | number[]): void;
    /**
     * Patches, merges and signs the splits added through [`Self::add_apk_blob`]
     * directly into an APK `Blob`. Reads each split on demand with
     * `FileReaderSync` (worker-only) and reuses unchanged slices of the input
     * `Blob`s, keeping peak wasm memory to one patched file at a time.
     */
    mergeBlobs(_package: string | null | undefined, label: string | null | undefined, log: Function): Blob;
    /**
     * Patches and merges the splits into one signed APK. `log` gets each
     * step. The returned views stay valid until the next call into wasm.
     */
    merge(_package: string | null | undefined, label: string | null | undefined, log: Function): Array<any>;
    constructor();
    selectPlugin(name: string): void;
    /**
     * Embeds frida-gadget, gzipped or not, running `bootstrap` with the
     * scripts added so far.
     */
    setFrida(gadget: Uint8Array | number[], bootstrap: string): void;
}

/**
 * A decrypted IPA to patch, with the iOS loader and the plugins to bundle.
 */
export class IpaBuild {
    free(): void;
    [Symbol.dispose](): void;
    addPlugin(name: string, source: string): void;
    addWasmPlugin(name: string, bytes: Uint8Array | number[]): void;
    constructor();
    /**
     * Opens the access gate, offers the Phoenix switch and adds the loader and
     * plugins. Reads `ipa` in pieces with `FileReaderSync`, so it runs only in
     * a worker, and the returned `Blob` reuses `ipa`'s unchanged slices.
     */
    patch(ipa: Blob): Blob;
    setLoader(bytes: Uint8Array | number[]): void;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_build_free: (a: number, b: number) => void;
    readonly __wbg_ipabuild_free: (a: number, b: number) => void;
    readonly build_addApk: (a: number, b: number, c: number) => void;
    readonly build_addApkBlob: (a: number, b: any) => void;
    readonly build_addFridaScript: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly build_addLibrary: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly build_addPlugin: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly build_addWasmPlugin: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly build_merge: (a: number, b: number, c: number, d: number, e: number, f: any) => [number, number, number];
    readonly build_mergeBlobs: (a: number, b: number, c: number, d: number, e: number, f: any) => [number, number, number];
    readonly build_new: () => number;
    readonly build_selectPlugin: (a: number, b: number, c: number) => void;
    readonly build_setFrida: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly ipabuild_addPlugin: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly ipabuild_addWasmPlugin: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly ipabuild_new: () => number;
    readonly ipabuild_patch: (a: number, b: any) => [number, number, number];
    readonly ipabuild_setLoader: (a: number, b: number, c: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
