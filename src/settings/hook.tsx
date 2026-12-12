// Settings ▸ Keys: the keyboard hook behind the Windows key, the talk keys and snippets. How it
// is doing, its kill switch, and whether it steps aside while a game's anti-cheat runs.
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, on, type Settings } from '../ui/bridge';
import * as i18n from '../i18n/settings/hook';

export type Health = { on: boolean; user_off: boolean; game: string; drops: number; slow: number; worst_ms: number };

const T = i18n.T[lang()];

export function HookCard({ s, save, Field, Toggle }: {
  s: Settings;
  save: (n: Settings) => void;
  Field: (p: { title: string; sub?: string; children: React.ReactNode }) => React.ReactElement;
  Toggle: (p: { on: boolean; onChange: (v: boolean) => void }) => React.ReactElement;
}) {
  const [h, setH] = useState<Health | null>(null);
  useEffect(() => {
    invoke<Health>('keyboard_health').then(setH, () => {});
    const un = on<Health>('keyboard-health', setH);
    return () => { un.then(f => f()); };
  }, []);
  if (!h) return null;
  const state = h.user_off ? T.off : h.game ? T.game(h.game) : [T.ok, h.drops ? T.drops(h.drops) : '', h.slow ? T.slow(h.slow, h.worst_ms) : ''].filter(Boolean).join(' ');
  return (
    <>
      <Field title={T.title} sub={`${state} ${T.kill}`}>
        <Toggle on={!h.user_off} onChange={v => { setH({ ...h, user_off: !v, on: v && !h.game }); invoke('keyboard_off', { off: !v }).catch(() => {}); }} />
      </Field>
      {!h.user_off && <Field title={T.games} sub={T.gamesSub}><Toggle on={!!s.hook_in_games} onChange={v => save({ ...s, hook_in_games: v })} /></Field>}
    </>
  );
}
