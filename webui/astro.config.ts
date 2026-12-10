import { defineConfig } from 'astro/config';

export default defineConfig({
   site: 'https://taka-4602.github.io',
   base: '/sunbird-theme',
   // The patcher worker imports the wasm-bindgen module, which needs an ES module worker.
   vite: { worker: { format: 'es' } },
});
