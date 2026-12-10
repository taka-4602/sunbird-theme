import { defineCollection } from 'astro:content';
import { file } from 'astro/loaders';
import { z } from 'astro/zod';

// tools/gen-assets.mjs writes public/plugins/index.json from the bundled plugins' // @ banners.
const plugins = defineCollection({
   loader: file('public/plugins/index.json', {
      parser: (text) =>
         (JSON.parse(text) as { name: string }[]).map((plugin) => ({
            id: plugin.name,
            ...plugin,
         })),
   }),
   schema: z.object({
      name: z.string(),
      description: z.string(),
      warning: z.string().optional(),
      format: z.literal('wasm').optional(),
   }),
});

export const collections = { plugins };
