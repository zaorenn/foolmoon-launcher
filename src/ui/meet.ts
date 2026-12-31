// Whether a recording runs, and whether one is being written down (src-tauri/src/meet.rs).
import { useEffect, useState } from 'react';
import { meet, on, type MeetState } from './bridge';

export function useMeet(): MeetState & { failed: string } {
  const [s, set] = useState<MeetState>({ since: null, work: null });
  const [failed, setFailed] = useState('');
  useEffect(() => { meet.state().then(v => { if (v) set(v); }, () => {}); const un = [on<MeetState>('meet', set), on<string>('meet-failed', setFailed)]; return () => un.forEach(u => u.then(f => f())); }, []);
  useEffect(() => { if (!failed) return; const t = setTimeout(() => setFailed(''), 8000); return () => clearTimeout(t); }, [failed]);
  return { ...s, failed };
}

/** The time, each second; for the smallest part that shows it. */
export function useNow() {
  const [now, tick] = useState(Date.now);
  useEffect(() => { const t = setInterval(() => tick(Date.now()), 1000); return () => clearInterval(t); }, []);
  return now;
}
