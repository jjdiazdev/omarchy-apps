import { defineConfig } from 'vite';

// Single page: the dictation overlay. Tauri expects a fixed dev port.
export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  build: {
    outDir: 'dist',
    target: 'es2022',
    rollupOptions: { input: { dictation: 'dictation.html' } },
  },
});
