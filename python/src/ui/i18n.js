// Написи вікна. Кожна мова лежить у спільній теці assets/lang/<код>.json (розділ "ui"), список мов дає app.py.
// Готові дії зберігаються в налаштуваннях українською назвою, тож тут вона лише перекладається для показу.
const BASE = 'uk';
const loaded = {};
let words = {};
let base = {};
export let lang = BASE;

async function load(code) {
  if (!(code in loaded)) {
    loaded[code] = fetch(`/assets/lang/${code}.json`).then((r) => r.json()).then((d) => d.ui ?? {}).catch(() => ({}));
  }
  return loaded[code];
}

export async function setLang(code) {
  [base, words] = await Promise.all([load(BASE), load(code)]);
  lang = code;
  document.documentElement.lang = code;
  for (const el of document.querySelectorAll('[data-t]')) el.textContent = t(el.dataset.t);
  for (const el of document.querySelectorAll('[data-t-title]')) el.title = t(el.dataset.tTitle);
  for (const el of document.querySelectorAll('[data-t-label]')) el.setAttribute('aria-label', t(el.dataset.tLabel));
  for (const el of document.querySelectorAll('[data-t-hint]')) el.placeholder = t(el.dataset.tHint);
  for (const el of document.querySelectorAll('[data-t-tip]')) el.dataset.tip = t(el.dataset.tTip);
}

export function t(key, ...args) {
  let text = words[key] ?? base[key] ?? key;
  for (const arg of args) text = text.replace('{}', arg);
  return text;
}

const part = (group, key) => words[group]?.[key] ?? base[group]?.[key];
export const gestureName = (name) => part('gestures', name) ?? name;
export const stateName = (state) => part('states', state) ?? '';
export const presetName = (preset) => words.presets?.[preset] ?? preset;
