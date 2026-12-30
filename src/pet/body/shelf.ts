// Figures of the person's own (a VRM or GLB file), kept on this PC only: they never go into a pack.
const open = () => new Promise<IDBDatabase>((ok, no) => { const r = indexedDB.open('fm-figures', 1); r.onupgradeneeded = () => r.result.createObjectStore('files'); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
const ask = async <T,>(mode: IDBTransactionMode, what: (s: IDBObjectStore) => IDBRequest<T>) => { const db = await open(); try { return await new Promise<T>((ok, no) => { const t = db.transaction('files', mode), r = what(t.objectStore('files')); t.oncomplete = () => ok(r.result); t.onerror = t.onabort = () => no(t.error); }); } finally { db.close(); } };

export const figure = async (id: string): Promise<ArrayBuffer> => { const b = await ask('readonly', s => s.get(id) as IDBRequest<ArrayBuffer | undefined>); if (!b) throw new Error('no figure'); return b; };
/** Keeps it under a short name (a pack's words are at most twelve letters). */
export async function shelve(b: ArrayBuffer): Promise<string> { const id = Array.from(crypto.getRandomValues(new Uint8Array(5)), x => x.toString(16).padStart(2, '0')).join(''); await ask('readwrite', s => s.put(b, id)); return id; }
export const unshelve = (id: string) => ask('readwrite', s => s.delete(id));
