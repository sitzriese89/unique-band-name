import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import { svelteTesting } from '@testing-library/svelte/vite';
import { defineConfig } from 'vitest/config';
import { themeFontsPlugin } from './theme-fonts.ts';

export default defineConfig({
  plugins: [
    tailwindcss(),
    themeFontsPlugin(),
    // SvelteKit 3 reads its config here (there is no svelte.config.js). A static SPA in
    // `build/`: the Rust server serves it and falls back to index.html for client routes (ADR-1).
    sveltekit({ adapter: adapter({ fallback: 'index.html' }) }),
    svelteTesting(),
  ],
  server: {
    port: 5173,
    strictPort: true,
    // `cargo run -p server` listens here.
    proxy: { '/api': 'http://localhost:8080' },
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts'],
    setupFiles: ['src/test-setup.ts'],
  },
});
