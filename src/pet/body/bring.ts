// A 3D character comes into the studio: chosen, or dropped on the window; the pictures that lie beside an FBX come along (src-tauri/src/pet.rs).
import { useEffect, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';

export const isFigure = (path: string) => /\.(vrm|glb|fbx)$/i.test(path);
/** Chosen (true) or dropped (where it lies). A new one each time, so that the same file can come twice. */
export type Bring = { path?: string };

/** The files, the character first; empty when nothing was chosen. */
export async function brought({ path }: Bring): Promise<{ name: string; data: ArrayBuffer }[]> {
  const b = new Uint8Array(await invoke<ArrayBuffer>('pet_bring', { path: path ?? null }));
  if (b.length < 4) return [];
  const long = new DataView(b.buffer, b.byteOffset).getUint32(0, true), list = JSON.parse(new TextDecoder().decode(b.subarray(4, 4 + long))) as [string, number][];
  let at = 4 + long;
  return list.map(([name, n]) => ({ name, data: b.slice(at, (at += n)).buffer }));
}

/** A character dropped anywhere on the window, while `on`. */
export function useFigureDrop(on: boolean, then: (b: Bring) => void) {
  const go = useRef(then); go.current = then;
  useEffect(() => {
    if (!on) return;
    const un = getCurrentWebview().onDragDropEvent(e => { const p = e.payload.type === 'drop' && e.payload.paths.find(isFigure); if (p) go.current({ path: p }); });
    return () => { un.then(f => f()); };
  }, [on]);
}
