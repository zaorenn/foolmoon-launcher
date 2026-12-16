import { useState } from 'react';
import { packs, store, type Pack } from '../ui/bridge';
import { themePack, type Look } from '../ui/look';
import { Ic } from '../ui/icons';
import { TEXT } from '../i18n/settings/studio';
import './studio.css';

type Preset = {
  id: string;
  name: string;
  base: 'blood' | 'new';
  swatches: [string, string, string];
  look: Partial<Look>;
};

const PRESETS: Preset[] = [
  { id: 'blood', name: 'Blood Moon', base: 'blood', swatches: ['#E5383B', '#140c0e', '#f4ecef'], look: { accent: '#E5383B', tint: '', material: 'glass', notch: 'pill', notchColor: '#120a0c', notchRadius: 18, grain: false, opacity: 0.74 } },
  { id: 'new', name: 'New Moon', base: 'new', swatches: ['#4C8DFF', '#11131a', '#eef2f9'], look: { accent: '#4C8DFF', tint: '#11131a', material: 'glass', notch: 'glass', notchColor: '', notchRadius: 20, grain: false, opacity: 0.72 } },
  { id: 'editorial', name: 'Editorial Cream', base: 'new', swatches: ['#B8452F', '#efe8da', '#221c18'], look: { accent: '#B8452F', tint: '', material: 'paper', paper: '#efe8da', notch: 'paper', notchColor: '', notchRadius: 14, grain: true, opacity: 0.94 } },
  { id: 'nebula', name: 'Nebula Frost', base: 'new', swatches: ['#8B5CF6', '#151226', '#f2efff'], look: { accent: '#8B5CF6', tint: '#151226', material: 'frost', notch: 'frost', notchColor: '#141024', notchRadius: 24, grain: false, opacity: 0.78 } },
  { id: 'forest', name: 'Forest Calm', base: 'new', swatches: ['#2EC4B6', '#0d1c19', '#e8f5f2'], look: { accent: '#2EC4B6', tint: '#0d1c19', material: 'glass', notch: 'pill', notchColor: '#0c1816', notchRadius: 22, grain: false, opacity: 0.76 } },
  { id: 'velvet', name: 'Midnight Velvet', base: 'blood', swatches: ['#E85D9E', '#1c1218', '#f8edf2'], look: { accent: '#E85D9E', tint: '#1c1218', material: 'frost', notch: 'glass', notchColor: '#1b1117', notchRadius: 26, grain: true, opacity: 0.8 } },
];

const hexRgb = (hex: string): [number, number, number] | null => {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return [n >> 16, (n >> 8) & 255, n & 255];
};
const lum = ([r, g, b]: [number, number, number]) => {
  const f = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
};
const contrastRatio = (a: string, b: string) => {
  const ra = hexRgb(a), rb = hexRgb(b);
  if (!ra || !rb) return 7;
  const la = lum(ra), lb = lum(rb);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
};

export function buildMoonpackV2(name: string, theme: string, look: Look, author = ''): Pack {
  const tp = theme.startsWith('pack:') ? themePack() : null;
  const colors: Record<string, string> = { ...(tp?.colors ?? {}) };
  if (look.accent) { colors.acc = look.accent; delete colors.acc2; delete colors.sel; }
  if (look.tint) colors.tint = look.tint;
  if (look.notchColor) colors.notch = look.notchColor;
  return {
    moonpack: 2,
    name: name.trim() || tp?.name || (theme === 'new' ? 'New Moon' : 'Blood Moon'),
    author,
    theme: {
      base: tp ? tp.base : theme === 'new' ? 'new' : 'blood',
      colors,
      look: {
        notch: look.notch,
        grain: look.grain,
        blur: look.blur,
        opacity: look.opacity,
        material: look.material,
        paper: look.paper,
        ...(look.notchColor ? { notchColor: look.notchColor } : {}),
        place: look.place,
        idleShow: look.idleShow,
        notchRadius: look.notchRadius,
        hoverOpen: look.hoverOpen,
        wheel: look.wheel,
        music: look.music,
        lyrics: look.lyrics,
        musicTint: look.musicTint,
        shelf: look.shelf,
        weather: look.weather,
        sys: look.sys,
        compact: look.compact,
        width: look.width,
        font: look.font,
        anim: look.anim,
      },
    },
  };
}

export function StudioCard({ L, theme, look, onLook, pickTheme, flash }: {
  L: 'tr' | 'en';
  theme: string;
  look: Look;
  onLook: (patch: Partial<Look>) => void;
  pickTheme: (v: string) => Promise<void>;
  flash: (t: string, bad?: boolean) => void;
}) {
  const T = TEXT[L];
  const [expanded, setExpanded] = useState(true);
  const [name, setName] = useState('');
  const [code, setCode] = useState('');
  const [err, setErr] = useState('');

  const accent = look.accent || (theme === 'new' ? '#4C8DFF' : '#E5383B');
  const isPaperApp = look.material === 'paper';
  const surfaceBg = isPaperApp ? (look.paper || '#efe8da') : (look.tint || (theme === 'new' ? '#13151c' : '#160d10'));
  const isLightSurf = isPaperApp && contrastRatio(surfaceBg, '#111111') > contrastRatio(surfaceBg, '#ffffff');
  const ink = isLightSurf ? '#1b1815' : '#f4f2f6';
  const ratio = contrastRatio(surfaceBg, ink);
  const contrastGood = ratio >= 4.5;

  const notchBg = look.notch === 'paper'
    ? (look.paper || '#efe8da')
    : look.notch === 'pill'
      ? (look.notchColor || '#0c0b0e')
      : look.notch === 'frost'
        ? 'rgba(28, 28, 36, 0.72)'
        : 'rgba(14, 13, 18, 0.78)';
  const notchInk = (look.notch === 'paper' && contrastRatio(notchBg, '#111111') > contrastRatio(notchBg, '#ffffff')) ? '#1c1815' : '#f4f2f6';

  const applyPreset = async (p: Preset) => {
    setErr('');
    await pickTheme(p.base);
    onLook(p.look);
    setName(p.name);
    flash(T.imported(p.name));
  };

  const copyShareCode = async () => {
    setErr('');
    try {
      const pack = buildMoonpackV2(name, theme, look);
      const share = await packs.encodeShare(pack);
      await store.copy(share);
      flash(T.copied);
    } catch (e) { setErr(String(e)); }
  };

  const saveLocal = async () => {
    setErr('');
    try {
      const pack = buildMoonpackV2(name, theme, look);
      const info = await packs.saveLocal(pack);
      await pickTheme('pack:' + info.id);
      flash(T.savedLocal(info.name));
    } catch (e) { setErr(String(e)); }
  };

  const importCode = async () => {
    setErr('');
    const raw = code.trim();
    if (!raw) return;
    try {
      const info = await packs.importShare(raw);
      await pickTheme('pack:' + info.id);
      setCode('');
      flash(T.imported(info.name));
    } catch (e) { setErr(String(e)); }
  };

  const exportCardPng = () => {
    const cv = document.createElement('canvas');
    cv.width = 960; cv.height = 540;
    const g = cv.getContext('2d');
    if (!g) return;
    const grad = g.createLinearGradient(0, 0, 960, 540);
    grad.addColorStop(0, '#0d0c12');
    grad.addColorStop(1, '#191420');
    g.fillStyle = grad;
    g.fillRect(0, 0, 960, 540);
    const glow = g.createRadialGradient(480, 90, 10, 480, 90, 380);
    glow.addColorStop(0, accent + '44');
    glow.addColorStop(1, 'transparent');
    g.fillStyle = glow;
    g.fillRect(0, 0, 960, 540);

    const rr = (x: number, y: number, w: number, h: number, r: number) => {
      g.beginPath();
      g.roundRect(x, y, w, h, r);
      g.closePath();
    };
    // Notch preview
    rr(290, 58, 380, 56, Math.min(28, look.notchRadius || 18));
    g.fillStyle = notchBg.startsWith('#') ? notchBg : '#121018';
    g.fill();
    g.strokeStyle = accent + '88';
    g.lineWidth = 1.5;
    g.stroke();
    g.fillStyle = accent;
    g.beginPath(); g.arc(322, 86, 7, 0, Math.PI * 2); g.fill();
    g.fillStyle = notchInk;
    g.font = '600 18px system-ui, sans-serif';
    g.fillText('FoolMoon Notch · 09:41', 344, 92);

    // Launcher preview
    rr(180, 146, 600, 224, 18);
    g.fillStyle = surfaceBg;
    g.fill();
    g.strokeStyle = 'rgba(255,255,255,0.14)';
    g.stroke();
    g.fillStyle = ink;
    g.font = '500 18px system-ui, sans-serif';
    g.fillText(T.searchSample, 214, 192);
    rr(202, 218, 556, 52, 11);
    g.fillStyle = accent + '2e';
    g.fill();
    g.fillStyle = ink;
    g.font = '600 17px system-ui, sans-serif';
    g.fillText(T.row1, 222, 250);
    g.fillStyle = ink + 'aa';
    g.font = '400 16px system-ui, sans-serif';
    g.fillText(T.row2, 222, 314);

    // Footer + swatches
    const packTitle = name.trim() || (theme === 'new' ? 'New Moon' : 'Blood Moon');
    g.fillStyle = '#ffffff';
    g.font = '700 26px system-ui, sans-serif';
    g.fillText(packTitle, 64, 460);
    g.fillStyle = 'rgba(255,255,255,0.62)';
    g.font = '400 15px system-ui, sans-serif';
    g.fillText(`FoolMoon .moonpack v2 · ${look.material} · notch ${look.notch} (${look.notchRadius}px)`, 64, 490);
    [accent, surfaceBg, notchBg.startsWith('#') ? notchBg : '#181820', ink].forEach((c, i) => {
      g.fillStyle = c;
      g.beginPath(); g.arc(760 + i * 38, 466, 13, 0, Math.PI * 2); g.fill();
      g.strokeStyle = 'rgba(255,255,255,0.35)';
      g.stroke();
    });

    const a = document.createElement('a');
    a.href = cv.toDataURL('image/png');
    a.download = `${packTitle.toLowerCase().replace(/[^a-z0-9]+/g, '-') || 'foolmoon'}-card.png`;
    a.click();
    flash(T.cardDone);
  };

  const mods: [keyof Look, string][] = [
    ['music', T.modMusic], ['lyrics', T.modLyrics], ['shelf', T.modShelf], ['weather', T.modWeather], ['sys', T.modSys],
  ];

  return (
    <section className="studio" aria-label={T.title}>
      <div className="st-head">
        <div>
          <h2>{T.title}</h2>
          <p>{T.sub}</p>
        </div>
        <span className={'st-badge ' + (contrastGood ? 'ok' : 'warn')}>
          <Ic n={contrastGood ? 'check' : 'alert'} sw={2} size={12} />
          {contrastGood ? T.contrastOk : T.contrastWarn}
        </span>
      </div>

      <div className="st-stage">
        <div className="st-stage-top">
          <span>{T.previewNotch} · {look.place} · {look.notchRadius}px</span>
          <div className="st-mini-toggle">
            <button className={!expanded ? 'on' : ''} onClick={() => setExpanded(false)}>{T.previewIdle}</button>
            <button className={expanded ? 'on' : ''} onClick={() => setExpanded(true)}>{T.previewExpanded}</button>
          </div>
        </div>

        <div
          className={'st-notch' + (expanded ? ' exp' : '')}
          style={{ background: notchBg, color: notchInk, borderRadius: `${expanded ? Math.min(32, (look.notchRadius || 18) + 6) : (look.notchRadius || 18)}px` }}
        >
          <div className="st-notch-row">
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
              <i className="st-notch-dot" style={{ background: accent }} />
              <b>{look.idleShow === 'moon' ? 'FoolMoon' : look.idleShow === 'date' ? '16 Ara · 09:41' : '09:41'}</b>
            </span>
            <span style={{ opacity: 0.72, fontSize: 11 }}>{look.notch}</span>
          </div>
          {expanded && (
            <div className="st-notch-mods">
              {mods.filter(([k]) => !!look[k]).map(([k, label]) => (
                <span key={k} className="st-notch-chip" style={{ borderColor: accent }}>{label}</span>
              ))}
            </div>
          )}
        </div>

        <div className="st-launcher" style={{ background: surfaceBg, color: ink }}>
          <div className="st-l-bar"><Ic n="search" sw={1.8} size={13} /><span>{T.searchSample}</span></div>
          <div className="st-l-row st-sel" style={{ background: accent + '26' }}><span>{T.row1}</span><small>{T.row1Tag}</small></div>
          <div className="st-l-row"><span>{T.row2}</span><small>{T.row2Tag}</small></div>
        </div>
      </div>

      <div>
        <div className="grp" style={{ marginTop: 0 }}>{T.presets}</div>
        <div className="st-presets">
          {PRESETS.map(p => (
            <button key={p.id} className="st-preset" onClick={() => applyPreset(p)}>
              <span className="st-preset-sw">{p.swatches.map((c, i) => <i key={i} style={{ background: c }} />)}</span>
              <span>{p.name}</span>
            </button>
          ))}
        </div>
      </div>

      <div className="field">
        <div className="ft"><b>{T.radius}</b><small>{T.radiusSub}</small></div>
        <div className="fc">
          <div className="range"><input type="range" aria-label={T.radius} min={10} max={32} step={1} value={look.notchRadius || 18} onChange={e => onLook({ notchRadius: Number(e.target.value) })} /><span>{look.notchRadius || 18} px</span></div>
        </div>
      </div>

      <div className="field">
        <div className="ft"><b>{T.modules}</b></div>
        <div className="fc st-mods" role="group" aria-label={T.modules}>
          {mods.map(([k, label]) => (
            <button key={k} aria-pressed={!!look[k]} className={'st-mod' + (look[k] ? ' on' : '')} onClick={() => onLook({ [k]: !look[k] })}>
              {look[k] && <Ic n="check" sw={2.2} size={11} />}
              {label}
            </button>
          ))}
        </div>
      </div>

      <div className="st-share">
        <div className="ft"><b>{T.shareTitle}</b><small>{T.shareSub}</small></div>
        <div className="st-share-row">
          <input className="inp" value={name} maxLength={60} placeholder={T.namePh} spellCheck={false} onChange={e => setName(e.target.value)} />
          <button className="btn sm" onClick={copyShareCode}><Ic n="copy" sw={1.8} size={13} />{T.copyCode}</button>
          <button className="btn ghost sm" onClick={saveLocal}><Ic n="check" sw={1.8} size={13} />{T.savePack}</button>
          <button className="btn ghost sm" onClick={exportCardPng}><Ic n="down" sw={1.8} size={13} />{T.cardBtn}</button>
        </div>
        <div className="st-share-row">
          <input className="inp" value={code} placeholder={T.pastePh} spellCheck={false} onChange={e => setCode(e.target.value)} onKeyDown={e => { if (e.key === 'Enter') importCode(); }} />
          <button className="btn ghost sm" disabled={!code.trim()} onClick={importCode}>{T.applyCode}</button>
        </div>
        {err && <p className="err" role="alert">{err}</p>}
        <div className="st-sync"><i />{T.syncHint}</div>
      </div>
    </section>
  );
}
