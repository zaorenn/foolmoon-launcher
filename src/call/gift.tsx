// What friends give each other besides words and files: a look on a small desktop, a widget as it
// will hang there, an hour of quiet to sit through together. Seen here, tried in Settings.
import { useEffect, useState } from 'react';
import { timers, youtube } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { LOOK, type Look } from '../ui/look';
import { type Entry, peek } from '../settings/entry';
import { tryOut } from '../settings/try';
import { DeskStage, useWallpaper } from '../settings/stage';
import { decode, SIZES } from '../widgets/spec';
import { WidgetView } from '../widgets/view';
import { ask, type Gift, T } from './parts';
import { PollCard } from './poll';
import { VoiceCard } from './voice';
import './gift.css';

export function LookView({ code }: { code: string }) {
  const [e, setE] = useState<Entry | null | undefined>(undefined);
  const wall = useWallpaper();
  useEffect(() => { let on = true; peek(code).then(x => { if (on) setE(x); }); return () => { on = false; }; }, [code]);
  if (e === null) return <span className="gf-bad"><Ic n="alert" size={18} />{T.gBad}</span>;
  return <span className="gf-look">{e && <DeskStage look={{ ...LOOK, ...e.look } as Look} theme={e.theme} dock={e.dock ?? {} as never} wallpaper={wall} />}</span>;
}
export function WidgetPic({ code, width = 220, height = 124 }: { code: string; width?: number; height?: number }) {
  const spec = decode(code), wall = useWallpaper();
  if (!spec) return <span className="gf-bad"><Ic n="alert" size={18} />{T.gBad}</span>;
  const [w, h] = SIZES[spec.size];
  return <span className="gf-wid" style={wall ? { backgroundImage: `url("${wall}")` } : undefined}><WidgetView spec={spec} z={Math.min(1, (width - 24) / w, (height - 16) / h)} /></span>;
}

/** Sits down with them for what is left of it. */
export async function sit(until: number) {
  const secs = Math.round((until - Date.now()) / 1000);
  if (secs < 60) return false;
  await timers.start(`${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, '0')}`, T.focusLabel);
  return true;
}

/** Plays a song a friend sent, here, with more like it after it. */
export async function playSong(code: string) {
  let id = code.startsWith('yt:') ? code.slice(3) : '';
  if (!id && code.startsWith('q:')) id = (await youtube.search(decodeURIComponent(code.slice(2)), 1))[0]?.id ?? '';
  if (!id) throw 'nothing';
  await youtube.playNow(id, true);
}
function SongCard({ g }: { g: Gift }) {
  const [on, setOn] = useState<'' | 'wait' | 'plays' | 'bad'>('');
  const [a, ...b] = g.name.split(' · ');
  const go = () => { setOn('wait'); playSong(g.code).then(() => setOn('plays'), () => setOn('bad')); };
  return (
    <div className={'gift g-song' + (on === 'plays' ? ' on' : '')}>
      <span className="gf-disc"><Ic n="note" sw={2} size={18} /></span>
      <span className="gf-t"><small>{T.gSong}</small><b title={a}>{a}</b><small title={b.join(' · ')}>{on === 'bad' ? T.hState.missing : b.join(' · ')}</small></span>
      <button className="act main" disabled={on === 'wait'} onClick={go}><Ic n="play" sw={2} size={13} />{T.gPlay}</button>
    </div>
  );
}

export function GiftCard({ g, conv, id, mine, me, react, name }: { g: Gift; conv: string; id: string; mine: boolean; me: string; react?: Record<string, string>; name: (id: string) => string }) {
  const [, tick] = useState(0);
  const until = Number(g.code), focus = g.kind === 'focus', left = Math.ceil((until - Date.now()) / 60_000), on = focus && left > 0, joined = !!react?.[me];
  useEffect(() => { if (!on) return; const t = setInterval(() => tick(n => n + 1), 20_000); return () => clearInterval(t); }, [on]);
  if (g.kind === 'song') return <SongCard g={g} />;
  if (g.kind === 'voice') return <VoiceCard g={g} />;
  if (g.kind === 'poll') return <PollCard {...{ g, conv, id, me, react, name }} />;
  const join = () => { sit(until).then(ok => { if (ok) ask({ do: 'react', conv, id, emoji: '🌙' }).catch(() => {}); }, () => {}); };
  const with_ = Object.keys(react ?? {}).length;
  return (
    <div className={'gift g-' + g.kind + (on ? ' on' : '')}>
      {g.kind === 'look' ? <LookView code={g.code} /> : g.kind === 'widget' ? <WidgetPic code={g.code} width={300} height={170} /> : <span className="gf-moon" style={{ ['--k' as string]: on ? 1 : 0 }}><i /><b>{on ? left : <Ic n="check" sw={2} size={22} />}</b><small>{on ? T.gMin : ''}</small></span>}
      <span className="gf-t"><small>{focus ? T.gFocus : g.kind === 'look' ? T.gLook : T.gWidget}</small><b>{g.name}</b>{focus && <small>{on ? T.gWith(with_ + 1) : T.gOver}</small>}</span>
      {focus ? on && !mine && !joined && <button className="act main" onClick={join}>{T.gJoin}</button> : <button className="act main" onClick={() => tryOut({ kind: g.kind as 'look' | 'widget', code: g.code })}>{T.gTry}</button>}
    </div>
  );
}
