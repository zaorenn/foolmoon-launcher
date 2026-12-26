import { useMemo } from 'react';
import { markFor } from './mark';
import { useWorn } from './worn';

/** The FoolMoon mark in the material the windows wear; small sizes take the drawing with thicker lines. */
export function Logo({ size = 32 }: { size?: number }) {
  const x = useWorn(), src = useMemo(() => markFor(x, size), [x, size]);
  return <img className="logo" src={src} width={size} height={size} alt="" draggable={false} />;
}
