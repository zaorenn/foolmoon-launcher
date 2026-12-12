// Cards in MoonAgent's answers: products with their photos and prices, pictures that open big,
// the sources and the follow-ups, in the notch and in the conversations window.
import { deflateSync } from 'node:zlib';
import { test, expect, open } from './tauri';

/** A small real PNG, as `media_thumb` hands one back. */
function png(w: number, h: number) {
  const raw = Buffer.alloc((w * 3 + 1) * h, 0x9a);
  for (let y = 0; y < h; y++) raw[y * (w * 3 + 1)] = 0;
  const table = Array.from({ length: 256 }, (_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0; });
  const crc = (b: Buffer) => { let r = 0xffffffff; for (const x of b) r = table[(r ^ x) & 255] ^ (r >>> 8); return (r ^ 0xffffffff) >>> 0; };
  const chunk = (t: string, d: Buffer) => { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); const td = Buffer.concat([Buffer.from(t), d]); const c = Buffer.alloc(4); c.writeUInt32BE(crc(td)); return Buffer.concat([l, td, c]); };
  const ih = Buffer.alloc(13); ih.writeUInt32BE(w, 0); ih.writeUInt32BE(h, 4); ih[8] = 8; ih[9] = 2;
  return 'data:image/png;base64,' + Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ih), chunk('IDAT', deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]).toString('base64');
}

const items = [
  { name: 'Lenovo LOQ 15 i5 16GB RTX 4050', url: 'https://www.n11.com/urun/loq', image: 'https://cdn.example.com/loq.jpg', price: 38999, old: 44999, currency: 'TRY', rating: 4.6, reviews: 1240, store: 'n11.com', specs: ['RAM: 16 GB'] },
  { name: 'ASUS TUF F15 i7 RTX 3050', url: 'https://www.akakce.com/tuf', image: 'https://cdn.example.com/tuf.jpg', price: 41250, currency: 'TRY', store: 'akakce.com' },
  { name: 'MSI Thin GF63 i5 RTX 2050', url: 'https://www.example.com/thin', image: 'https://cdn.example.com/thin.jpg', price: 27499, currency: 'TRY', store: 'example.com' },
  { name: 'HP Victus 16 R7 RTX 4060', url: 'https://www.example.com/victus', image: 'https://cdn.example.com/victus.jpg', price: 52999, currency: 'TRY', store: 'example.com' },
  { name: 'Acer Nitro V15 i5 RTX 4050', url: 'https://www.example.com/nitro', image: 'https://cdn.example.com/nitro.jpg', price: 35999, currency: 'TRY', store: 'example.com' },
];
const block = (b: object) => ({ agent: 'moon', update: { sessionUpdate: 'rich_block', block: b } });
const prompts = async (w: { calls(): Promise<{ cmd: string; args: unknown }[]> }) => (await w.calls()).filter(c => c.cmd === 'agent_prompt').map(c => c.args as { agent: string; text: string });

test('products come with their photos and prices, and two picked are compared', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { media_thumb: png(64, 48), agent_prompt: { __wait: 'turn-end' } } });
  await w.emit('agent-ask', { agent: 'moon', text: 'find a gaming laptop' });
  await w.emit('acp-update', block({ type: 'products', key: 'laptop', query: 'gaming laptop', items }));
  const cards = page.locator('.rc-prod');
  await expect(cards).toHaveCount(5);
  // the photo comes through the app, small, never loaded by the window from the store
  await expect(cards.first().locator('img.rc-img')).toBeVisible();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'media_thumb').map(c => c.args)).toContainEqual({ url: items[0].image, px: 200 });
  await expect(cards.first().locator('.rc-price b')).toHaveText('₺38,999');
  await expect(cards.first().locator('.rc-off')).toHaveText('13% off');
  await expect(cards.first().locator('.rc-rate')).toContainText('4.6');
  // a card opens the store's page
  await cards.nth(1).locator('.rc-hit').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'open_target').map(c => c.args)).toContainEqual({ target: items[1].url });

  await w.emit('turn-end', 'end_turn');
  await cards.nth(0).hover();
  await cards.nth(0).locator('.rc-pick').click();
  await expect(page.locator('.rc-go')).toHaveCount(0);
  await cards.nth(2).hover();
  await cards.nth(2).locator('.rc-pick').click();
  await page.locator('.rc-go').click();
  await expect.poll(async () => (await prompts(w)).some(p => p.agent === 'moon' && p.text.includes(items[0].name) && p.text.includes(items[2].name) && p.text.includes(items[2].url) && !p.text.includes(items[1].name))).toBe(true);
  // the new question starts clean
  await expect(cards).toHaveCount(0);
});

test('a follow-up asks the agent that answered, and the sources open', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { media_thumb: png(16, 16), agent_prompt: { __wait: 'turn-end' } } });
  await w.emit('agent-ask', { agent: 'moon', text: 'what is new in rust' });
  await w.emit('acp-update', block({ type: 'sources', key: 'sources', items: [{ url: 'https://blog.rust-lang.org/2026/11/27/Rust-1.92.0/', title: 'Announcing Rust 1.92', host: 'blog.rust-lang.org' }] }));
  await w.emit('acp-update', block({ type: 'follow', key: 'follow', items: ['Summarise it in points', 'Tell me more'] }));
  await w.emit('turn-end', 'end_turn');
  await page.locator('.rc-src').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'open_target').map(c => c.args)).toContainEqual({ target: 'https://blog.rust-lang.org/2026/11/27/Rust-1.92.0/' });
  await page.locator('.rc-follow button', { hasText: 'Tell me more' }).click();
  await expect.poll(() => prompts(w)).toContainEqual({ agent: 'moon', text: 'Tell me more' });
});

test('a picture opens big over the notch, and Esc closes only the picture', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { media_thumb: png(64, 48), agent_prompt: { __wait: 'turn-end' } } });
  await w.emit('agent-ask', { agent: 'moon', text: 'show me fjords' });
  const pics = Array.from({ length: 8 }, (_, i) => ({ title: 'Fjord ' + i, image: `https://img.example.com/f${i}.jpg`, thumb: `https://tse.example.com/f${i}`, page: `https://www.example.com/fjords/${i}`, host: 'example.com' }));
  await w.emit('acp-update', block({ type: 'gallery', key: 'fjords', query: 'fjords', items: pics }));
  await w.emit('turn-end', 'end_turn');
  await w.emit('notch-hover', true);
  // the wheel over the row moves the pictures sideways and leaves the notch on MoonAgent
  const row = page.locator('.rc-row');
  await row.hover();
  await page.mouse.wheel(0, 240);
  await expect.poll(() => row.evaluate(e => e.scrollLeft)).toBeGreaterThan(0);
  await expect(page.locator('.pill.agent')).toBeVisible();

  await page.locator('.rc-shot').nth(2).click();
  await expect(page.locator('.rc-box')).toBeVisible();
  await expect(page.locator('.rc-cap b')).toHaveText('Fjord 2');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'media_thumb').map(c => c.args)).toContainEqual({ url: pics[2].image, px: 720 });
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('.rc-cap b')).toHaveText('Fjord 3');
  await page.locator('.rc-cap button', { hasText: 'Go to source' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'open_target').map(c => c.args)).toContainEqual({ target: pics[3].page });
  await page.keyboard.press('Escape');
  await expect(page.locator('.rc-box')).toHaveCount(0);
  await expect(page.locator('.pill.agent')).toBeVisible();
});

test('saved answers keep their cards in the conversations window', async ({ page }) => {
  const path = 'C:\\Users\\someone\\Desktop\\list.txt';
  const said = [
    { role: 'user', text: 'find a gaming laptop' },
    { role: 'assistant', text: 'The LOQ is the best value.', blocks: [{ type: 'products', key: 'laptop', query: 'laptop', items: items.slice(0, 3) }, { type: 'follow', key: 'follow', items: ['Find a cheaper one'] }] },
    { role: 'user', text: 'write the list to a file' },
    { role: 'assistant', text: 'Saved it on the desktop.', blocks: [{ type: 'file', key: path, path, name: 'list.txt', folder: 'C:\\Users\\someone\\Desktop', size: 1832, thumb: null }] },
    { role: 'user', text: 'show me fjords' },
    { role: 'assistant', text: 'Here they are.', blocks: [{ type: 'gallery', key: 'fjords', query: 'fjords', items: [{ title: 'Fjord', image: 'https://img.example.com/f.jpg', thumb: 'https://tse.example.com/f', page: 'https://www.example.com/f', host: 'example.com' }] }] },
  ];
  const w = await open(page, 'chat', { size: [900, 760], answers: { media_thumb: png(64, 48), moon_history: said } });
  await expect(page.locator('.rc-prod')).toHaveCount(3);
  // the wide window shows the specs the notch leaves out
  await expect(page.locator('.rc-prod').first().locator('.rc-specs')).toHaveText('RAM: 16 GB');
  const file = page.locator('.rc-file');
  await expect(file.locator('.rc-fn b')).toHaveText('list.txt');
  await expect(file.locator('.rc-fn i')).toContainText('2 KB');
  await file.getByRole('button', { name: 'Open', exact: true }).click();
  await file.getByRole('button', { name: 'Show in folder' }).click();
  await file.getByRole('button', { name: 'Add to shelf' }).click();
  await expect(file.getByRole('button', { name: 'On the shelf' })).toBeDisabled();
  const calls = await w.calls();
  expect(calls.filter(c => c.cmd === 'open_target').map(c => c.args)).toContainEqual({ target: path });
  expect(calls.filter(c => c.cmd === 'file_reveal').map(c => c.args)).toContainEqual({ path });
  expect(calls.filter(c => c.cmd === 'shelf_add').map(c => c.args)).toContainEqual({ paths: [path] });
  // a picture opens over the whole window
  await page.locator('.rc-shot').click();
  await expect(page.locator('.rc-box')).toBeVisible();
  expect(await page.locator('.rc-box').boundingBox()).toEqual({ x: 0, y: 0, width: 900, height: 760 });
  await page.keyboard.press('Escape');
  await expect(page.locator('.rc-box')).toHaveCount(0);
  // a follow-up from an old answer is asked like a typed question
  await page.locator('.rc-follow button').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'plugin:event|emit' && (c.args as { event: string }).event === 'agent-ask').map(c => (c.args as { payload: unknown }).payload)).toContainEqual({ agent: 'moon', text: 'Find a cheaper one' });
});
