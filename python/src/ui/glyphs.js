// Значки жестів: кришечка згори (коло) або збоку, намальовані однією лінією.
const svg = (inside) => `<svg viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${inside}</svg>`;
const dot = (x, r = 2.1) => `<circle cx="${x}" cy="14" r="${r}" fill="currentColor" stroke="none"/>`;
const ring = '<circle cx="14" cy="14" r="10"/>';
const turn = '<path d="M23.4 14a9.4 9.4 0 1 1-2.9-6.8"/><path d="M21.2 2.6v5h-5"/>';
const left = (inside) => `<g transform="matrix(-1 0 0 1 28 0)">${inside}</g>`;
const side = '<path d="M7.200 16.200c0-1.600 1.100-2.700 2.700-2.700h8.200c1.600 0 2.700 1.100 2.700 2.700z"/><path d="M6.600 16.200h14.800l-.800 4.300-1.800-1.100-1.800 1.100-1.800-1.100-1.700 1.100-1.800-1.100-1.800 1.100-1.800-1.100-1.800 1.100z"/>';
// Тап: стукнули по краю кришечки, від місця удару йдуть брижі. Один тап одна хвиля, подвійний дві.
const body = '<circle cx="13" cy="15" r="8.500"/>';
const ripple = '<path d="M17.960 5.140A4 4 0 0 1 22.860 10.040"/>';
const ripple2 = '<path d="M17.060 1.760A7.500 7.500 0 0 1 26.240 10.940"/>';
const arc = '<path d="M7.500 9.500C10 4.800 18 4.800 20.500 9.500"/><path d="M21.200 5.400l-.700 4.100-4.100-.700"/>';

export const GLYPHS = {
  click: svg(ring + dot(14)),
  click2: svg(ring + dot(11) + dot(17)),
  click3: svg(ring + dot(9) + dot(14) + dot(19)),
  hold: svg(`<circle cx="14" cy="14" r="10" opacity=".35"/><path d="M14 4a10 10 0 1 1-10 10"/>${dot(14, 3)}`),
  button_held: svg(ring + dot(14, 5.6)),
  rot_right: svg(turn),
  rot_left: svg(left(turn)),
  rot_right_held: svg(turn + dot(14, 3)),
  rot_left_held: svg(left(turn) + dot(14, 3)),
  flip_down: svg(`<g transform="matrix(1 0 0 -1 0 34)">${side}</g>${arc}`),
  flip_up: svg(side + left(arc)),
  tap: svg(body + ripple),
  tap2: svg(body + ripple + ripple2),
  shake: svg('<circle cx="14" cy="14" r="6"/><path d="M5.200 8.500a11 11 0 0 0 0 11M22.800 8.500a11 11 0 0 1 0 11"/><path d="M1.700 10.500a14 14 0 0 0 0 7M26.300 10.500a14 14 0 0 1 0 7" opacity=".5"/>'),
};
