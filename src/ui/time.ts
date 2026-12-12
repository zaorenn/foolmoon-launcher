/**
 * How many calendar days before `now` the moment `ms` fell: 0 today, 1 yesterday. The day the
 * clocks change has 23 or 25 hours, so counting 24-hour steps put yesterday among the older days.
 */
export function daysAgo(ms: number, now: number) {
  const midnight = (t: number) => { const d = new Date(t); d.setHours(0, 0, 0, 0); return d.getTime(); };
  return Math.round((midnight(now) - midnight(ms)) / 86_400_000);
}

/**
 * When an alarm rings, written for a glance: "07:00" within a day, where the bare time can only
 * mean its next turn; the day as well further off ("Pzt 09:00"), and a week or more off the date,
 * so Monday's reminder does not read as today's.
 */
export function ringsAt(ends: number, now: number, lang: 'tr' | 'en') {
  const loc = lang === 'tr' ? 'tr-TR' : 'en-US', at = new Date(ends), ahead = ends - now, DAY = 86_400_000;
  const clock = at.toLocaleTimeString(loc, { hour: lang === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' });
  if (ahead < DAY) return clock;
  return at.toLocaleDateString(loc, ahead < 6 * DAY ? { weekday: 'short' } : { day: 'numeric', month: 'short' }) + ' ' + clock;
}
