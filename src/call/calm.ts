// The picture of one's own shared screen, shown back to oneself. A film at 60 pictures a second in a window beside the game can
// pull a screen with a changing refresh rate (or a second screen with another one) down to 60, and the game with it. So it moves
// slowly while the call is looked at, and stands still while another window is in front.
import { useEffect, type RefObject } from 'react';

const SLOW = 10;

export function useCalm(ref: RefObject<HTMLVideoElement | null>, s: MediaStream, calm: boolean) {
  useEffect(() => {
    const v = ref.current;
    if (!v) return;
    let mine: MediaStreamTrack | null = null;
    const go = () => { v.play().catch(() => {}); };
    const look = () => { if (calm && !document.hasFocus()) v.pause(); else go(); };
    if (calm && s.getVideoTracks()[0]) {
      // a copy of its own: what the others get is not slowed down
      mine = s.getVideoTracks()[0].clone();
      mine.applyConstraints({ frameRate: { max: SLOW } }).catch(() => {});
      v.srcObject = new MediaStream([mine]);
      // the first picture is always shown, also when the game is already in front
      v.addEventListener('loadeddata', look, { once: true });
      go();
      window.addEventListener('focus', look);
      window.addEventListener('blur', look);
    } else { v.srcObject = s; go(); }
    return () => {
      v.removeEventListener('loadeddata', look);
      window.removeEventListener('focus', look);
      window.removeEventListener('blur', look);
      mine?.stop();
      v.srcObject = null;
    };
  }, [ref, s, calm]);
}
