// Soft, short sounds for dictation starting and ending, a question waiting for an answer, a file
// landing on the shelf and an answer finished, so you can work without looking at the notch.
// Windows plays them (made in memory, nothing to download). Off unless switched on in Settings.
import { invoke } from '@tauri-apps/api/core';
import { getLook } from './look';

export type Cue = 'start' | 'stop' | 'ask' | 'drop' | 'done';

export function cue(c: Cue) {
  if (getLook().sounds) invoke('play_cue', { cue: c }).catch(() => {});
}
