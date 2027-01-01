// The cheat sheet: "?" in the launcher, F1, or the Shortcuts and Tips command. Every key FoolMoon
// answers to, with the user's own choices (talk key, clipboard and notch shortcuts) instead of the
// defaults, and things to type, which go straight into the search when picked.
import { useEffect, useMemo, useRef, useState } from 'react';
import { lang, settings, type Settings } from '../../ui/bridge';
import { loose } from '../../ui/text';
import { Ic } from '../../ui/icons';
import * as i18n from '../../i18n/launcher/views/help';

type Row = { keys?: string[]; type?: string; what: string };
type Sec = { title: string; rows: Row[] };

const L = lang();
const T = i18n.T[L];

/** "RightAlt" → "Right Alt"; F-keys and the rest as they are. */
function keyName(k: string) {
  if (!k || k === 'RightAlt') return T.rightAlt;
  if (k === 'RightCtrl') return T.rightCtrl;
  return k.replace(/([a-z])([A-Z])/g, '$1 $2');
}

function sections(s: Settings | null): Sec[] {
  const talk = keyName(s?.dict_key ?? '');
  const agentKey = s?.agent_key ? keyName(s.agent_key) : '';
  const clip = s?.hotkeys?.clip ?? 'Ctrl+Shift+V';
  const notch = s?.hotkeys?.notch;
  // the screen and selection commands have no key until one is given; a given one is listed
  const own = (id: string, what: string) => (s?.hotkeys?.[id] ? [{ keys: s.hotkeys[id].split('+'), what }] : []);
  const split = (combo: string) => combo.split('+');
  // with the keyboard hook switched off the Win key and the held keys go to Windows as they are
  const hook = !s?.hook_off;
  return [
    {
      title: T.sec.launcher,
      rows: [
        hook ? { keys: ['Win'], what: T.win } : { keys: ['Ctrl', 'Alt', 'Shift', 'F12'], what: T.hookOff },
        { keys: ['Alt', 'Space'], what: T.open },
        { keys: ['↵'], what: T.run },
        { keys: ['Ctrl', 'K'], what: T.acts },
        { keys: ['Alt', '1…9'], what: T.nth },
        { keys: ['Ctrl', 'M'], what: T.menu },
        { keys: ['Tab'], what: T.ask },
        { keys: ['Ctrl', ','], what: T.settings },
        { keys: ['Esc'], what: T.esc },
        { keys: ['?'], what: T.help },
      ],
    },
    {
      title: T.sec.type,
      rows: [
        { type: '5 km to mi', what: T.units },
        { type: '100 usd to try', what: T.money },
        { type: 'time in tokyo', what: T.clock },
        { type: T.daysEx, what: T.days },
        { type: '150+20%', what: T.calc },
        { type: T.shareEx, what: T.share },
        { type: 'sqrt(16)', what: T.fn },
        { type: 'y = x^2', what: T.graph },
        { type: T.watchEx, what: T.watch },
        { type: T.luckEx, what: T.luck },
        { type: 'timer 10m tea', what: T.timer },
        { type: 'focus 25', what: T.focus },
        { type: 'todo buy milk', what: T.todo },
        { type: T.palEx, what: T.pal },
        { type: 'note ', what: T.note },
        { type: 'vol 40', what: T.vol },
        { type: T.fixWord, what: T.fix },
        { type: 'port 3000', what: T.port },
        { type: 'uuid', what: T.dev },
        { type: 'notes', what: T.notes },
        { type: 'lens', what: T.lens },
        { type: 'moon live', what: T.live },
      ],
    },
    {
      title: T.sec.voice,
      rows: [
        ...(hook ? [
          { keys: [T.hold(talk)], what: T.dictate },
          { keys: agentKey ? [T.hold(agentKey)] : ['Shift', T.hold(talk)], what: T.askVoice },
          { keys: ['Alt', 'Space', T.hold('Space')], what: T.space },
        ] : []),
        ...(s?.wake_word ? [{ type: 'Hey Moon', what: T.wake }, { type: T.liveSay, what: T.liveVoice }] : []),
      ],
    },
    {
      title: T.sec.agent,
      rows: [
        { type: T.say.pause, what: T.pause },
        { type: T.say.remind, what: T.remind },
        { type: T.say.move, what: T.move },
        { keys: ['Ctrl', 'Z'], what: T.undo },
      ],
    },
    {
      title: T.sec.more,
      rows: [
        { keys: split(clip), what: T.clip },
        ...own('lens', T.lens),
        ...own('live', T.live),
        ...own('text', T.text),
        ...(notch ? [{ keys: split(notch), what: T.notch }] : []),
        ...(hook ? [{ keys: ['Ctrl', 'Alt', 'Shift', 'F12'], what: T.hook }] : []),
      ],
    },
  ];
}

export function HelpView({ onBack, onTry }: { onBack: () => void; onTry: (text: string) => void }) {
  const [q, setQ] = useState('');
  const [s, setS] = useState<Settings | null>(null);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => { settings.get().then(setS, () => {}); }, []);
  const shown = useMemo(() => {
    const words = loose(q.trim()).split(/\s+/).filter(Boolean);
    return sections(s)
      .map(sec => ({ ...sec, rows: sec.rows.filter(r => { const hay = loose(`${sec.title} ${(r.keys ?? []).join(' ')} ${r.type ?? ''} ${r.what}`); return words.every(w => hay.includes(w)); }) }))
      .filter(sec => sec.rows.length);
  }, [q, s]);
  const key = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') { e.preventDefault(); if (q) setQ(''); else onBack(); }
  };
  return (
    <div className="lch slab rimmed help" onKeyDown={key}>
      <div className="sbar">
        <button type="button" className="bk" onClick={onBack} aria-label={T.back} title={T.back}><Ic n="back" sw={2} /></button>
        <span className="chip"><Ic n="keyb" sw={1.8} />{T.title}</span>
        <input ref={input} autoFocus value={q} placeholder={T.ph} spellCheck={false} onChange={e => setQ(e.target.value)} />
      </div>
      <div className="list hbody">
        {shown.map(sec => (
          <section key={sec.title}>
            <div className="sec">{sec.title}</div>
            {sec.rows.map((r, i) => (
              <div className="hrow" key={i}>
                <span className="hk">
                  {r.keys?.map((k, j) => <span key={j} className="kb">{k}</span>)}
                  {r.type && <button type="button" className="htype" title={T.tryIt} onClick={() => onTry(r.type!)}>{r.type.trim() || r.type}</button>}
                </span>
                <span className="hw">{r.what}</span>
              </div>
            ))}
          </section>
        ))}
        {!shown.length && <p className="hnone">{T.none}</p>}
      </div>
    </div>
  );
}
