// The URL of the logo page (SPEC §6.7): `/logo?name=Morra&style=groove&seed=8&slider=50`.
import { logoNameQuery } from '../paths';

/** The logos shown together: seeds in a row. */
export const LOGOS = 6;
/** The largest seed of a URL. */
export const MAX_SEED = 999_999_999;
/** The middle of the slider, which the styles are judged at. */
export const MIDDLE = 50;

export interface LogoOptions {
  name: string;
  /** A style id of the engine; blank or unknown means its first style. */
  style: string;
  /** The seed of the chosen logo. */
  seed: number;
  /** The slider in per cent, from readable (0) to extreme (100). */
  slider: number;
}

/** The query of a logo page with everything it shows. */
export function logoQuery({ name, style, seed, slider }: LogoOptions) {
  return `${logoNameQuery(name)}&style=${encodeURIComponent(style)}&seed=${seed}&slider=${slider}`;
}

/** The options of a page URL's query. A value that doesn't fit gives the default. */
export function logoOptions(params: Pick<URLSearchParams, 'get'>): LogoOptions {
  const number = (key: string, max: number, fallback: number) => {
    const value = params.get(key) ?? '';
    return /^\d+$/.test(value) && Number(value) <= max ? Number(value) : fallback;
  };
  return {
    name: (params.get('name') ?? '').trim(),
    style: params.get('style') ?? '',
    seed: number('seed', MAX_SEED, 0),
    slider: number('slider', 100, MIDDLE),
  };
}
