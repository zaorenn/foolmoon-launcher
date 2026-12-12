// FoolMoon's own music player: the script it runs in its hidden YouTube page, tried on stand-in
// pages so nothing is fetched from the web.
import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';

const SCRIPT = readFileSync('src-tauri/src/player.rs', 'utf8').split('const SCRIPT: &str = r#"')[1].split('"#;')[0];

test('a YouTube consent page is refused whatever its language, by the form that refuses', async ({ page }) => {
  const posted: string[] = [];
  await page.route('https://consent.youtube.com/**', async r => {
    if (r.request().method() === 'POST') {
      posted.push(r.request().postData() ?? '');
      return r.fulfill({ body: 'saved' });
    }
    await r.fulfill({
      contentType: 'text/html',
      body: `<form action="/save" method="POST"><input type="hidden" name="set_eom" value="false"><button>Accetta tutto</button></form>
             <form action="/save" method="POST"><input type="hidden" name="set_eom" value="true"><button>Rifiuta tutto</button></form>`,
    });
  });
  await page.addInitScript(SCRIPT);
  await page.goto('https://consent.youtube.com/m?continue=x');
  await expect.poll(() => posted.length, { timeout: 5000 }).toBeGreaterThan(0);
  expect(posted[0]).toContain('set_eom=true');
});

test('a cookie wall on YouTube itself is refused by its words, and nothing is accepted', async ({ page }) => {
  await page.route('https://www.youtube.com/**', r =>
    r.fulfill({ contentType: 'text/html', body: `<button onclick="document.body.dataset.r=1">Rechazar todo</button><button onclick="document.body.dataset.a=1">Aceptar todo</button>` }),
  );
  await page.addInitScript(SCRIPT);
  await page.goto('https://www.youtube.com/watch?v=abc');
  await expect(page.locator('body')).toHaveAttribute('data-r', '1', { timeout: 5000 });
  await expect(page.locator('body')).not.toHaveAttribute('data-a', '1');
});

test('the page reports what it plays through its title, and stays out of other sites', async ({ page }) => {
  await page.route('https://www.youtube.com/**', r =>
    r.fulfill({ contentType: 'text/html; charset=utf-8', body: `<h1 class="title">Gel Gör Beni Aşk Neyledi</h1><div class="ytp-caption-segment">[Müzik]</div>` }),
  );
  await page.route('https://example.com/**', r => r.fulfill({ contentType: 'text/html', body: '<title>Example</title>' }));
  await page.addInitScript(SCRIPT);
  await page.goto('https://www.youtube.com/watch?v=abc');
  await expect.poll(() => page.title(), { timeout: 5000 }).toMatch(/^fm:/);
  const r = JSON.parse((await page.title()).slice(3));
  expect(r).toMatchObject({ p: false, ad: false, title: 'Gel Gör Beni Aşk Neyledi', url: 'https://www.youtube.com/watch?v=abc' });
  await page.goto('https://example.com/');
  await page.waitForTimeout(1000);
  expect(await page.title()).toBe('Example');
});
