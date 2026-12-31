// The studio's page for the 3D figure: ours in the person's colours, or a VRM, GLB or FBX of their own.
import { useRef, useState } from 'react';
import { lang, packs } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import * as i18n from '../../i18n/pet/studio';
import { useBlink, type Mood } from '../face';
import { TEMPERS, TRICKS, trickMs, type Temper, type Trick } from '../made';
import { SWATCHES, moveIn, needsLuna } from '../studio';
import { ELSEWHERE } from '../pack';
import { LiveFigure, figurePictures } from './live';
import { readGltf } from './gltf';
import { fbxGlb } from './fbx';
import { HERO, HERO_INKS, HER, HIM, soundHero, type Hero } from './hero';
import { shelve } from './shelf';
import type { Figure } from './figure';
import type { Role } from './model';

const NEEDS: Role[] = ['hips', 'head', 'armL', 'armR', 'foreL', 'foreR', 'thighL', 'thighR', 'shinL', 'shinR'];

export function FigureStudio({ from, name: named = '', done, small = false }: { from: Figure | null; name?: string; done?: (name: string) => void; small?: boolean }) {
  const T = i18n.T[lang()], F = T.figure, pick = useRef<HTMLInputElement>(null), blink = useBlink();
  const [h, setH] = useState<Hero>(() => soundHero(from)), [file, setFile] = useState(from?.file ?? ''), [temper, setTemper] = useState<Temper>((TEMPERS as readonly string[]).includes(from?.temper ?? '') ? (from!.temper as Temper) : 'curious');
  const [name, setName] = useState(named), [err, setErr] = useState(''), [busy, setBusy] = useState(false), [trick, setTrick] = useState<Trick | ''>(''), t = useRef(0), [eye, setEye] = useState<[number, number]>([0, 0]);
  const fig: Figure = file ? { hero: 1, file, temper } : { hero: 1, ...h, temper };
  const play = (k: Trick) => { clearTimeout(t.current); setTrick(''); requestAnimationFrame(() => setTrick(k)); t.current = window.setTimeout(() => setTrick(''), trickMs(k)); };
  // colours the person chose stay when the other one is picked, the rest follow it
  const who = (build: Hero['build']) => { const old = h.build === 'her' ? HER : HIM, next = build === 'her' ? HER : HIM; setH({ ...next, halo: h.halo, ears: h.ears, ...Object.fromEntries(HERO_INKS.filter(k => h[k] !== old[k]).map(k => [k, h[k]])) }); play('wave'); };
  const keep = async () => {
    setErr(''); setBusy(true);
    try {
      await needsLuna();
      const n = name.trim() || F.name, pics = await figurePictures(fig, ELSEWHERE).catch(() => { throw F.none; });
      const kept = await packs.saveLocal({ moonpack: 2, name: `${n} (pet)`, pet: { name: n, faces: 'right', moods: Object.fromEntries(Object.entries(pics).map(([m, p]) => [m as Mood, { frames: [p!], fps: 1 }])), recipe: fig } });
      await moveIn(kept.id); play('cheer'); done?.(n);
    } catch (e) { setErr(String(e)); }
    setBusy(false);
  };
  const own = async (all: File[]) => {
    const f = all.find(x => /\.(vrm|glb|fbx)$/i.test(x.name)); if (!f) { setErr(F.bad); return; }
    setErr(''); if (f.size > 80 << 20) { setErr(F.big); return; }
    setBusy(true);
    try { const raw = await f.arrayBuffer(), b = /\.fbx$/i.test(f.name) ? await fbxGlb(raw, await Promise.all(all.filter(x => x !== f).map(async x => ({ name: x.name, data: await x.arrayBuffer() })))) : raw, has = new Set(readGltf(b).bones.map(x => x.role)); if (!NEEDS.every(r => has.has(r))) throw new Error('no skeleton'); setFile(await shelve(b)); if (!name) setName(f.name.replace(/\.\w+$/, '').slice(0, 24)); play('wave'); } catch { setErr(F.bad); }
    setBusy(false);
  };
  return (
    <section className={'petstudio figstudio' + (small ? ' small' : '')} aria-label={T.title}
      onPointerMove={e => { const b = e.currentTarget.querySelector('.pslive')!.getBoundingClientRect(), x = (e.clientX - b.x - b.width / 2) / 260, y = (e.clientY - b.y - b.height / 4) / 260, d = Math.max(1, Math.hypot(x, y)); setEye([Math.round(x / d * 8) / 8, Math.round(y / d * 8) / 8]); }}>
      <div className="psstage">
        <button type="button" className="pslive" aria-label={name || F.name} onClick={() => play(TRICKS[Math.floor(Math.random() * TRICKS.length)])}><LiveFigure figure={fig} mood="idle" trick={trick} eye={eye} blink={blink} dir={0} tall={small ? 215 : 330} foot={small ? 14 : 26} width={260} height={small ? 280 : 440} onFail={() => setErr(F.none)} /></button>
        <input className="inp psname" value={name} maxLength={24} placeholder={F.name} aria-label={T.name} spellCheck={false} onChange={e => setName(e.target.value)} />
        <button type="button" className="btn main sm" disabled={busy} onClick={keep}>{T.save}</button>
        {err && <p className="err" role="alert">{err}</p>}
      </div>
      <div className="psside">
        <div className="psown"><span><b>{F.own}</b><small>{F.ownSub}</small></span>{file ? <button type="button" className="btn ghost sm" onClick={() => setFile('')}>{F.back}</button> : <button type="button" className="btn ghost sm" disabled={busy} aria-label={F.own} onClick={() => pick.current?.click()}><Ic n="folder" sw={1.8} size={13} />…</button>}
          <input ref={pick} type="file" accept=".vrm,.glb,.fbx,.png,.jpg,.jpeg,.webp,.tga" multiple hidden onChange={e => { const f = [...(e.target.files ?? [])]; e.target.value = ''; if (f.length) own(f); }} /></div>
        {!file && <>
          <div className="seg" role="radiogroup" aria-label={F.build}>{HERO.build.map(k => <button type="button" role="radio" key={k} aria-checked={h.build === k} className={h.build === k ? 'on' : ''} onClick={() => who(k)}>{F[k]}</button>)}</div>
          <div className="figopts"><label><input type="checkbox" checked={h.halo === 'yes'} onChange={e => setH({ ...h, halo: e.target.checked ? 'yes' : 'no' })} />{F.halo}</label>
            {h.build === 'her' && <label><input type="checkbox" checked={h.ears === 'cat'} onChange={e => setH({ ...h, ears: e.target.checked ? 'cat' : 'no' })} />{F.ears}</label>}</div>
          <div className="psparts">{HERO_INKS.map(k => <div key={k}><h4>{F.inks[k]}</h4><div className="psinks">
            {[...new Set([HIM[k], HER[k], ...SWATCHES])].slice(0, 12).map(c => <button type="button" key={c} aria-label={`${F.inks[k]} ${c}`} aria-pressed={h[k] === c} style={{ background: c }} onClick={() => setH({ ...h, [k]: c })} />)}
            <input type="color" aria-label={F.inks[k]} value={h[k]} onChange={e => setH({ ...h, [k]: e.target.value })} /></div></div>)}</div>
        </>}
        <div className="pstempers" role="radiogroup" aria-label={T.groups.soul}>{TEMPERS.map(k => <button type="button" role="radio" key={k} aria-checked={temper === k} onClick={() => setTemper(k)}><b>{T.tempers[k][0]}</b><small>{T.tempers[k][1]}</small></button>)}</div>
        <p className="psbond">{F.cost}</p>
      </div>
    </section>
  );
}
