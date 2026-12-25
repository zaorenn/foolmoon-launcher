// The other FoolMoon apps: installing, updating, opening, closing and removing them, and what each
// really uses. It took the place of MoonHub. (src-tauri/src/family.rs does the work.)
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, dec, family, lang, on, type FamilyApp, type FamilyPage, type Health } from '../../ui/bridge';
import { AppIcon, Ic } from '../../ui/icons';
import { litPath } from '../../ui/moon';
import { loose } from '../../ui/text';
import { useJobs, type Job } from '../../settings/jobs';
import { Split, type Item } from './split';
import type { Act } from '../menu';
import * as i18n from '../../i18n/launcher/views/apps';

const L = lang();
const T = i18n.T[L];

/** Checked again when the page opens and the last look is older than this. */
const STALE = 30 * 60_000;
/** How often memory and state are read while the page is open. */
const EVERY = 2000;

/** They run in FoolMoon and come with it, so there is nothing to download: only to open, and to have in the Start menu. */
const OWN = [{ id: 'mooncall', name: 'MoonCall', open: () => invoke('call_open', { conv: null }) }, { id: 'moonplay', name: 'MoonPlay', open: () => invoke('play_open') }];

const mb = (b: number) => (b >= 1e9 ? `${dec(b / 1073741824, 2)} GB` : `${dec(b / 1048576, b < 10485760 ? 1 : 0)} MB`);
const ago = (at: number) => {
  const m = Math.round((at - Date.now()) / 60_000);
  const f = new Intl.RelativeTimeFormat(L === 'tr' ? 'tr-TR' : 'en-US', { numeric: 'auto' });
  return m > -60 ? f.format(m, 'minute') : m > -1440 ? f.format(Math.round(m / 60), 'hour') : f.format(Math.round(m / 1440), 'day');
};
/** Release notes without their Markdown: a few plain lines. */
export const plainNotes = (s: string) => s.replace(/\r/g, '').replace(/^\s*#+.*\n/, '').replace(/^#+\s*/gm, '').replace(/\*\*|__|`/g, '').replace(/\[([^\]]+)\]\([^)]*\)/g, '$1').replace(/^\s*[-*]\s+/gm, '· ').replace(/\n{2,}/g, '\n').trim();

/** The app's icon, and while it installs, a moon that fills. */
function Emblem({ id, job }: { id: string; job?: Job }) {
  const k = job ? (job.total > 0 ? Math.min(1, job.done / job.total) : 0) : 0;
  return (
    <div className={'emblem' + (job ? ' busy' : '')}>
      {job
        ? <svg viewBox="0 0 64 64" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(k * 100)}><circle cx="32" cy="32" r="22" className="dark" /><path d={litPath(0.03 + k * 0.47, 32, 32, 22)} className="lit" /></svg>
        : <AppIcon id={id} size={60} />}
    </div>
  );
}

function Key({ known, done }: { known: boolean; done: () => void }) {
  const [v, setV] = useState('');
  const [busy, setBusy] = useState(false);
  const [bad, setBad] = useState('');
  const save = () => {
    if (!v.trim() || busy) return;
    setBusy(true); setBad('');
    family.key(v).then(() => { setV(''); done(); }, e => setBad(String(e))).finally(() => setBusy(false));
  };
  return (
    <form className="fkey" onSubmit={e => { e.preventDefault(); save(); }}>
      <p>{known ? T.hiddenKey : T.hidden}</p>
      <div>
        <input type="password" autoComplete="off" spellCheck={false} value={v} placeholder={T.keyPh} aria-label={T.keyPh} onChange={e => setV(e.target.value)} onKeyDown={e => { if (e.key !== 'Escape') e.stopPropagation(); }} />
        <button type="submit" disabled={!v.trim() || busy}>{busy ? T.keyTry : T.keySave}</button>
      </div>
      {bad && <p className="bad" role="alert">{bad}</p>}
    </form>
  );
}

export function AppsView({ onBack, hide, initial = '' }: { onBack: () => void; hide: () => void; initial?: string }) {
  const [q, setQ] = useState(initial);
  const [page, setPage] = useState<FamilyPage>();
  const [armed, setArmed] = useState('');
  const [stuck, setStuck] = useState('');
  const [said, setSaid] = useState<Record<string, string>>({});
  const [links, setLinks] = useState<string[]>([]);
  const seeLinks = useCallback(() => { invoke<string[] | null>('own_apps').then(l => setLinks(l ?? []), () => {}); }, []);
  useEffect(seeLinks, [seeLinks]);
  const jobs = useJobs();
  const asked = useRef(false);

  const load = useCallback(() => family.page().then(p => {
    setPage(p);
    if (!asked.current && !p.checking) { asked.current = true; if (Date.now() - p.checked > STALE) family.check().catch(() => {}); }
  }, () => {}), []);
  useEffect(() => {
    load();
    const id = setInterval(() => { if (!document.hidden) load(); }, EVERY);
    const un = on('family', load);
    return () => { clearInterval(id); un.then(f => f()); };
  }, [load]);

  const jobOf = (id: string) => jobs.find(j => j.id === 'app:' + id);
  const say = (id: string, s: string) => setSaid(m => ({ ...m, [id]: s }));
  const run = (id: string, p: Promise<unknown>, then?: () => void) => { say(id, ''); p.then(() => { then?.(); load(); }, e => say(id, String(e))); };

  const actsFor = (a: FamilyApp): Act[] => {
    const out: Act[] = [];
    const job = jobOf(a.id);
    const install = () => run(a.id, family.install(a.id));
    if (job) out.push({ id: 'cancel', title: T.cancel, icon: 'x', keys: ['↵'], run: () => { family.cancel(a.id); } });
    else if (a.retired) { /* only to be removed */ }
    else if (!a.installed && a.latest) out.push({ id: 'install', title: T.install, icon: 'down', keys: ['↵'], run: install });
    else if (a.newer && a.latest) out.push({ id: 'update', title: T.update(a.latest.version), icon: 'down', keys: ['↵'], run: install });
    if (a.installed && !a.retired && !job) out.push({ id: 'open', title: T.open, icon: 'ext', keys: a.newer ? ['Ctrl', 'O'] : ['↵'], run: () => run(a.id, family.open(a.id), hide) });
    if (a.running && !job) {
      const hard = stuck === a.id;
      out.push({ id: 'close', title: hard ? T.closeHard : T.close, icon: 'power', keys: ['Ctrl', 'W'], run: () => {
        say(a.id, '');
        family.close(a.id, hard).then(() => { setStuck(''); load(); }, e => { if (String(e) === 'open') { setStuck(a.id); say(a.id, T.stillOpen(a.name)); } else say(a.id, String(e)); });
      } });
    }
    if (a.id === 'moontask' && a.installed) out.push({ id: 'taskkey', title: T.taskKey, icon: 'keyb', sep: true, on: page?.task, run: () => run(a.id, family.taskKey(!page?.task)) });
    if (a.installed && !job) out.push({ id: 'remove', title: armed === a.id ? T.removeAgain : T.remove, icon: 'trash', keys: a.retired ? ['↵'] : ['Ctrl', 'X'], sep: !a.retired, run: () => {
      if (armed !== a.id) { setArmed(a.id); setTimeout(() => setArmed(x => (x === a.id ? '' : x)), 2500); return; }
      setArmed('');
      run(a.id, family.remove(a.id));
    } });
    if (a.latest?.page) out.push({ id: 'page', title: T.page, icon: 'doc', sep: true, run: () => { api.open(a.latest!.page); hide(); } });
    if (a.repo) out.push({ id: 'source', title: T.source, icon: 'link', sep: !a.latest?.page, run: () => { api.open('https://github.com/' + a.repo); hide(); } });
    out.push({ id: 'check', title: T.check, icon: 'refresh', keys: ['Ctrl', 'R'], sep: true, run: () => { family.check().catch(() => {}); } });
    if (page?.key) out.push({ id: 'forget', title: T.forget, icon: 'lock', run: () => run(a.id, family.key('')) });
    return out;
  };

  const apps = page?.apps ?? [];
  // how each does: its work over a second and the crashes Windows wrote down this week
  const [health, setHealth] = useState<Health[]>([]);
  const runs = apps.filter(a => a.running).map(a => a.id).join();
  useEffect(() => { family.health().then(h => setHealth(h ?? []), () => {}); }, [runs]);
  const items: Item[] = useMemo(() => {
    const f = loose(q.trim());
    const mine: Item[] = OWN.filter(a => !f || loose(a.name + ' ' + T.told[a.id].role).includes(f)).map(a => {
      const on = links.includes(a.id);
      return { key: a.id, section: T.inside, icon: <AppIcon id={a.id} size={22} />, title: a.name, acts: [
        { id: 'open', title: T.open, icon: 'ext', keys: ['↵'], run: () => run(a.id, a.open(), hide) },
        { id: 'link', title: T.start, icon: 'pin', on, sep: true, run: () => run(a.id, invoke('own_app_link', { id: a.id, on: !on }), seeLinks) },
      ] };
    });
    const rank = (a: FamilyApp) => (a.retired ? 2 : a.installed ? 0 : 1);
    const all = apps.filter(a => !f || loose(a.name + ' ' + (T.told[a.id]?.role ?? '')).includes(f)).sort((a, b) => rank(a) - rank(b)).map(a => ({
      key: a.id,
      section: [T.here, T.there, T.old][rank(a)],
      icon: <AppIcon id={a.id} size={22} />,
      title: a.name,
      accessory: a.newer ? <span className="fdot" title={T.dot} aria-label={T.dot} /> : a.running ? mb(a.memory) : undefined,
      acts: actsFor(a),
    }));
    const at = all.findIndex(i => i.section !== T.here);
    return at < 0 ? [...all, ...mine] : [...all.slice(0, at), ...mine, ...all.slice(at)];
  }, [apps, q, jobs, armed, stuck, page, links]);

  const detail = (it: Item) => {
    const own = OWN.find(x => x.id === it.key);
    if (own) return (
      <div className="fam" key={own.id}>
        <header className="fhead"><Emblem id={own.id} /><div><h2>{own.name}</h2><p className="role">{T.told[own.id].role}</p></div></header>
        <div className="famb">{said[own.id] ? <p className="bad" role="alert">{said[own.id]}</p> : <p>{T.told[own.id].more}</p>}<p className="dim">{T.insideSub}</p></div>
        <dl className="meta two"><div><dt>{T.state}</dt><dd>{T.ready}</dd></div><div><dt>{T.startMenu}</dt><dd>{links.includes(own.id) ? T.startOn : T.startOff}</dd></div></dl>
      </div>
    );
    const a = apps.find(x => x.id === it.key);
    if (!a) return null;
    const h = health.find(x => x.id === a.id);
    const job = jobOf(a.id), told = T.told[a.id], err = said[a.id] || a.error;
    const line = job && (job.note || (job.total > 0 ? `${mb(job.done)} / ${mb(job.total)}` : T.starting));
    const why = a.why === 'none' ? T.noRelease : a.why === 'offline' ? T.offline : '';
    return (
      <div className="fam" key={a.id}>
        <header className="fhead">
          <Emblem id={a.id} job={job} />
          <div><h2>{a.name}</h2><p className="role">{line ?? told?.role}</p></div>
        </header>
        <div className="famb">
          {err ? <p className="bad" role="alert">{err}</p> : <p>{told?.more}</p>}
          {a.newer && a.latest?.notes && <section className="fnew"><h3>{T.fresh}</h3><p>{plainNotes(a.latest.notes).slice(0, 420)}</p></section>}
          {a.why === 'hidden' && !a.retired && <Key known={!!page?.key} done={load} />}
          {why && !a.retired && <p className="dim">{why}</p>}
        </div>
        <dl className="meta two">
          {a.installed && <div><dt>{T.version}</dt><dd>{a.version || '·'}{a.latest && a.newer ? ` → ${a.latest.version}` : ''}</dd></div>}
          {!a.installed && a.latest && <div><dt>{T.version}</dt><dd>{a.latest.version}{a.latest.beta ? ` · ${T.beta}` : ''}</dd></div>}
          {a.installed && <div><dt>{a.running ? T.memory : T.state}</dt><dd>{a.running ? mb(a.memory) : T.rests}</dd></div>}
          {a.latest && (a.newer || !a.installed) && a.latest.size > 0 && <div><dt>{T.size}</dt><dd>{mb(a.latest.size)}</dd></div>}
          {a.license && <div><dt>{T.license}</dt><dd>{a.license}</dd></div>}
          {a.installed && h && <div className="wide"><dt>{T.health}</dt><dd className={h.crashes ? 'crashed' : undefined}>{h.crashes ? T.crashed(h.crashes, ago(h.last * 1000)) : T.sound}{h.cpu !== null ? ` · ${T.work(h.cpu)}` : ''}</dd></div>}
        </dl>
      </div>
    );
  };

  const fresh = apps.filter(a => a.newer && !jobOf(a.id));
  return (
    <Split chip={T.chip} placeholder={T.ph} query={q} onQuery={setQ} items={items} detail={detail} onBack={onBack}
      empty={page ? T.none : ''}
      footerLeft={fresh.length > 1
        ? <button className="gtitle act" onClick={() => fresh.forEach(a => run(a.id, family.install(a.id)))}><Ic n="down" sw={2} size={12} />{T.updateAll}</button>
        : <span className="gtitle">{!page ? '' : page.checking ? T.checking : fresh.length ? T.news(fresh.length) : page.checked ? T.checked(ago(page.checked)) : T.never}</span>} />
  );
}
