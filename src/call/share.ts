// How a shared screen is sent. A game or a film has to move without a hitch: when there is not room for everything the picture
// gets smaller, not slower. Text is the other way round. Chosen in MoonCall's settings, or while one shares.

/** `lines`: how tall the picture may be, 0 for as it is. `fps`: at most so many pictures a second. */
export type Share = { smooth: boolean; lines: 0 | 1080 | 720; fps: 30 | 60 };
export function sharing(get: (k: string) => string | null = k => localStorage.getItem(k)): Share {
  const l = get('call.shlines'), f = get('call.shfps');
  return { smooth: get('call.shkind') !== 'sharp', lines: l === '0' ? 0 : l === '720' ? 720 : 1080, fps: f === '30' ? 30 : 60 };
}

export type Plan = { rate: number; down: number; fps: number; keep: 'maintain-framerate' | 'maintain-resolution' };
/** What one friend is sent. `tall`: how tall the shared picture is; `weak`: this PC cannot keep up (0 not at all, 2 the most), so
 *  fewer pictures and then smaller ones are asked for, never fewer than thirty of a game. */
export function plan(s: Share, tall: number, helped: boolean, others: number, weak = 0): Plan {
  // everybody is sent a picture of their own, and a helper server is shared with others
  const most = helped || others > 3 ? 720 : weak > 1 ? 720 : s.lines || Infinity;
  const h = Math.min(tall || 1080, most), fps = helped || weak > 0 || others > 2 ? 30 : s.fps;
  // about a tenth of a bit for each point of each picture; text stands still and needs less
  const need = h * h * (16 / 9) * (s.smooth ? fps : 15) * 0.085;
  const rate = helped ? 900_000 : Math.round(Math.min(s.smooth ? 14_000_000 : 6_000_000, Math.max(2_500_000, need)) / Math.max(1, others - 1));
  return { rate, down: Math.max(1, (tall || h) / h), fps: s.smooth ? fps : Math.min(fps, 30), keep: s.smooth ? 'maintain-framerate' : 'maintain-resolution' };
}

/** H.264 that can hold 1080 lines at 60 pictures (level 4.2) comes before the kind that ends at 720: the graphics card makes both,
 *  and the first in the list is the one that is used. Lower is earlier. */
export function codecRank(c: { mimeType: string; sdpFmtpLine?: string }): number {
  if (c.mimeType.toLowerCase() !== 'video/h264') return 9;
  const f = c.sdpFmtpLine ?? '', level = parseInt(/profile-level-id=[0-9a-f]{4}([0-9a-f]{2})/i.exec(f)?.[1] ?? '0', 16);
  return (level >= 0x2a ? 0 : 2) + (f.includes('packetization-mode=1') ? 0 : 1);
}

/** Says from how much on the line is tried: from nothing, a game was a blur for its first ten seconds. */
export const startsAt = (sdp: string, kbit: number) => sdp.replace(/^(a=fmtp:\d+ [^\r\n]*profile-level-id=[^\r\n]*)$/gm, `$1;x-google-start-bitrate=${kbit}`);
