import { Component, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import * as i18n from '../i18n/ui/safe';

/** JSON from storage, or `fallback` when it is missing, broken or of another shape. */
export function readJSON<T>(raw: string | null | undefined, fallback: T): T {
  if (!raw) return fallback;
  try {
    const v = JSON.parse(raw);
    if (Array.isArray(fallback) !== Array.isArray(v) || v === null || typeof v !== typeof fallback) return fallback;
    return v as T;
  } catch {
    return fallback;
  }
}

/** A list of strings kept in localStorage, whatever was written there before. */
export function storedList(key: string): string[] {
  return readJSON<unknown[]>(localStorage.getItem(key), []).filter((x): x is string => typeof x === 'string');
}

const tr = () => (document.documentElement.lang || navigator.language || '').toLowerCase().startsWith('tr');

/** Keeps one broken view from leaving a window blank: it says so and offers to start again. */
class Guard extends Component<{ children: ReactNode }, { error: string | null }> {
  state = { error: null as string | null };

  static getDerivedStateFromError(e: unknown) {
    return { error: e instanceof Error ? e.message : String(e) };
  }

  componentDidCatch(e: unknown) {
    console.error(e);
  }

  render() {
    if (!this.state.error) return this.props.children;
    const t = i18n.T[tr() ? 'tr' : 'en'];
    return (
      <div className="fm-crash" role="alert">
        <b>{t.broke}</b>
        <small>{this.state.error}</small>
        <button onClick={() => location.reload()}>{t.reload}</button>
      </div>
    );
  }
}

/** Renders a window's root inside the guard. */
export function mount(node: ReactNode) {
  createRoot(document.getElementById('root')!).render(<Guard>{node}</Guard>);
}
