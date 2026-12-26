// A preview that stays while its page goes by. All of it is there at the top; further down only the picture itself stays, and what is
// under it in the same box (the box of pieces) goes by like the rest of the page, behind the picture.
import { useEffect, type RefObject } from 'react';

/** `box` is `position: sticky`; `keep` is the part of it, at its top, that stays. */
export function usePinned(box: RefObject<HTMLElement | null>, keep: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const el = box.current, page = el?.closest('main');
    if (!el || !page) return;
    let cut = 0, past = 0;
    const look = () => {
      const before = el.previousElementSibling, on = el.parentElement!;
      const own = before ? before.getBoundingClientRect().bottom + (parseFloat(getComputedStyle(on).rowGap) || 0) : on.getBoundingClientRect().top;
      past = el.getBoundingClientRect().top - own;
      const now = Math.round(Math.min(el.offsetHeight - (keep.current?.offsetHeight ?? 0), Math.max(0, past)));
      if (now === cut) return;
      cut = now;
      el.style.clipPath = cut > 0 ? `inset(0 0 ${cut}px 0 round var(--pinr, 14px))` : '';
    };
    // the keyboard went to a piece that is out of sight: the page goes back to it
    const back = (e: FocusEvent) => { if (cut > 0 && !keep.current?.contains(e.target as Node)) page.scrollTop -= past; };
    page.addEventListener('scroll', look, { passive: true });
    el.addEventListener('focusin', back);
    const size = new ResizeObserver(look);
    size.observe(el);
    return () => { page.removeEventListener('scroll', look); el.removeEventListener('focusin', back); size.disconnect(); };
  }, []);
}
