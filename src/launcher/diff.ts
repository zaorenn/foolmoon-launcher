export type Part = { t: 'same' | 'out' | 'in'; s: string };

/** What was taken out of `a` and put in to make `b`, a word at a time; a line at a time where the texts are long. */
export function diff(a: string, b: string): Part[] {
  const cut = (s: string, by: RegExp) => s.match(by) ?? [];
  let x = cut(a, /\s+|[\p{L}\p{N}_]+|[^\s\p{L}\p{N}_]/gu), y = cut(b, /\s+|[\p{L}\p{N}_]+|[^\s\p{L}\p{N}_]/gu);
  let head = 0, tail = 0;
  const ends = () => {
    head = tail = 0;
    while (head < x.length && head < y.length && x[head] === y[head]) head++;
    while (tail < x.length - head && tail < y.length - head && x[x.length - 1 - tail] === y[y.length - 1 - tail]) tail++;
    return (x.length - head - tail) * (y.length - head - tail);
  };
  if (ends() > 2_000_000) { x = cut(a, /[^\n]*\n|[^\n]+$/g); y = cut(b, /[^\n]*\n|[^\n]+$/g); }
  const size = ends();
  const out: Part[] = [];
  const put = (t: Part['t'], s: string) => { if (!s) return; const l = out[out.length - 1]; if (l?.t === t) l.s += s; else out.push({ t, s }); };
  put('same', x.slice(0, head).join(''));
  const m = x.slice(head, x.length - tail), n = y.slice(head, y.length - tail);
  if (size > 2_000_000) { put('out', m.join('')); put('in', n.join('')); }
  else {
    // the longest row of words both have, counted from the end
    const w = n.length + 1, len = new Uint32Array((m.length + 1) * w);
    for (let i = m.length - 1; i >= 0; i--) for (let j = n.length - 1; j >= 0; j--) len[i * w + j] = m[i] === n[j] ? len[(i + 1) * w + j + 1] + 1 : Math.max(len[(i + 1) * w + j], len[i * w + j + 1]);
    let i = 0, j = 0;
    while (i < m.length || j < n.length) {
      if (i < m.length && j < n.length && m[i] === n[j]) { put('same', m[i]); i++; j++; }
      else if (j >= n.length || (i < m.length && len[(i + 1) * w + j] >= len[i * w + j + 1])) put('out', m[i++]);
      else put('in', n[j++]);
    }
  }
  put('same', x.slice(x.length - tail).join(''));
  return out;
}
