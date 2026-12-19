// Картинки до вирівнювання: як покласти кришечку (згори) і який край підняти (збоку).
import { t } from './i18n.js';

// Літера Т тими ж плашками, що й на 3D-моделі (cap.js), у радіусах кришечки, Y догори.
function letter(cx, cy, R) {
  const X = (x) => (cx + x * R).toFixed(2);
  const Y = (y) => (cy - y * R).toFixed(2);
  const r = .094 * R;
  // Прямокутник із власним заокругленням кожного кута: tl, tr, br, bl, як їх видно на екрані.
  const box = (x0, y0, x1, y1, [tl, tr, br, bl]) => {
    const [l, rt, top, b] = [+X(x0), +X(x1), +Y(y1), +Y(y0)];
    return `M${l + tl} ${top}H${rt - tr}${tr ? `A${tr} ${tr} 0 0 1 ${rt} ${top + tr}` : ''}V${b - br}${br ? `A${br} ${br} 0 0 1 ${rt - br} ${b}` : ''}`
      + `H${l + bl}${bl ? `A${bl} ${bl} 0 0 1 ${l} ${b - bl}` : ''}V${top + tl}${tl ? `A${tl} ${tl} 0 0 1 ${l + tl} ${top}` : ''}Z`;
  };
  const fillet = (x, y, ax, ay, f = .05) => `M${X(x)} ${Y(y)}L${X(x + ax * f)} ${Y(y)}Q${X(x)} ${Y(y)} ${X(x)} ${Y(y + ay * f)}Z`;
  return [
    box(-.505, -.035, .1, .153, [r, 0, 0, r]),
    box(-.092, -.435, .1, .153, [0, 0, r, r]),
    box(.1, .153, .5, .341, [r * .9, r, r, 0]),
    fillet(.1, .153, -1, 1), fillet(.1, .153, 1, -1), fillet(-.092, -.035, -1, -1),
  ].join('');
}

const DEFS = `<defs>
  <radialGradient id="metal" cx=".38" cy=".3" r=".85"><stop offset="0" stop-color="#eef0f2"/><stop offset=".55" stop-color="#b9bcc1"/><stop offset="1" stop-color="#7d8186"/></radialGradient>
  <linearGradient id="skirt" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#d6d9dc"/><stop offset="1" stop-color="#83878c"/></linearGradient>
  <radialGradient id="face" cx=".42" cy=".3" r=".8"><stop offset="0" stop-color="#f4f5f6"/><stop offset=".6" stop-color="#c9ccd0"/><stop offset="1" stop-color="#9a9ea3"/></radialGradient>
  <linearGradient id="desk" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".015"/><stop offset="1" stop-color="#fff" stop-opacity=".07"/></linearGradient>
  <filter id="soft" x="-20%" y="-40%" width="140%" height="180%"><feGaussianBlur stdDeviation="3.5"/></filter>
  <marker id="tip" viewBox="0 0 10 10" refX="5" refY="5" markerWidth="5" markerHeight="5" orient="auto-start-reverse"><path d="M1 1.5 8 5 1 8.5" fill="none" stroke="#4dff8f" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></marker>
</defs>`;

const label = (x, y, text, anchor = 'middle') => `<text x="${x}" y="${y}" text-anchor="${anchor}">${text}</text>`;

// Крок 1: стіл у перспективі. Екран на дальньому краю, кришечка лягає на стіл літерою Т догори,
// а ніжка Т дивиться на тебе: туди веде зелена стрілка.
export function topView() {
  const [cx, cy, rx, ry, h] = [122, 106, 56, 31, 10];
  let teeth = '';
  for (let i = 0, n = 22; i <= n; i++) {
    const a = Math.PI * i / n;
    teeth += `L${(cx + Math.cos(a) * rx).toFixed(1)} ${(cy + h + Math.sin(a) * ry - (i % 2 ? 2.6 : 0)).toFixed(1)}`;
  }
  return `<svg viewBox="0 0 244 192" aria-hidden="true">${DEFS}
    <path d="M58 66H186L238 176H6Z" fill="url(#desk)"/>
    <path class="table" d="M58 66H186M58 66 6 176M186 66l52 110"/>
    <g class="line"><rect x="70" y="6" width="104" height="50" rx="5" fill="rgb(255 255 255 / .03)"/><path d="M122 56v8M108 65h28"/></g>
    ${label(122, 35, t('screen'))}
    <ellipse class="shade" cx="${cx}" cy="${cy + h + 4}" rx="${rx * 1.02}" ry="${ry * .95}" fill="#000" opacity=".6" filter="url(#soft)"/>
    <g class="drop">
      <path d="M${cx + rx} ${cy}${teeth}L${cx - rx} ${cy}A${rx} ${ry} 0 0 0 ${cx + rx} ${cy}Z" fill="url(#skirt)"/>
      <ellipse cx="${cx}" cy="${cy}" rx="${rx}" ry="${ry}" fill="url(#face)" stroke="rgb(255 255 255 / .6)" stroke-width=".8"/>
      <path d="${letter(cx, cy, rx * 1.02)}" fill="#141517" transform="translate(0 ${cy}) scale(1 ${ry / rx}) translate(0 ${-cy})"/>
    </g>
    <path class="arrow nudge" d="M${cx} ${cy + ry + h + 5}V170" marker-end="url(#tip)"/>
    ${label(122, 189, t('you'))}
  </svg>`;
}

// Крок 2: збоку. Екран ліворуч, ти праворуч; ближчий до тебе край піднімається.
export function sideView() {
  let teeth = '';
  for (let x = 163; x > 97; x -= 5) teeth += `L${x - 2.5} 115L${x - 5} 120`;
  return `<svg viewBox="12 0 244 140" aria-hidden="true">${DEFS}
    <path class="table" d="M8 120H252"/>
    <g class="line"><rect x="30" y="22" width="9" height="62" rx="2.5"/><path d="M34.5 84v36M22 120h25"/></g>
    ${label(35, 14, t('screen'))}
    <g class="line"><circle cx="230" cy="50" r="10"/><path d="M216 120V86c0-9 6-15 14-15s14 6 14 15v34"/><path class="hand" d="M220 84c-10 10-24 18-46 20"/></g>
    ${label(230, 30, t('you'))}
    <g class="lift">
      <path d="M95 106H165L163 120${teeth}L97 120Z" fill="url(#skirt)"/>
      <path d="M95.5 106.5c0-4 2.5-6.5 7-6.5h55c4.5 0 7 2.5 7 6.5z" fill="#e3e5e8"/>
    </g>
    <path class="arrow" d="M180 92c6-10 6-20 0-30" marker-end="url(#tip)"/>
  </svg>`;
}

export function doneView() {
  return `<svg viewBox="0 0 260 150" aria-hidden="true">
    <circle cx="130" cy="75" r="42" fill="rgb(77 255 143 / .12)" stroke="#4dff8f" stroke-width="2.5"/>
    <path d="M110 76l14 14 27-28" fill="none" stroke="#4dff8f" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>
  </svg>`;
}
