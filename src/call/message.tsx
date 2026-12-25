// One message: whose it is on the left, what it says beside it, and what can be done with it over
// its right corner. Messages of one person that follow each other stand under one name.
import { memo, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { GiftCard } from './gift';
import { LinkCard } from './extra';
import { First, Name } from './tags';
import { ask, brief, clock, Face, type FileInfo, Hold, M, type Move, type Msg, pace, say, shortDay, size, T } from './parts';

const EMOJI = ['👍', '❤️', '😂', '😮', '😢', '🙏'];
/** Addresses in a message open in the browser, whole and as they were written. */
function Words({ text }: { text: string }) {
  return <>{text.split(/(https?:\/\/[^\s<>"']+[^\s<>"'.,;:!?)\]])/g).map((p, i) => (i % 2 ? <button key={i} type="button" className="lnk" onClick={() => invoke('open_link', { target: p }).catch(() => {})}>{p}</button> : p))}</>;
}
/** A message that is nothing but a few emoji is set large. */
const onlyEmoji = (t: string) => t.length <= 24 && /^(?:[\p{Extended_Pictographic}\u200d\ufe0f\u{1f3fb}-\u{1f3ff}]|\s)+$/u.test(t);

export const LOOKS = /\.(png|jpe?g|webp|bmp|gif|heic|avif|mp4|mov|mkv|webm)$/i;
const FILM = /\.(mp4|mov|mkv|webm)$/i;
/** A photo or a film that is on this PC, small; a press opens it. */
export function Pic({ path, name }: { path: string; name: string }) {
  const [src, set] = useState('');
  useEffect(() => { let on = true; invoke<string | null>('call_thumb', { path }).then(s => { if (on && s) set(s); }, () => {}); return () => { on = false; }; }, [path]);
  if (!src) return null;
  return <button type="button" className="pic" title={T.fOpen} aria-label={`${T.fOpen}: ${name}`} onClick={() => api.open(path).catch(() => {})}><img src={src} alt="" draggable={false} />{FILM.test(name) && <i><Ic n="play" size={18} /></i>}</button>;
}

function FileCard({ m, conv, mine, moving }: { m: Msg; conv: string; mine: boolean; moving?: Move }) {
  const f = m.file as FileInfo, there = f.path && (mine || f.way === 'done') ? f.path : '';
  const [bad, setBad] = useState('');
  const take = () => { setBad(''); ask({ do: 'take', conv, id: m.id }).catch(e => setBad(say(e))); };
  const stop = () => ask({ do: 'cancel', conv, id: m.id }).catch(() => {});
  const everyone = mine && !!m.to?.length && f.taken?.length === m.to.length;
  const st = moving ? pace(moving) : mine ? (everyone ? T.fSent : f.way === 'refused' ? T.fRefused : T.fOffered) : { offered: '', asked: T.fAsked, done: T.fDone, refused: T.fRefused, stopped: T.fStopped, failed: T.fFailed }[f.way];
  return (
    <div className={'file' + (f.danger ? ' danger' : '')}>
      {there && LOOKS.test(f.name) && <Pic path={there} name={f.name} />}
      <span className="fi"><Ic n={f.danger ? 'alert' : 'doc'} size={20} /></span>
      <div className="ft"><b title={f.name}>{f.name}</b><small>{size(f.size)}{st && ' · ' + st}</small></div>
      {!mine && f.danger && f.way !== 'done' && <p className="warn">{T.fDanger}</p>}
      {moving && <div className="prog" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round((moving.at / moving.size) * 100)}><i style={{ transform: `scaleX(${moving.at / moving.size})` }} /></div>}
      <div className="fa">
        {!mine && !moving && f.way === 'offered' && (f.danger ? <Hold label={T.fHold} holding={T.fHolding} onDone={take} /> : <button className="act main" onClick={take}><Ic n="down" size={15} />{T.fTake}</button>)}
        {!mine && !moving && f.way === 'offered' && <button className="act" onClick={stop}>{T.fNo}</button>}
        {!mine && !moving && (f.way === 'stopped' || f.way === 'failed') && <button className="act" onClick={take}>{T.fGo}</button>}
        {(moving || (!mine && f.way === 'asked')) && <button className="act" onClick={stop}>{T.fCancel}</button>}
        {there && !f.danger && <button className="act" onClick={() => api.open(there).catch(() => setBad(T.e.missing))}>{T.fOpen}</button>}
        {there && <button className="act" onClick={() => api.reveal(there).catch(() => setBad(T.e.missing))}>{T.fShow}</button>}
      </div>
      {bad && <p className="bad" role="alert">{bad}</p>}
    </div>
  );
}

export type Shown = { m: Msg; conv: string; who: { id: string; name: string; hue: number; on: boolean }; head: boolean; when: string; reTo?: { who: string; hue: number; text: string }; moving?: Move; me: string; note?: string; name: (id: string) => string; onReply: (m: Msg) => void; onEdit: (m: Msg) => void; onForward: (m: Msg) => void; onReport: (m: Msg) => void; onGo: (id: string) => void };

export const Message = memo(function Message({ m, conv, who, head, when, reTo, moving, me, note, name, onReply, onEdit, onForward, onReport, onGo }: Shown) {
  const mine = !m.from;
  const [pick, setPick] = useState(false);
  const [more, setMore] = useState<'' | 'dn' | 'up'>('');
  if (m.call) {
    const talked = m.call.kind === 'talked', fade = m.call.kind === 'fade';
    return <div className={'line-note' + (talked ? ' ok' : fade ? ' calm' : '')}><i><Ic n={talked ? 'phone' : fade ? 'timer' : 'hang'} size={15} /></i><span>{brief(m)}</span><time>{clock(m.at)}</time></div>;
  }
  const poll = m.gift?.kind === 'poll';
  const did = Object.entries(m.react ?? {});
  const count = did.reduce<Record<string, string[]>>((a, [id, e]) => { (a[e] ??= []).push(id); return a; }, {});
  const react = (e: string) => { setPick(false); ask({ do: 'react', conv, id: m.id, emoji: m.react?.[me] === e ? '' : e }).catch(() => {}); };
  const can = !!m.text && !m.gift && !m.file;
  const item = (icon: string, t: string, go: () => void, c = '') => <button type="button" role="menuitem" className={c} onClick={() => { setMore(''); go(); }}><Ic n={icon} size={15} />{t}</button>;
  return (
    <div className={'m' + (mine ? ' mine' : '') + (head ? ' head' : '') + (pick || more ? ' open' : '')} id={'m-' + m.id}>
      {reTo && <button type="button" className="quote" onClick={() => onGo(m.re!)}><b style={{ ['--hue' as string]: reTo.hue }}>{reTo.who}</b><span>{reTo.text}</span></button>}
      <span className="mav">{head ? <Face who={who.id} hue={who.hue} on={who.on} size={40} /> : <time>{clock(m.at)}</time>}</span>
      <div className="mb">
        {head && <div className="mh"><Name who={who.id} hue={who.hue}>{who.name}</Name><First who={who.id} /><time>{when}</time></div>}
        <div className={'bub' + (m.gone ? ' gone' : '') + (m.text && !m.gone && onlyEmoji(m.text) ? ' jumbo' : '')}>
          {m.fwd && !m.gone && <span className="fwd"><Ic n="send" size={11} />{M.fwd}</span>}
          {m.pin && !m.gone && <span className="pinm" title={T.pinned}><Ic n="pin" size={11} /></span>}
          {m.gone ? T.gone : m.gift ? <GiftCard g={m.gift} conv={conv} id={m.id} mine={mine} me={me} react={m.react} name={name} /> : m.file ? <FileCard m={m} conv={conv} mine={mine} moving={moving} /> : <Words text={m.text ?? ''} />}
          {!m.gone && (!!m.edited || !!m.until) && <small className="mrk">{!!m.until && <span title={M.goesAt(`${shortDay(m.until)} ${clock(m.until)}`)}><Ic n="timer" size={11} /></span>}{!!m.edited && M.edited}</small>}
          {!m.gone && m.link && !!m.text?.includes(m.link.url) && <LinkCard l={m.link} />}
        </div>
        {did.length > 0 && !poll && <div className="did">{Object.entries(count).map(([e, ids]) => <button key={e} className={ids.includes(me) ? 'on' : ''} title={ids.map(i => (i === me ? T.you : name(i))).join(', ')} onClick={() => react(e)}>{e}<b>{ids.length}</b></button>)}</div>}
        {note && <small className="rcpt">{note}</small>}
      </div>
      {!m.gone && (
        <span className="mt" onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) { setPick(false); setMore(''); } }} onKeyDown={e => { if (e.key === 'Escape' && more) { e.stopPropagation(); setMore(''); e.currentTarget.querySelector<HTMLElement>('[aria-haspopup]')?.focus(); } }}>
          {!poll && <button title={T.react} aria-label={T.react} aria-expanded={pick} onClick={() => { setMore(''); setPick(p => !p); }}><Ic n="smile" size={17} /></button>}
          <button title={T.reply} aria-label={T.reply} onClick={() => onReply(m)}><Ic n="answer" size={17} /></button>
          {mine && can && <button title={M.edit} aria-label={M.edit} onClick={() => onEdit(m)}><Ic n="pen" size={16} /></button>}
          <button title={M.more} aria-label={M.more} aria-haspopup="menu" aria-expanded={!!more} onClick={e => { setPick(false); const low = e.currentTarget.getBoundingClientRect().bottom + 230 > innerHeight; setMore(x => (x ? '' : low ? 'up' : 'dn')); }}><Ic n="more" size={16} /></button>
          {more && <span className={'mmenu ' + more} role="menu" aria-label={M.more}>
            {(!m.file || m.file.path) && item('send', M.forward, () => onForward(m))}
            {item('pin', m.pin ? T.unpin : T.pin, () => { ask({ do: 'pin', conv, id: m.id, on: !m.pin }).catch(() => {}); })}
            {m.text && !m.gift && item('copy', T.copy, () => { navigator.clipboard.writeText(m.text!).catch(() => {}); })}
            {!mine && item('alert', M.report, () => onReport(m))}
            {item('trash', mine ? T.takeBack : T.hide, () => { ask({ do: 'take-back', conv, id: m.id }).catch(() => {}); }, 'del')}
          </span>}
          {pick && <span className="emo" role="group" aria-label={T.react}>{EMOJI.map(e => <button key={e} className={m.react?.[me] === e ? 'on' : ''} onClick={() => react(e)}>{e}</button>)}</span>}
        </span>
      )}
    </div>
  );
});
