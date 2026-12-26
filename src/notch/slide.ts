/** How far a line `w` wide goes to the left in a room of `room`, so that the word from `from` to `to` is near the middle. Pure. */
export function slideOf(w: number, room: number, from: number, to: number): number {
  if (w <= room) return 0;
  return Math.round(Math.min(w - room, Math.max(0, (from + to) / 2 - room / 2)));
}
