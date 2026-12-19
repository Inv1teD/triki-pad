// Значки жестів: кришечка згори (коло) або збоку, намальовані однією лінією.
const svg = (inside) => `<svg viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${inside}</svg>`;
const dot = (x, r = 2.1) => `<circle cx="${x}" cy="14" r="${r}" fill="currentColor" stroke="none"/>`;
const ring = '<circle cx="14" cy="14" r="10"/>';
const turn = '<path d="M23.4 14a9.4 9.4 0 1 1-2.9-6.8"/><path d="M21.2 2.6v5h-5"/>';
const left = (inside) => `<g transform="matrix(-1 0 0 1 28 0)">${inside}</g>`;
const side = '<path d="M5 22.5l2-1.6 2 1.6 2-1.6 3 1.6 3-1.6 2 1.6 2-1.6 2 1.6-2-7.6c-.3-1.1-1.1-1.8-2.3-1.8H9.300c-1.200 0-2 .7-2.300 1.800z"/>';
const arc = '<path d="M7.500 8.200C10.800 4 17.200 4 20.500 8.200"/><path d="M21 4v4.500h-4.500"/>';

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
  flip_down: svg(`<g transform="matrix(1 0 0 -1 0 35.600)">${side}</g>${arc}`),
  flip_up: svg(side + left(arc)),
  shake: svg('<circle cx="14" cy="14" r="6"/><path d="M5.200 8.500a11 11 0 0 0 0 11M22.800 8.500a11 11 0 0 1 0 11"/><path d="M1.700 10.500a14 14 0 0 0 0 7M26.300 10.500a14 14 0 0 1 0 7" opacity=".5"/>'),
};
