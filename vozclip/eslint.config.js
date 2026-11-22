import js from '@eslint/js';
import tseslint from 'typescript-eslint';

export default tseslint.config(
  { ignores: ['dist/', 'node_modules/', 'src-tauri/', 'spikes/', 'scripts/'] },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  {
    files: ['src/**/*.ts'],
    rules: {
      // Guardrail 5: no console output from the overlay (logs go through Rust).
      'no-console': 'error',
      // Only the entry point talks to Tauri; other overlay modules stay pure.
      'no-restricted-imports': [
        'error',
        {
          patterns: [
            { group: ['@tauri-apps/*'], message: 'Import Tauri only in src/overlay/main.ts.' },
          ],
        },
      ],
    },
  },
  {
    files: ['src/overlay/main.ts'],
    rules: { 'no-restricted-imports': 'off' },
  },
);
