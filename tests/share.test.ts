// How a shared screen is sent (src/call/share.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { codecRank, plan, sharing, startsAt } from '../src/call/share.ts';

const of = (m: Record<string, string> = {}) => sharing(k => m[k] ?? null);

test('unless chosen otherwise a screen is sent for games, at 1080 lines and up to 60 pictures', () => {
  assert.deepEqual(of(), { smooth: true, lines: 1080, fps: 60 });
  assert.deepEqual(of({ 'call.shkind': 'sharp', 'call.shlines': '0', 'call.shfps': '30' }), { smooth: false, lines: 0, fps: 30 });
});
test('a game gives up size, never pictures: thirty is the least that is asked for', () => {
  for (const helped of [false, true]) for (const others of [2, 3, 6]) for (const weak of [0, 1, 2]) {
    const p = plan(of(), 1440, helped, others, weak);
    assert.ok(p.fps >= 30 && p.keep === 'maintain-framerate', JSON.stringify(p));
  }
  const p = plan(of(), 1440, false, 2);
  assert.equal(p.fps, 60);
  assert.ok(Math.abs(1440 / p.down - 1080) < 1);
  assert.ok(p.rate > 8_000_000 && p.rate <= 14_000_000, String(p.rate));
  assert.ok(Math.abs(1440 / plan(of(), 1440, false, 2, 2).down - 720) < 1);
});
test('text keeps its size, and a small screen is not blown up', () => {
  assert.equal(plan(of({ 'call.shkind': 'sharp', 'call.shlines': '0' }), 2160, false, 2).down, 1);
  assert.equal(plan(of(), 768, false, 2).down, 1);
  assert.equal(plan(of(), 0, false, 2).down, 1);
});
test('a helper server is not filled up', () => assert.ok(plan(of(), 1080, true, 2).rate <= 1_000_000));
test('the kind that holds 1080 lines comes first', () => {
  const c = (id: string, mode = 1) => ({ mimeType: 'video/H264', sdpFmtpLine: `level-asymmetry-allowed=1;packetization-mode=${mode};profile-level-id=${id}` });
  const l = [{ mimeType: 'video/VP8' }, c('42001f'), c('42e034', 0), c('42e034')].sort((a, b) => codecRank(a) - codecRank(b));
  assert.deepEqual(l.map(x => (x as { sdpFmtpLine?: string }).sdpFmtpLine?.slice(-26) ?? x.mimeType), [c('42e034').sdpFmtpLine.slice(-26), c('42e034', 0).sdpFmtpLine.slice(-26), c('42001f').sdpFmtpLine.slice(-26), 'video/VP8']);
});
test('where to begin is said once for each H.264 line and nothing else is touched', () => {
  const s = 'a=fmtp:111 minptime=10;useinbandfec=1\r\na=fmtp:102 packetization-mode=1;profile-level-id=42001f\r\na=rtpmap:102 H264/90000\r\n';
  assert.equal(startsAt(s, 2500), s.replace('42001f', '42001f;x-google-start-bitrate=2500'));
});
