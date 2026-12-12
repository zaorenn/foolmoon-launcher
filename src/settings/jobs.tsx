// What is downloading or installing right now (components, models, the update), at the foot of
// the sidebar on every page, each with its own progress and Cancel.
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { dec, lang, on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/settings/jobs';

export type Job = { id: string; title: string; done: number; total: number; note: string; secs: number; cancelling: boolean };

const T = i18n.T[lang()];

export function useJobs() {
  const [jobs, setJobs] = useState<Job[]>([]);
  useEffect(() => {
    invoke<Job[]>('jobs_list').then(setJobs, () => {});
    const un = on<Job[]>('jobs', setJobs);
    return () => { un.then(f => f()); };
  }, []);
  return jobs;
}

const mb = (b: number) => dec(b / 1e6, b < 1e8 ? 1 : 0);

export function Jobs() {
  const jobs = useJobs();
  if (!jobs.length) return null;
  return (
    <section className="jobs" aria-label={T.head} aria-live="polite">
      <h2>{T.head}</h2>
      {jobs.map(j => {
        const pct = j.total > 0 ? Math.min(1, j.done / j.total) : null;
        const line = j.cancelling ? T.stopping : j.note || (pct != null ? `${Math.round(pct * 100)}% · ${T.mb(mb(j.done), mb(j.total))}` : T.starting);
        return (
          <div key={j.id} className={'job' + (j.cancelling ? ' off' : '')}>
            <span className="jt"><b title={j.title}>{j.title}</b><small>{line}</small></span>
            <button className="jx" title={T.cancel} aria-label={`${T.cancel}: ${j.title}`} disabled={j.cancelling} onClick={() => invoke('job_cancel', { id: j.id })}><Ic n="x" sw={2} size={11} /></button>
            <span className={'jbar' + (pct == null ? ' busy' : '')}><i style={pct == null ? undefined : { transform: `scaleX(${pct})` }} /></span>
          </div>
        );
      })}
    </section>
  );
}
