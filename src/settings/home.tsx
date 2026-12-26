// Settings' first page: the desktop as it is now, ready looks one press away, how much FoolMoon may
// take of this PC, and the ten switches most people come here for. Everything else is one page further.
import { toLuna } from '../ui/luna';
import { lunaOpen } from '../ui/look';
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, type DockLook, type PhoneState, type Settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { pref, readTheme, resolveLook, type Look } from '../ui/look';
import { TEXT } from '../i18n/settings/home';
import { Toggle } from './field';
import { DeskStage, useWallpaper } from './stage';
import { PRESETS, type Preset } from './studio';
import './home.css';

type Page = 'market' | 'look' | 'notch' | 'dock' | 'widgets' | 'call' | 'devices' | 'notices' | 'voice' | 'keys' | 'general';
type Ws = { moonfilesInstalled: boolean; dock: DockLook & { enabled: boolean } };
/** How much FoolMoon may take of this PC. Hearing a wake word is never switched on by one of these. */
export const WEIGHT = {
  light: { anim: 'reduced', pet: false, widgets: false, wake: false, idle: 5 },
  mid: { anim: 'full', pet: true, widgets: false, wake: null, idle: 10 },
  full: { anim: 'full', pet: true, widgets: true, wake: null, idle: 10 },
} as const;
export type Weight = keyof typeof WEIGHT;
/** Which of the three the settings add up to, or none: then they are the user's own. */
export const weightOf = (s: Settings, look: Look): Weight | '' => (Object.keys(WEIGHT) as Weight[]).find(k => {
  const w = WEIGHT[k];
  // ("full" kept the engines for an hour once; whoever chose it then still has it)
  const idle = (s.engines_idle || 10) === w.idle || (k === 'full' && s.engines_idle === 60);
  return look.anim === w.anim && !s.pet_off === w.pet && !!s.widgets === w.widgets && (w.wake === null || !!s.wake_word === w.wake) && idle;
}) ?? '';

export function Home({ L, s, setS, save, look, upd, theme, pickTheme, winkey, setWinkey, go, flash }: {
  L: 'tr' | 'en'; s: Settings; setS: (s: Settings) => void; save: (s: Settings) => unknown; look: Look; upd: (p: Partial<Look>) => void;
  theme: string; pickTheme: (v: string) => Promise<void>; winkey: boolean; setWinkey: (v: boolean) => void; go: (p: Page) => void; flash: (t: string, bad?: boolean) => void;
}) {
  const T = TEXT[L], wall = useWallpaper();
  const [ws, setWs] = useState<Ws | null>(null);
  const [mb, setMb] = useState<number | null>(null);
  const [phones, setPhones] = useState<{ n: number; here: number } | null>(null);
  useEffect(() => {
    invoke<Ws | null>('winshell_status').then(v => { if (v?.dock) setWs(v); }, () => {});
    invoke<PhoneState | null>('phone_state').then(p => { if (p?.on) setPhones({ n: p.devices.length, here: p.devices.filter(d => d.here).length }); }, () => {});
    const ask = () => invoke<{ parts: { kind: string; mb: number }[] } | null>('resources').then(u => { if (u?.parts) setMb(u.parts.filter(p => p.kind === 'app' || p.kind === 'windows').reduce((n, p) => n + p.mb, 0)); }, () => {});
    ask();
    const id = window.setInterval(() => { if (!document.hidden) ask(); }, 5000);
    return () => clearInterval(id);
  }, []);
  const now = weightOf(s, look);
  const weigh = (k: Weight) => {
    const w = WEIGHT[k];
    upd({ anim: w.anim });
    if (!s.pet_off !== w.pet) invoke('pet_show', { on: w.pet }).catch(() => {});
    if (!!s.widgets !== w.widgets) invoke('widgets_show', { on: w.widgets }).catch(() => {});
    save({ ...s, pet_off: !w.pet, widgets: w.widgets, engines_idle: w.idle, ...(w.wake === null ? {} : { wake_word: w.wake }) });
  };
  const wear = async (p: Preset) => { if (p.look.material === 'grain' && !lunaOpen()) { toLuna(); return; } await pickTheme(p.base); upd(p.look); };
  const worn = (p: Preset) => theme === p.base && look.material === p.look.material && (look.accent || '') === (p.look.accent || '') && (look.stone || '') === (p.look.stone || '');
  const dock = (on: boolean) => { if (ws) setWs({ ...ws, dock: { ...ws.dock, enabled: on } }); invoke<Ws>('winshell_set_dock', { patch: { enabled: on } }).then(setWs, e => { flash(String(e), true); invoke<Ws>('winshell_status').then(setWs, () => {}); }); };
  const call = (on: boolean) => { setS({ ...s, call: on }); invoke('call_switch', { on }).catch(() => { setS({ ...s, call: !on }); flash(T.callFail, true); }); };
  const tile = (icon: string, title: string, sub: string, on: boolean | null, change: (v: boolean) => void, page: Page, off = false) => (
    <div className={'hm-t' + (on ? ' on' : '')} key={title}>
      <button className="hm-go" onClick={() => go(page)} title={T.more(title)}><span className="hm-i"><Ic n={icon} sw={1.8} size={18} /></span><span className="hm-w"><b>{title}</b><small>{sub}</small></span></button>
      {on === null ? <button className="btn ghost sm" onClick={() => go(page)}>{T.set}</button> : <span className={off ? 'hm-off' : undefined}><Toggle on={on} label={title} onChange={v => { if (!off) change(v); }} /></span>}
    </div>
  );
  return (
    <div className="home">
      <section className="hm-top">
        <button className="hm-desk" onClick={() => go('market')} aria-label={T.change}>
          <DeskStage look={look} theme={readTheme(theme)} dock={ws?.dock ?? {} as DockLook} wallpaper={wall} />
          <span className="hm-chg"><Ic n="palette" sw={1.8} size={15} />{T.change}</span>
        </button>
        <div className="hm-side">
          <div className="hm-looks" role="group" aria-label={T.looks}>
            {PRESETS.map(p => { const c = resolveLook(p.look, p.base); return <button key={p.id} className={worn(p) ? 'on' : ''} aria-pressed={worn(p)} title={p.name} aria-label={p.name} onClick={() => wear(p)} style={{ ['--a' as string]: c.acc, ['--b' as string]: c.stone }}><i /></button>; })}
          </div>
          <div className="hm-wt">
            <div className="hm-wh"><b>{T.weight}</b>{mb !== null && <small>{T.uses(mb)}</small>}</div>
            <div className="seg" role="radiogroup" aria-label={T.weight}>{(['light', 'mid', 'full'] as Weight[]).map(k => <button key={k} role="radio" aria-checked={now === k} className={now === k ? 'on' : ''} onClick={() => weigh(k)}>{T.w[k]}</button>)}</div>
            <p key={now || 'own'}>{T.wSub[now || 'own']}</p>
          </div>
        </div>
      </section>
      <section className="hm-grid" aria-label={T.often}>
        {tile('win', T.win, T.winSub, winkey, v => { setWinkey(v); api.winkey(v); pref.set('winkey', v ? '1' : '0'); }, 'keys')}
        {tile('dock', T.dock, ws && !ws.moonfilesInstalled ? T.dockNeeds : T.dockSub, ws ? ws.dock.enabled : false, dock, 'dock', !ws || (!ws.moonfilesInstalled && !ws.dock.enabled))}
        {tile('app', T.widgets, T.widgetsSub, !!s.widgets, v => { setS({ ...s, widgets: v }); invoke('widgets_show', { on: v }).catch(() => {}); }, 'widgets')}
        {tile('chats', T.msgs, T.msgsSub, !!s.msg_watch, v => save({ ...s, msg_watch: v }), 'notices')}
        {tile('mobile', T.phone, phones?.n ? T.phoneHas(phones.here, phones.n) : T.phoneSub, null, () => {}, 'devices')}
        {tile('phone', T.call, T.callSub, !!s.call, call, 'call')}
        {tile('ear', T.wake, T.wakeSub, !!s.wake_word, v => save({ ...s, wake_word: v }), 'voice')}
        {tile('moon', T.pet, T.petSub, !s.pet_off, v => { setS({ ...s, pet_off: !v }); invoke('pet_show', { on: v }).catch(() => {}); }, 'look')}
        {tile('vol', T.sounds, T.soundsSub, look.sounds, v => { upd({ sounds: v }); invoke('set_sounds', { on: v }).catch(() => {}); }, 'notch')}
        {tile('power', T.start, T.startSub, s.autostart, v => save({ ...s, autostart: v }), 'general')}
      </section>
    </div>
  );
}
