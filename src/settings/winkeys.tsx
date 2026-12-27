// Windows' own shortcuts that FoolMoon answers instead, each with a switch, and what happens to a
// picture after it was taken (src-tauri/src/combos.rs, snap/).
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, type Settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { toLuna, useLuna } from '../ui/luna';
import * as i18n from '../i18n/settings/winkeys';

const T = i18n.T[lang()];
type Switch = { id: string; keys: string[][]; on: boolean };
const ICON: Record<string, string> = { start: 'win', hold: 'win', snap: 'crop', print: 'crop', full: 'full', words: 'type', color: 'drop', film: 'cam', draw: 'pen', clip: 'clip', emoji: 'smile', files: 'folder' };

export function WinKeysCard({ s, save, Field, Toggle }: {
  s: Settings;
  save: (n: Settings) => void;
  Field: (p: { title: string; sub?: string; children: React.ReactNode }) => React.ReactElement;
  Toggle: (p: { on: boolean; onChange: (v: boolean) => void; label?: string }) => React.ReactElement;
}) {
  const [all, setAll] = useState<Switch[]>([]), luna = useLuna('replay');
  useEffect(() => { invoke<Switch[]>('win_keys').then(v => setAll(v ?? []), () => {}); }, []);
  if (!all.length) return null;
  return (
    <>
      <div className="grp">{T.title}</div>
      <p className="lead">{T.lead}</p>
      <div className="card">
        {all.map(x => {
          const on = s.win_keys?.[x.id] ?? x.on;
          const what = (T.what as Record<string, string>)[x.id] ?? x.id;
          return (
            <div className="krow" key={x.id}>
              <span className="ki"><Ic n={ICON[x.id] ?? 'keyb'} sw={1.8} size={14} /></span>
              <span className="kt">{what}</span>
              <span className="kspace" />
              <span className="wkeys">{x.keys.map((k, i) => <span className="keys" key={i}>{k.map(c => <span className="kb" key={c}>{c}</span>)}</span>)}</span>
              <Toggle label={what} on={on} onChange={v => save({ ...s, win_keys: { ...s.win_keys, [x.id]: v } })} />
            </div>
          );
        })}
      </div>
      <Field title={T.card} sub={T.cardSub}><Toggle on={!s.snap_no_card} onChange={v => save({ ...s, snap_no_card: !v })} /></Field>
      <Field title={T.replay} sub={T.replaySub}>{luna || s.replay ? <Toggle label={T.replay} on={!!s.replay && luna} onChange={v => save({ ...s, replay: v })} /> : <button className="btn" onClick={toLuna}>{T.luna}</button>}</Field>
      <Field title={T.keep} sub={T.keepSub}><Toggle on={!s.snap_no_file} onChange={v => save({ ...s, snap_no_file: !v })} /></Field>
    </>
  );
}
