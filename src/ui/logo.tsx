import { MARK } from './mark';

/** The FoolMoon mark; small sizes take the drawing with thicker lines. */
export function Logo({ size = 32 }: { size?: number }) {
  return <img className="logo" src={size <= 36 ? MARK.small : MARK.big} width={size} height={size} alt="" draggable={false} />;
}
