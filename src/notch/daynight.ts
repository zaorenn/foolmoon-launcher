import { useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { dateOf, dress, keepSun, look, read, sun, type Slot } from '../ui/daynight';
import { weatherPlace } from './panels';

/**
 * The look for the day and the one for the night (ui/daynight.ts), changed over from here: the notch's page is the one
 * that is always there. The sun's times come with the forecast, asked for once a day and only while the weather is
 * shown at all; without them the hours in Settings count.
 */
export function useDayNight(weather: boolean) {
  // a desk may have a look of its own
  useEffect(() => { const un = on<Slot | null>('scene-look', dress); return () => { un.then(f => f()); }; }, []);
  useEffect(() => {
    let asked = 0;
    const tick = () => {
      const d = read(), now = new Date();
      if (d.on && d.by === 'sun' && weather && sun()?.date !== dateOf(now) && Date.now() - asked > 30 * 60_000) {
        asked = Date.now();
        invoke<{ sun?: unknown } | null>('weather_now', { place: weatherPlace() }).then(w => { keepSun(w?.sun); look(); }, () => {});
      }
      look(now);
    };
    tick();
    const id = setInterval(tick, 30_000);
    const un = on<{ k: string }>('fm-pref', p => { if (p.k === 'daynight') { asked = 0; tick(); } });
    return () => { clearInterval(id); un.then(f => f()); };
  }, [weather]);
}
