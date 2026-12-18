import { existsSync } from 'node:fs';
import { defineConfig } from '@playwright/test';

// Optionally point Playwright at a specific Chromium build in environments
// where the bundled browser is incompatible.
const executableFromEnv = process.env.PLAYWRIGHT_CHROMIUM_PATH;
const executablePath =
  typeof executableFromEnv === 'string' &&
  executableFromEnv.length > 0 &&
  existsSync(executableFromEnv)
    ? executableFromEnv
    : undefined;

export default defineConfig({
  testDir: './tests/browser',
  timeout: 120000,
  expect: { timeout: 20000 },
  fullyParallel: false,
  workers: 1,
  forbidOnly: !!process.env.CI,
  retries: 0,
  reporter: [['list']],
  use: {
    baseURL: 'http://localhost:48173',
    headless: true,
    viewport: { width: 1280, height: 960 },
    actionTimeout: 20000,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    launchOptions: {
      args: ['--no-sandbox', '--disable-dev-shm-usage'],
      ...(executablePath === undefined ? {} : { executablePath }),
    },
  },
  webServer: {
    command: 'node node_modules/vite/bin/vite.js preview --host localhost --port 48173 --strictPort',
    url: 'http://localhost:48173/',
    reuseExistingServer: false,
    timeout: 120000,
  },
});
