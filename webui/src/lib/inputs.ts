import { ABIS, DENSITIES, PACKAGE, SIDE_LABEL, type Abi, type Density } from './discord';
import { byId } from './dom';
import { fetchBytes, fetchOk } from './download';
import type { PluginSource } from './protocol';

const BASE = import.meta.env.BASE_URL.replace(/\/?$/, '/');

export interface Splits {
   code: number;
   abi: Abi;
   density: Density;
   language: string | null;
}

export function readSplits(): Splits {
   const name = byId('dpi', HTMLSelectElement).value;
   const density = DENSITIES.find((candidate) => candidate.name === name);
   if (!density) throw new Error(`unknown density ${name}`);
   const abiName = byId('abi', HTMLSelectElement).value;
   const abi = ABIS.find((candidate) => candidate.name === abiName);
   if (!abi) throw new Error(`unknown architecture ${abiName}`);
   const language = byId('lang', HTMLSelectElement).value;
   return {
      code: Number(byId('ver', HTMLSelectElement).value),
      abi,
      density,
      language: language === 'none' ? null : `config.${language}`,
   };
}

const PACKAGE_NAME = /^[a-zA-Z][a-zA-Z0-9_]*(\.[a-zA-Z][a-zA-Z0-9_]*)+$/;

/** "Replace Discord" keeps com.discord, "Next to Discord" takes the typed name. */
export function chosenPackage(): string {
   return byId('mode', HTMLSelectElement).value === 'replace'
      ? PACKAGE
      : byId('pkg', HTMLInputElement).value.trim();
}

/** The typed app name, or null to keep Discord's own when it replaces Discord. */
export function chosenLabel(side: boolean): string | null {
   return byId('label', HTMLInputElement).value.trim() || (side ? SIDE_LABEL : null);
}

export function checkPackage(): boolean {
   const name = byId('pkg', HTMLInputElement).value.trim();
   const side = byId('mode', HTMLSelectElement).value === 'side';
   const bad = side && (!PACKAGE_NAME.test(name) || name === PACKAGE || name.length > 127);
   byId('pkg', HTMLInputElement).setAttribute('aria-invalid', String(bad));
   return !bad;
}

const readFiles = (input: HTMLInputElement) =>
   Promise.all(
      [...(input.files ?? [])].map(async (file) => ({
         file,
         text: await file.text(),
      })),
   );

/** Null with the runtime off. */
export async function readPlugins(): Promise<PluginSource[] | null> {
   if (!byId('runtime', HTMLInputElement).checked) return null;

   const picked = [...document.querySelectorAll<HTMLInputElement>('#jsp-bundled input:checked')];
   // A tab opened before a deploy still lists the old formats, so ask the live index and
   // revalidate the files against the same deploy.
   const fresh: RequestInit = { cache: 'no-cache' };
   const index: { name: string; format?: string }[] = await (
      await fetchOk(`${BASE}plugins/index.json`, fresh)
   ).json();
   const formats = new Map(index.map(({ name, format }) => [name, format]));
   const plugins: PluginSource[] = await Promise.all(
      picked.map(async ({ value: name }) => {
         if (!formats.has(name)) throw new Error(`${name} is no longer offered, reload the page`);
         return {
            name,
            source:
               formats.get(name) === 'wasm'
                  ? await fetchBytes(`${BASE}plugins/${name}.wasm`, fresh)
                  : await (await fetchOk(`${BASE}plugins/${name}.js`, fresh)).text(),
         };
      }),
   );

   for (const { file, text } of await readFiles(byId('jsp-files', HTMLInputElement))) {
      plugins.push({ name: file.name.replace(/\.[^.]*$/, ''), source: text });
   }

   const code = byId('jsp-code', HTMLTextAreaElement).value.trim();
   if (code) plugins.push({ name: 'my-plugin', source: code });
   return plugins;
}
