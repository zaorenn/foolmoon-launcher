// Settings ▸ MoonAgent ▸ Permissions: what MoonAgent may do, by kind of tool (automatic, ask
// every time, or off), from a preset or one by one, and how much one task may do.
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, type Settings } from '../ui/bridge';
import * as i18n from '../i18n/settings/perms';

type Mode = '' | 'ask' | 'off';
type Group = [string, string[]];

const T = i18n.T[lang()];

const CHANGERS = ['files', 'apps', 'web', 'clipboard', 'system', 'messages', 'commands', 'memory', 'code', 'services'];
const PRESETS: Record<string, Record<string, Mode>> = {
  balanced: {},
  careful: Object.fromEntries(CHANGERS.map(g => [g, 'ask'])),
  limited: { files: 'off', commands: 'off', code: 'off', system: 'off', apps: 'ask', web: 'ask', clipboard: 'ask', messages: 'ask', memory: 'ask', services: 'ask' },
};
const same = (a: Record<string, string>, b: Record<string, string>) => {
  const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
  return [...keys].every(k => (a[k] || '') === (b[k] || ''));
};

export function PermsCard({ s, save, Field }: {
  s: Settings;
  save: (n: Settings) => void;
  Field: (p: { title: string; sub?: string; children: React.ReactNode }) => React.ReactElement;
}) {
  const [groups, setGroups] = useState<Group[]>([]);
  useEffect(() => { invoke<Group[]>('agent_tool_groups').then(setGroups, () => {}); }, []);
  const modes = s.tool_modes ?? {};
  const preset = Object.keys(PRESETS).find(p => same(PRESETS[p], modes)) ?? 'custom';
  const setMode = (g: string, m: Mode) => { const n = { ...modes }; if (m) n[g] = m; else delete n[g]; save({ ...s, tool_modes: n }); };
  return (
    <>
      <div className="grp">{T.title}</div>
      <Field title={T.preset} sub={T.presetSub}>
        <select className="sel" value={preset} onChange={e => { const p = PRESETS[e.target.value]; if (p) save({ ...s, tool_modes: { ...p } }); }}>
          <option value="balanced">{T.balanced}</option><option value="careful">{T.careful}</option><option value="limited">{T.limited}</option>
          {preset === 'custom' && <option value="custom">{T.custom}</option>}
        </select>
      </Field>
      <div className="perms" role="list">
        {groups.map(([g]) => {
          const [name, sub] = T.groups[g] ?? [g, ''];
          const m = (modes[g] ?? '') as Mode;
          return (
            <div className="perm" role="listitem" key={g}>
              <span className="pt"><b>{name}</b><small>{sub}</small></span>
              <span className="seg" role="radiogroup" aria-label={name}>
                {(['', 'ask', 'off'] as Mode[]).map(v => (
                  <button key={v || 'auto'} role="radio" aria-checked={m === v} className={m === v ? 'on' + (v === 'off' ? ' off' : '') : ''} onClick={() => setMode(g, v)}>{v === '' ? T.auto : v === 'ask' ? T.ask : T.off}</button>
                ))}
              </span>
            </div>
          );
        })}
      </div>
      <Field title={T.steps} sub={T.stepsSub}>
        <select className="sel" value={s.agent_steps || 0} onChange={e => save({ ...s, agent_steps: Number(e.target.value) })}>
          {[20, 0, 80, 150].map(n => <option key={n} value={n}>{n ? T.stepsN(n) : T.dflt(T.stepsN(40))}</option>)}
        </select>
      </Field>
      <Field title={T.minutes} sub={T.minutesSub}>
        <select className="sel" value={s.agent_minutes || 0} onChange={e => save({ ...s, agent_minutes: Number(e.target.value) })}>
          {[5, 0, 30, 60].map(n => <option key={n} value={n}>{n ? T.minutesN(n) : T.dflt(T.minutesN(15))}</option>)}
        </select>
      </Field>
    </>
  );
}
