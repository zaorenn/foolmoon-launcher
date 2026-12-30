// Settings ▸ About: which version this is, whether a newer one is out, and the one button that
// installs it (FoolMoon closes, updates itself and comes back; no setup to click through).
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, on, type Settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { Md } from '../chat/md';
import * as i18n from '../i18n/settings/update';

export type Update = { version: string; notes: string; page: string; url: string; name: string; size: number; beta?: boolean };
export type UpdateStatus = { current: string; latest: Update | null; checking: boolean; progress: number | null; error: string; checked: number; held?: string };

const T = i18n.T[lang()];

export function useUpdate() {
  const [st, setSt] = useState<UpdateStatus | null>(null);
  useEffect(() => {
    invoke<UpdateStatus>('update_status').then(setSt, () => {});
    const un = on<UpdateStatus>('update-status', setSt);
    return () => { un.then(f => f()); };
  }, []);
  return st;
}

export function UpdateCard({ s, save, Field, Toggle }: {
  s: Settings;
  save: (n: Settings) => void;
  Field: (p: { title: string; sub?: string; children: React.ReactNode }) => React.ReactElement;
  Toggle: (p: { on: boolean; onChange: (v: boolean) => void }) => React.ReactElement;
}) {
  const st = useUpdate();
  const [busy, setBusy] = useState(false);
  if (!st) return null;
  const when = st.checked ? new Date(st.checked).toLocaleString(lang() === 'tr' ? 'tr-TR' : 'en-US', { day: 'numeric', month: 'short', hour: lang() === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' }) : '';
  const sub = st.error ? T.failed(st.error) : st.latest ? (st.latest.beta ? T.readyBeta : T.ready)(st.latest.version) : st.held ? T.held(st.held) : st.checked ? T.upToDate(when) : T.never;
  const check = () => { setBusy(true); invoke('update_check').finally(() => setBusy(false)); };
  const pct = st.progress == null ? null : Math.round(st.progress * 100);
  return (
    <>
      <Field title={T.title} sub={sub}>
        {pct != null
          ? <span className="updprog"><span className="bar"><i style={{ transform: `scaleX(${st.progress})` }} /></span><small>{pct >= 100 ? T.restarting : T.loading(pct)}{pct < 100 && <button className="link" onClick={() => invoke('job_cancel', { id: 'update' })}>{T.cancel}</button>}</small></span>
          : st.latest
            ? <button className="btn sm" onClick={() => invoke('update_install').catch(() => {})}><Ic n="down" sw={2} size={14} />{T.install(st.latest.version)}</button>
            : <button className="btn ghost sm" disabled={busy || st.checking} onClick={check}><Ic n="refresh" sw={1.8} size={14} />{busy || st.checking ? T.checking : T.check}</button>}
      </Field>
      {st.latest?.notes && (
        // the release notes are the changelog's Markdown: headings, lists and wrapped lines drawn as such
        <div className="updnotes"><b>{T.notes}</b><div className="md tight"><Md text={st.latest.notes} /></div></div>
      )}
      <Field title={T.family} sub={T.familySub}><button className="btn ghost sm" onClick={() => { invoke('family_show').catch(() => {}); }}>{T.familyOpen}</button></Field>
      <Field title={T.auto} sub={T.autoSub}><Toggle on={!s.update_off} onChange={v => save({ ...s, update_off: !v })} /></Field>
      <Field title={T.beta} sub={T.betaSub}><Toggle on={!!s.update_beta} onChange={v => save({ ...s, update_beta: v })} /></Field>
      {!s.update_beta && st.current.includes('-') && (
        <Field title={T.leaveBeta} sub={T.leaveBetaSub}><Toggle on={!!s.update_leave_beta} onChange={v => save({ ...s, update_leave_beta: v })} /></Field>
      )}
    </>
  );
}
