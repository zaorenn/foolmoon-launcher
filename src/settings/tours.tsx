// Settings ▸ Guide: the short tours of the windows (ui/tour.tsx), each to be watched again, and the switch for new ones.
import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { TOURS, tourAgain, setToursOff, toursOff, type TourId } from '../ui/tour';
import { T as WORDS } from '../i18n/ui/tour';
import { Field, Toggle } from './field';

const T = WORDS[lang()];
const ICON: Record<TourId, string> = { launcher: 'search', clip: 'clip', files: 'doc', shots: 'crop', chat: 'sparkle', call: 'phone', play: 'play', settings: 'tune' };

function openIt(id: TourId): Promise<unknown> {
  if (id === 'settings') return Promise.resolve();
  if (id === 'chat') return invoke('chat_window');
  if (id === 'play') return invoke('play_open');
  if (id === 'call') return invoke('call_open', { conv: null });
  return settings.tryKey(id);
}

export function Tours() {
  const [off, setOff] = useState(toursOff);
  return (
    <div className="tours">
      <div className="field"><div className="ft"><span className="fth"><b>{T.title}</b></span><small>{T.sub}</small></div></div>
      <div className="guide-cats">
        {TOURS.map(id => (
          <button key={id} type="button" className="guide-chip" title={`${T.show}: ${T.tours[id].name}`} onClick={() => { tourAgain(id); openIt(id).catch(() => {}); }}>
            <Ic n={ICON[id]} sw={1.8} size={13} /> {T.tours[id].name}
          </button>
        ))}
      </div>
      <Field title={T.first} sub={T.firstSub}>
        <Toggle on={!off} onChange={v => { setToursOff(!v); setOff(!v); }} />
      </Field>
    </div>
  );
}
