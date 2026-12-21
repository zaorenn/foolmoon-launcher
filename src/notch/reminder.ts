/** Parses a short natural-language reminder like "20 dk mola", "1 saat kitap", "18:30 toplantı". */
export function parseReminder(raw: string, now: Date = new Date()): { duration: string; label: string } | null {
  const s = raw.trim();
  if (!s) return null;

  // Clock time: "18:30 toplantı" or "call mom 18:30"
  const clockMatch = /(?:^|\s)([01]?\d|2[0-3]):([0-5]\d)(?:\s|$)/.exec(s);
  if (clockMatch) {
    const hh = Number(clockMatch[1]);
    const mm = Number(clockMatch[2]);
    const target = new Date(now.getTime());
    target.setHours(hh, mm, 0, 0);
    if (target.getTime() <= now.getTime()) target.setDate(target.getDate() + 1);
    const secs = Math.max(60, Math.round((target.getTime() - now.getTime()) / 1000));
    const label = s.replace(clockMatch[0], ' ').replace(/\s+/g, ' ').trim();
    return { duration: `${secs}s`, label };
  }

  // Relative duration: "20 dk mola", "15m break", "2 saat kitap", "90 sn çay", "1h30m study"
  const relMatch = /(?:^|\s)(\d+(?:[.,]\d+)?)\s*(saat|sa|hour|hours|hr|hrs|h|dakika|dak|dk|min|mins|minute|minutes|m|saniye|sn|sec|secs|second|seconds|s)(?:\s|$)/i.exec(s);
  if (relMatch) {
    const num = Number(relMatch[1].replace(',', '.'));
    if (!Number.isFinite(num) || num <= 0) return null;
    const u = relMatch[2].toLowerCase();
    const mult = /^(saat|sa|hour|hours|hr|hrs|h)$/.test(u) ? 3600 : /^(saniye|sn|sec|secs|second|seconds|s)$/.test(u) ? 1 : 60;
    const secs = Math.round(num * mult);
    if (secs < 1 || secs > 7 * 86400) return null;
    const label = s.replace(relMatch[0], ' ').replace(/\s+/g, ' ').trim();
    return { duration: `${secs}s`, label };
  }

  return null;
}
