// Who answers in the conversations window, and what a message carries: no drawing here, so it can be tested alone.

/** A model's name short enough for a button: without who made it and what OpenRouter adds to it. */
export function shortModel(m: string): string {
  const s = m.split(/[\\/]/).pop()!.replace(/\.gguf$/i, '').replace(/:(free|latest)$/i, '');
  return s.length > 30 ? s.slice(0, 29).trimEnd() + '…' : s;
}

export const fileName = (p: string) => p.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || p;

/** The message with what was added to it. ChatGPT is given the files themselves and told only their names. */
export const withFiles = (text: string, files: string[], word: string, namesOnly: boolean) => (files.length ? `${text}\n${word}: ${files.map(f => (namesOnly ? fileName(f) : f)).join(' · ')}` : text);

/** A message as it is drawn: the words, and the files that were added to them. */
export function partsOf(text: string): { words: string; files: string[] } {
  const m = /\n(?:Dosyalar|Files): ([^\n]+)$/.exec(text);
  return m ? { words: text.slice(0, m.index), files: m[1].split(' · ') } : { words: text, files: [] };
}

/** The models of one server for the list: those that fit `q`, the one in use first, at most `most`; and how many were left out. */
export function some(models: string[], q: string, now: string, most: number): { list: string[]; more: number } {
  const k = q.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const fit = models.filter(m => k.every(w => m.toLowerCase().includes(w)));
  const list = [...fit.filter(m => m === now), ...fit.filter(m => m !== now)];
  return { list: list.slice(0, most), more: Math.max(0, list.length - most) };
}
