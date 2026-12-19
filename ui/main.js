// Сторінка вікна: слоти жестів, вибір дії, стан зв'язку. Дані приходять від app.py через window.py.
import { CapScene } from './cap.js';
import { GLYPHS } from './glyphs.js';

const $ = (selector) => document.querySelector(selector);
const api = () => window.pywebview.api;
const send = (message) => api().send(message);

const body = document.body;
const scene = new CapScene($('#scene'));
const slots = {};                        // жест -> { el, dx, dy, ... }
const icons = new Map();                 // що запускати -> адреса картинки
let config = { actions: {}, apps: {} };
let words = { gestures: {}, presets: [], nothing: '', run: '' };
let problems = {};
let capName = '';
let apps = null;                         // [[назва, що запускати], ...]

// Коди значків шрифту Segoe Fluent Icons, який є у Windows.
const ic = (code) => `<i class="ic">&#x${code};</i>`;
const PRESET_ICONS = {
  'Гучність +': 'E995', 'Гучність −': 'E993', 'Вимкнути / увімкнути звук': 'E74F', 'Пауза / відтворення': 'E768',
  'Наступний трек': 'E893', 'Попередній трек': 'E892', 'Прокрутка вгору': 'E74A', 'Прокрутка вниз': 'E74B',
  'Знімок екрана': 'E7A8', 'Показати робочий стіл': 'E7F4', 'Диспетчер завдань': 'E9D9',
  'Попереднє вікно (Alt+Tab)': 'E7C4', "Заблокувати комп'ютер": 'E72E',
};

// ---------- слоти ----------

function make(tag, className, html = '') {
  const el = document.createElement(tag);
  el.className = className;
  el.innerHTML = html;
  return el;
}

function buildSlots() {
  for (const [name, title] of Object.entries(words.gestures)) {
    const el = make('button', 'slot', `<span class="flash"></span><span class="top">${GLYPHS[name]}<span class="name"></span></span><span class="act"></span>`);
    el.style.gridArea = name;
    el.querySelector('.name').textContent = title;
    el.addEventListener('click', () => openPicker(name));
    $('#grid').append(el);
    slots[name] = { el, flash: el.querySelector('.flash') };
  }
  layout();
}

const isLink = (text) => /^"?([a-z]:\\|[a-z][\w.-]+:\/\/)/i.test(text);

// Значення з налаштувань -> що намалювати.
function describe(value) {
  if (!value || value === words.nothing) return null;
  if (value.startsWith(words.run)) {
    const label = value.slice(words.run.length);
    return { label, target: config.apps[label] };
  }
  if (isLink(value)) {
    const clean = value.replaceAll('"', '');
    const label = /^[a-z]:\\/i.test(clean) ? clean.split('\\').pop() : clean.replace(/^https?:\/\/(www\.)?/i, '').replace(/\/$/, '');
    return { label, target: clean };
  }
  if (value in PRESET_ICONS) return { label: value, glyph: PRESET_ICONS[value] };
  return { keys: value.split('+').map((k) => k.trim()).filter(Boolean).map((k) => k.length > 1 ? k[0].toUpperCase() + k.slice(1) : k.toUpperCase()) };
}

function picture(it) {
  if (it.glyph) return make('span', 'badge', ic(it.glyph));
  const img = document.createElement('img');
  img.alt = '';
  img.draggable = false;
  loadIcon(it.target).then((src) => {
    if (src) img.src = src;
    else img.replaceWith(make('span', 'badge', ic(/^https?:/i.test(it.target) ? 'E774' : 'E8A5')));
  });
  return img;
}

function fillSlot(name) {
  const { el } = slots[name];
  const act = el.querySelector('.act');
  const it = describe(config.actions[name]);
  act.replaceChildren();
  el.classList.toggle('empty', !it);
  el.classList.toggle('bad', name in problems);
  el.title = problems[name] ?? '';
  if (problems[name]) {
    act.append(make('span', 'badge', ic('E7BA')), make('span', 'label'));
    act.lastChild.textContent = problems[name];
  } else if (!it) {
    act.append(make('span', 'badge', ic('E710')), 'Призначити');
  } else if (it.keys) {
    act.append(make('span', 'keys'));
    for (const key of it.keys) act.lastChild.append(Object.assign(document.createElement('kbd'), { textContent: key }));
  } else {
    act.append(picture(it), make('span', 'label'));
    act.lastChild.textContent = it.label;
  }
}

function fired({ name, phase, sent }) {
  const slot = slots[name];
  if (name === 'button_held') slot.el.classList.toggle('down', phase === 'down');
  if (phase === 'up') return;
  slot.el.classList.toggle('off', !sent);
  slot.flash.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 650, easing: 'cubic-bezier(.2,.6,.3,1)' });
  const glyph = slot.el.querySelector('.top svg');
  glyph.animate([{ color: '#eceef0', transform: 'scale(1.22)' }, { transform: 'scale(1)' }], { duration: 500, easing: 'cubic-bezier(.2,1.5,.4,1)' });
  const act = slot.el.querySelector('.act');
  if (sent) act.animate([{ transform: 'translateY(0)' }, { transform: 'translateY(-4px)' }, { transform: 'translateY(0)' }], { duration: 420, easing: 'ease-out' });
  if (name === 'shake') scene.waves.add(1.1);
  if (name.startsWith('flip')) scene.waves.add(.175);              // ледь помітна: головна хвиля від натискання
  if (name.startsWith('rot')) scene.motion.mark();
  wake();
}

// ---------- іконки програм: просимо пачками ----------

let wanted = new Map();

function loadIcon(target) {
  if (!target) return Promise.resolve('');
  if (!icons.has(target)) {
    icons.set(target, new Promise((done) => {
      if (!wanted.size) setTimeout(fetchIcons, 15);
      wanted.set(target, done);
    }));
  }
  return icons.get(target);
}

async function fetchIcons() {
  const batch = wanted;
  wanted = new Map();
  const all = [...batch.keys()];
  for (let i = 0; i < all.length; i += 12) {
    const part = all.slice(i, i + 12);
    const got = await api().icons(part).catch(() => ({}));
    for (const target of part) batch.get(target)(got[target] ?? '');
  }
}

// ---------- вибір дії ----------

const picker = $('#picker');
const query = $('#query');
let current = null;
let recording = false;

function openPicker(name) {
  current = name;
  $('#picker-title').textContent = words.gestures[name];
  $('#picker-glyph').innerHTML = GLYPHS[name];
  $('#clear').hidden = !describe(config.actions[name]);
  query.value = '';
  setRecording(false);
  showList();
  picker.showModal();
  query.focus();
  if (!apps) api().apps().then((list) => { apps = list; }, () => { apps = []; }).then(() => picker.open && showList());
}

function choose(value, target) {
  send({ do: 'action', gesture: current, value, target });
  picker.close();
}

function option(it, pick, chosen) {
  const el = make('button', 'option');
  if (it.keys) el.append(make('span', 'badge', ic('E765')));
  else el.append(picture(it));
  const label = document.createElement('span');
  label.textContent = it.label ?? it.keys.join(' + ');
  el.append(label);
  el.classList.toggle('chosen', chosen);
  el.addEventListener('click', pick);
  return el;
}

function showList() {
  const text = query.value.trim();
  const low = text.toLowerCase();
  const now = config.actions[current];
  const fits = (label) => label.toLowerCase().includes(low);
  const groups = [];
  const typed = text && (isLink(text) || /^[a-z0-9;=,\-./`[\]\\']+(\s*\+\s*[a-z0-9;=,\-./`[\]\\']+)*$/i.test(text) && (text.includes('+') || /^f\d+$/i.test(text)));
  if (typed) {
    const it = describe(text);
    const el = option({ ...it, label: isLink(text) ? `Відкривати ${it.label}` : `Натискати ${it.keys.join(' + ')}` }, () => choose(text));
    el.classList.add('wide');
    groups.push(['', [el]]);
  }
  const actions = Object.keys(PRESET_ICONS).filter((p) => words.presets.includes(p) && fits(p));
  groups.push(['Дії', actions.map((p) => option(describe(p), () => choose(p), p === now))]);
  groups.push(['Програми та ігри', (apps ?? []).filter(([label]) => fits(label))
    .map(([label, target]) => option({ label, target }, () => choose(label, target), now === words.run + label))]);
  const keys = words.presets.filter((p) => !(p in PRESET_ICONS) && fits(p));
  groups.push(['Клавіші', keys.map((p) => option(describe(p), () => choose(p), p === now))]);

  const list = $('#list');
  list.replaceChildren();
  for (const [title, options] of groups) {
    if (!options.length) continue;
    if (title) list.append(Object.assign(document.createElement('h3'), { textContent: title }));
    list.append(make('div', 'options'));
    list.lastChild.append(...options);
  }
  if (!apps) list.append(Object.assign(document.createElement('p'), { textContent: 'Завантажую програми…' }));
  else if (!list.children.length) list.append(Object.assign(document.createElement('p'), { textContent: 'Нічого не знайшлося. Спробуй іншу назву або вибери файл.' }));
  if (text) list.querySelector('.option')?.classList.add('first');
  list.scrollTop = 0;
}

const CODES = {
  ControlLeft: 'ctrl', ControlRight: 'ctrl', ShiftLeft: 'shift', ShiftRight: 'shift', AltLeft: 'alt', AltRight: 'alt', MetaLeft: 'win', MetaRight: 'win',
  Escape: 'esc', ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down', Semicolon: ';', Equal: '=', Comma: ',', Minus: '-', Period: '.',
  Slash: '/', Backquote: '`', BracketLeft: '[', Backslash: '\\', BracketRight: ']', Quote: "'",
};
const MODIFIERS = ['ctrl', 'shift', 'alt', 'win'];
const keyName = (code) => CODES[code] ?? code.replace(/^(Key|Digit)/, '').toLowerCase();

function setRecording(on) {
  recording = on;
  $('#record').classList.toggle('recording', on);
  $('#record span').textContent = on ? 'Натисни клавіші…' : 'Записати клавіші';
}

document.addEventListener('keydown', (e) => {
  if (!recording) return;
  e.preventDefault();
  e.stopPropagation();
  const key = keyName(e.code);
  if (MODIFIERS.includes(key)) return;
  const held = [e.ctrlKey && 'ctrl', e.shiftKey && 'shift', e.altKey && 'alt', e.metaKey && 'win'].filter(Boolean);
  setRecording(false);
  choose([...held, key].join('+'));
}, true);

$('#record').addEventListener('click', () => { setRecording(!recording); $('#record').blur(); });
$('#file').addEventListener('click', async () => {
  const path = await api().pick_file();
  if (path) choose(path.split('\\').pop().replace(/\.[^.]+$/, ''), path);
});
$('#clear').addEventListener('click', () => choose(words.nothing));
$('#picker-close').addEventListener('click', () => picker.close());
picker.addEventListener('click', (e) => e.target === picker && picker.close());
picker.addEventListener('close', () => setRecording(false));
query.addEventListener('input', showList);
query.addEventListener('keydown', (e) => e.key === 'Enter' && $('#list .first')?.click());

// ---------- вирівнювання моделі ----------
// Датчик не знає, де екран і як у корпусі повернута літера. Два прості кроки це підказують.

const aligner = $('#aligner');
let aligning = 0;
let lean = { most: 0, x: 0, y: 0 };

function alignStep(step) {
  aligning = step;
  const [title, text, button] = step === 1
    ? ['Поклади кришечку рівно', 'Літера Т має дивитися вгору, а її ніжка на тебе.', 'Лежить рівно']
    : ['Тепер підніми ближчий край', 'Злегка піднеси край біля ніжки літери Т і поклади назад. Помічу сам.', 'Чекаю на нахил…'];
  aligner.querySelector('h2').textContent = title;
  aligner.querySelector('p').textContent = text;
  aligner.querySelector('.main').textContent = button;
  aligner.querySelector('.main').disabled = step === 2;
}

$('#flip').addEventListener('click', () => send({ do: 'flip' }));
$('#align').addEventListener('click', () => { alignStep(1); aligner.show(); });
aligner.querySelector('.cancel').addEventListener('click', () => { aligning = 0; aligner.close(); });
aligner.querySelector('.main').addEventListener('click', () => {
  send({ do: 'upright' });
  scene.straighten();
  lean = { most: 0, x: 0, y: 0 };
  alignStep(2);
});

function watchLean() {
  const up = scene.motion.up(scene.up);
  const tilt = Math.hypot(up.x, up.y);
  if (tilt > lean.most) lean = { most: tilt, x: up.x, y: up.y };
  if (lean.most > .3 && tilt < .12) {    // підняв щонайменше на 17° і поклав назад
    aligning = 0;
    scene.mount = Math.atan2(lean.y, lean.x) + Math.PI / 2;               // ніжка Т дивиться туди, де підняли
    scene.straighten();
    send({ do: 'set', mount: scene.mirror(scene.mount) * 180 / Math.PI });
    aligner.close();
    scene.waves.add(.8);
  }
}

// ---------- стан і налаштування ----------

const STATES = { connected: 'Підключено', connecting: 'Підключаюся…', searching: 'Шукаю…', paused: 'Відключено', error: 'Помилка Bluetooth' };

// Зсув гіроскопа в кожної кришечки свій. Пам'ятаємо його, щоб модель не повзла, поки кришечка в руці.
const biasKey = (name) => `bias ${name}`;

function showState(s) {
  const awake = s.state === 'connected';
  body.classList.toggle('asleep', !awake);
  if (!awake) scene.motion.reset();
  else if (!scene.motion.ready) scene.motion.bias.fromArray(JSON.parse(localStorage.getItem(biasKey(s.name)) ?? '[0,0,0]'));
  capName = s.name;
  scene.asleep = !awake;
  scene.searching = s.state === 'searching' || s.state === 'connecting';
  if (!awake) scene.setPressed(false);
  if (!awake && aligner.open) aligner.close();
  $('#hint').textContent = s.state === 'searching' ? 'Натисни кнопку на кришечці, щоб вона прокинулась' : s.state === 'error' ? s.text : '';
  $('#cap-name').textContent = s.name || 'Кришечка';
  $('#cap-state').textContent = STATES[s.state];
  $('#toggle').textContent = s.state === 'paused' ? 'Підключити' : 'Відключити';
  $('#toggle').title = s.toggle;
  const battery = $('#battery');
  battery.hidden = s.battery == null;
  battery.classList.toggle('low', s.battery < 15);
  battery.querySelector('b').textContent = `${s.battery}%`;
  battery.querySelector('.cells').style.setProperty('--level', s.battery ?? 0);
  wake();
}

function showSettings(message) {
  config = message.config;
  problems = message.problems;
  for (const name in slots) fillSlot(name);
  $('#enabled').checked = config.enabled;
  $('#reverse').checked = config.reverse;
  $('#step').textContent = `${config.step}°`;
  body.classList.toggle('disabled', !config.enabled);
  scene.setSensor(config.mount * Math.PI / 180, config.up_sign < 0);
  scene.setStep(config.step);
  scene.dial.enabled = config.enabled;
  wake();
}

$('#toggle').addEventListener('click', () => send({ do: 'toggle' }));
$('#enabled').addEventListener('change', (e) => send({ do: 'set', enabled: e.target.checked }));
$('#reverse').addEventListener('change', (e) => send({ do: 'set', reverse: e.target.checked }));
for (const [id, by] of [['#less', -5], ['#more', 5]]) {
  $(id).addEventListener('click', () => send({ do: 'set', step: Math.max(5, Math.min(90, config.step + by)) }));
}

let noteTimer = 0;
function showNote(text) {
  $('#note').textContent = text;
  $('#note').classList.add('on');
  clearTimeout(noteTimer);
  noteTimer = setTimeout(() => $('#note').classList.remove('on'), 6000);
}

// ---------- розкладка й анімація ----------

function layout() {
  const stage = $('#stage').getBoundingClientRect();
  const center = { x: stage.x + stage.width / 2, y: stage.y + stage.height / 2 };
  scene.resize(innerWidth, innerHeight, center, Math.min(stage.height * .4, stage.width * .25));
  for (const el of document.querySelectorAll('.slot, .tile')) {
    el.style.transform = '';
    const box = { x: el.offsetLeft, y: el.offsetTop, w: el.offsetWidth, h: el.offsetHeight };
    el.style.setProperty('--cx', `${center.x - box.x}px`);
    el.style.setProperty('--cy', `${center.y - box.y}px`);
    el.wave = { dx: box.x + box.w / 2 - center.x, dy: box.y + box.h / 2 - center.y };
  }
  wake();
}
addEventListener('resize', layout);

let waving = false;
function moveTiles() {
  const active = scene.waves.list.length > 0;
  if (!active && !waving) return;
  waving = active;
  for (const el of document.querySelectorAll('.slot, .tile')) {
    const { dx, dy } = el.wave;
    const h = active ? scene.waves.height(dx, dy) : 0;
    const d = Math.hypot(dx, dy);
    el.style.transform = h ? `translate(${(dx / d * h * 9).toFixed(2)}px, ${(dy / d * h * 9).toFixed(2)}px) scale(${(1 + h * .035).toFixed(4)})` : '';
    el.style.setProperty('--lit', Math.max(0, Math.min(1, h * 1.5)).toFixed(3));
  }
}

const FRAME = 6.5;                      // мс: частіше не малюємо, щоб не забирати відеокарту в гри. Датчик дає 52 кадри за секунду
let running = false;
let before = 0;
function wake() {
  scene.still = 0;
  if (running) return;
  running = true;
  before = performance.now();
  requestAnimationFrame(draw);
}

function draw(now) {
  if (now - before < FRAME && now >= before) return void requestAnimationFrame(draw);
  const dt = Math.max(0, Math.min(.05, (now - before) / 1000));
  before = now;
  running = scene.step(dt);
  scene.render();
  moveTiles();
  if (running) requestAnimationFrame(draw);
}

// ---------- повідомлення ----------

let learned = '';
function onFrame(frame) {
  scene.motion.push(frame, (frame[7] ?? 0) * (config.reverse ? -1 : 1) * Math.PI / 180);
  scene.setPressed(Boolean(frame[6]));
  if (aligning === 2) watchLean();
  if (scene.motion.calm > 3 && learned !== capName) {                     // полежала три секунди: зсув вивчено
    learned = capName;
    localStorage.setItem(biasKey(capName), JSON.stringify(scene.motion.bias.toArray()));
  }
  if (!running && scene.stirred()) wake();
}

const handlers = {
  hello(message) {
    words = message;
    buildSlots();
    showSettings(message);
    body.classList.add('ready');
  },
  settings: showSettings,
  state: showState,
  gesture: fired,
  note: (message) => showNote(message.text),
};

window.chrome.webview.addEventListener('message', ({ data }) => Array.isArray(data) ? onFrame(data) : handlers[data.type]?.(data));

if (window.pywebview?.api?.send) send({ do: 'ready' });
else addEventListener('pywebviewready', () => send({ do: 'ready' }), { once: true });
