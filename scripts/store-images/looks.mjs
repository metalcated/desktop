// The looks. "Envelope" is `flapped` for screens and `letter` for artwork, with `ink` for dark mode.
import { NAME, TAGLINE, TONES, INK, PAPER, envelope, tile, open, layer, phone, windowed, headline, page, at, rounded } from './art.mjs';

/** The tile and the name; in the middle of `w` when one is given. */
export const wordmark = (x, y, size, color, tone = TONES.violet, z = 3, w = 0) => `
<div style="position:absolute;left:${x}px;top:${y}px;z-index:${z};${w ? `width:${w}px;justify-content:center;` : ''}display:flex;align-items:center;gap:${size * 0.34}px;font:600 ${size}px/1 Geist;letter-spacing:${-size * 0.035}px;color:${color}">${tile(size * 1.35, tone)}<span>${NAME}</span></div>`;

/** A letter for pictures that may not show a device: a sheet with a heading and lines. */
export const sheet = (x, y, w, h, tone, z = 1) => {
  const line = (t, l, width, c, th = 0.05) => `<div style="${at(w * l, h * t, w * width, w * th, `background:${c};border-radius:99px`)}"></div>`;
  return `<div style="${at(x, y, w, h, `z-index:${z};background:${PAPER};border-radius:${w * 0.07}px;overflow:hidden`)}">
  ${line(0.12, 0.1, 0.36, '#FF6A5C', 0.065)}${line(0.25, 0.1, 0.8, tone.tint)}${line(0.34, 0.1, 0.8, tone.tint)}${line(0.43, 0.1, 0.62, tone.tint)}${line(0.52, 0.1, 0.74, tone.tint)}</div>`;
};

// 1. Letter: each picture is an open envelope, and the app is the letter in it.
export const letter = {
  phone(w, h, { shot, text, tone = TONES.violet, mode }) {
    const pw = w * 0.76, px = (w - pw) / 2, py = h * 0.225;
    const e = open(-w * 0.035, h * 0.76, w * 1.07, h * 0.3, tone, { flap: 0.62, dip: 0.34, corner: 0.06 });
    return page(w, h, tone.tint, `${headline(text, w * 0.07, h * 0.058, w * 0.86, w * 0.099, INK)}
    ${layer(w, h, e.back, 0)}${phone(shot, px, py, pw, { mode })}${layer(w, h, e.pocket, 2)}`);
  },
  mac(w, h, { shot, text, tone = TONES.violet, mode }) {
    const ww = w * 0.74, x = (w - ww) / 2, y = h * 0.225;
    const e = open(w * 0.05, h * 0.74, w * 0.9, h * 0.36, tone, { flap: 0.5, dip: 0.42, corner: 0.035 });
    return page(w, h, tone.tint, `${headline(text, w * 0.1, h * 0.075, w * 0.8, w * 0.04, INK)}
    ${layer(w, h, e.back, 0)}${windowed(shot, x, y, ww, { mode })}${layer(w, h, e.pocket, 2)}`);
  },
  feature(w, h, tone = TONES.violet, line = TAGLINE) {
    const ew = Math.min(w * 0.4, h * 0.82), ex = w * 0.945 - ew, ey = h * 0.47, eh = h * 0.4;
    const e = open(ex, ey, ew, eh, tone, { flap: 0.55, dip: 0.36, corner: 0.09 });
    return page(w, h, tone.tint, `${wordmark(w * 0.065, h * 0.285, h * 0.115, INK)}
    ${headline(line, w * 0.065, h * 0.485, w * 0.44, h * 0.1, INK, { align: 'left', weight: 500 })}
    ${layer(w, h, e.back, 0)}${sheet(ex + ew * 0.11, h * 0.15, ew * 0.78, h * 0.66, tone)}${layer(w, h, e.pocket, 2)}`);
  },
  hero(w, h, { shot, tone = TONES.violet }) {
    const ww = w * 0.6, x = (w - ww) / 2, y = h * 0.085;
    const e = open(w * 0.13, h * 0.56, w * 0.74, h * 0.56, tone, { flap: 0.46, dip: 0.28, corner: 0.05 });
    return page(w, h, tone.tint, `${layer(w, h, e.back, 0)}${windowed(shot, x, y, ww)}${layer(w, h, e.pocket, 2)}`);
  },
};

// 2. Flap: the whole picture is the envelope; its flap carries the words.
const flap = (w, h, y0, tip, tone, line) => layer(w, h, `
<path d="${rounded([[-w * 0.2, -h, 0], [w * 1.2, -h, 0], [w * 1.2, y0 - (tip - y0) * 0.4, 0], [w / 2, tip, w * 0.11], [-w * 0.2, y0 - (tip - y0) * 0.4, 0]])}" fill="${tone.base}" stroke="${PAPER}" stroke-width="${line}"/>`, 0);
export const flapped = {
  phone(w, h, { shot, text, tone = TONES.violet, mode }) {
    const pw = w * 0.8, px = (w - pw) / 2;
    return page(w, h, tone.tint, `${flap(w, h, h * 0.27, h * 0.44, tone, w * 0.035)}${headline(text, w * 0.07, h * 0.062, w * 0.86, w * 0.099, tone.on)}
    ${phone(shot, px, h * 0.245, pw, { mode })}`);
  },
  mac(w, h, { shot, text, tone = TONES.violet, frame = windowed, width = 0.8, top = 0.225, mode }) {
    const ww = w * width, x = (w - ww) / 2;
    return page(w, h, tone.tint, `${flap(w, h, h * 0.36, h * 0.74, tone, w * 0.014)}${headline(text, w * 0.1, h * 0.075, w * 0.8, w * 0.042, tone.on)}${frame(shot, x, h * top, ww, { mode })}`);
  },
  feature(w, h, tone = TONES.violet) {
    return page(w, h, tone.tint, `${flap(w, h, h * 0.52, h * 0.93, tone, h * 0.045)}
    <div style="position:absolute;left:0;top:${h * 0.13}px;width:${w}px;z-index:3;text-align:center;color:${tone.on};font:600 ${h * 0.23}px/1 Geist;letter-spacing:${-h * 0.009}px">${NAME}</div>
    ${headline(TAGLINE, w * 0.1, h * 0.415, w * 0.8, h * 0.088, tone.on, { weight: 500 })}`);
  },
  hero(w, h, { shot, tone = TONES.violet }) {
    const ww = w * 0.6, x = (w - ww) / 2;
    return page(w, h, tone.tint, `${flap(w, h, h * 0.42, h * 0.92, tone, w * 0.014)}${windowed(shot, x, h * 0.14, ww)}`);
  },
};

// 3. Ink: near-black, the app in dark, one colour at a time.
const seam = (w, h, y0, tip, tone, line) => layer(w, h, `<path d="${rounded([[-w * 0.3, y0 - (tip - y0) * 0.6, 0], [w / 2, tip, w * 0.13], [w * 1.3, y0 - (tip - y0) * 0.6, 0], [w * 1.3, -h * 9, 0], [-w * 0.3, -h * 9, 0]])}" fill="none" stroke="${tone.base}" stroke-width="${line}"/>`, 0);
export const ink = {
  phone(w, h, { shot, text, tone = TONES.violet }) {
    const pw = w * 0.8, px = (w - pw) / 2;
    return page(w, h, INK, `${seam(w, h, h * 0.36, h * 0.6, tone, w * 0.085)}${headline(text, w * 0.08, h * 0.062, w * 0.84, w * 0.099, PAPER)}
    ${phone(shot, px, h * 0.245, pw, { edge: tone.base, mode: 'dark' })}`);
  },
  mac(w, h, { shot, text, tone = TONES.violet, frame = windowed, width = 0.8, top = 0.225 }) {
    const ww = w * width, x = (w - ww) / 2;
    return page(w, h, INK, `${seam(w, h, h * 0.42, h * 0.86, tone, w * 0.036)}${headline(text, w * 0.1, h * 0.075, w * 0.8, w * 0.042, PAPER)}${frame(shot, x, h * top, ww, { edge: tone.base, line: w * 0.0022, mode: 'dark' })}`);
  },
  feature(w, h, tone = TONES.violet) {
    return page(w, h, INK, `${wordmark(w * 0.065, h * 0.285, h * 0.115, PAPER, tone)}
    ${headline(TAGLINE, w * 0.065, h * 0.485, w * 0.42, h * 0.105, PAPER, { align: 'left', weight: 500 })}
    <div style="position:absolute;left:${w * 0.54}px;top:${h * 0.2}px">${envelope(w * 0.4, { body: tone.base, seam: INK, fold: tone.lite })}</div>`);
  },
  hero(w, h, { shot, tone = TONES.violet }) {
    const ww = w * 0.6, x = (w - ww) / 2;
    return page(w, h, INK, `${seam(w, h, h * 0.44, h * 0.96, tone, w * 0.04)}${windowed(shot, x, h * 0.14, ww, { edge: tone.base, line: w * 0.0022, mode: 'dark' })}`);
  },
};
