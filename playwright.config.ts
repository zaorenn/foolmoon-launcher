// The windows' pages, opened in Edge against the Vite dev server with a stand-in for the app's
// Rust side (e2e/tauri.ts). Run with `npm run test:ui`.
import { defineConfig } from '@playwright/test';
import { QUIET } from './e2e/edge';

// another copy of the repository may have its own tests running
const PORT = Number(process.env.FM_PORT) || 4317;
// the tests work out the same times the pages show
process.env.TZ = 'Europe/Istanbul';

export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  // a build machine has four slow cores and no graphics card
  timeout: process.env.CI ? 90_000 : 30_000,
  expect: { timeout: process.env.CI ? 15_000 : 5_000 },
  // more windows than this at once and the animations being looked at stutter
  // (on a build machine one alone: a 3D page drawn by the processor leaves nothing for a second)
  workers: process.env.CI ? 1 : 8,
  reporter: process.env.CI ? [['list'], ['github']] : 'list',
  use: {
    baseURL: `http://localhost:${PORT}`,
    channel: 'msedge',
    launchOptions: { args: [QUIET] },
    colorScheme: 'dark',
    // the weather's place is guessed from it, and a build machine's is UTC
    timezoneId: 'Europe/Istanbul',
    trace: 'retain-on-failure',
  },
  webServer: {
    command: `npx vite --port ${PORT} --strictPort --bypass-lock`,
    url: `http://localhost:${PORT}/launcher.html`,
    reuseExistingServer: !process.env.CI,
    timeout: 60_000,
  },
});
