import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import pkg from './package.json' with { type: 'json' };

// decoded, so a folder with a space or a Turkish letter in its name works
const at = (f: string) => decodeURIComponent(new URL(f, import.meta.url).pathname).replace(/^\/([A-Za-z]:)/, '$1');

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  server: { port: 1420, strictPort: true },
  build: {
    target: 'es2022',
    rollupOptions: { input: { launcher: at('launcher.html'), notch: at('notch.html'), settings: at('settings.html'), chat: at('chat.html'), call: at('call.html'), play: at('play.html'), onboarding: at('onboarding.html'), pet: at('pet.html'), lens: at('lens.html'), mark: at('mark.html'), widgets: at('widgets.html'), lyrics: at('lyrics.html') } }
  }
});
