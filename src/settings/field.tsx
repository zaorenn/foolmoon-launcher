// A setting's row: its title, what it does, and the switch beside it.
import { createContext, useContext, useId } from 'react';

// A setting's title names the switch and the controls next to it, for a screen reader too.
export const FieldName = createContext<string | undefined>(undefined);

export function Toggle({ on, onChange, label }: { on: boolean; onChange: (v: boolean) => void; label?: string }) {
  const name = useContext(FieldName);
  return <button className={'sw' + (on ? ' on' : '')} role="switch" aria-checked={on} aria-label={label} aria-labelledby={label ? undefined : name} onClick={e => { e.currentTarget.dataset.moved = '1'; onChange(!on); }} />;
}

export function Field({ title, sub, warn, children }: { title: string; sub?: string; warn?: string; children: React.ReactNode }) {
  const id = useId();
  return <div className="field"><div className="ft"><span className="fth"><b id={id}>{title}</b></span>{sub && <small>{sub}</small>}{warn && <small className="warn" role="status">{warn}</small>}</div><div className="fc" role="group" aria-labelledby={id}><FieldName.Provider value={id}>{children}</FieldName.Provider></div></div>;
}
