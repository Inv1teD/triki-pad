// Сторінка вікна: слоти жестів, вибір дії, стан зв'язку. Дані приходять від app.py через window.py.
import { CapScene } from './cap.js';
import { GLYPHS } from './glyphs.js';
import { ICONS, PRESET_ICONS } from './icons.js';
import { gestureName, lang, presetName, setLang, stateName, t } from './i18n.js';
import { doneView, sideView, topView } from './align-art.js';

const $ = (selector) => document.querySelector(selector);
const api = () => window.pywebview.api;
const send = (message) => api().send(message);

const body = document.body;
const scene = new CapScene($('#scene'));
const slots = {};                        // жест -> { el, dx, dy, ... }
const icons = new Map();                 // що запускати -> адреса картинки
let config = { profiles: [{ name: '', actions: {} }], profile: 0, switch: '', apps: {}, mouse: false, mouse_by: 'tilt', mouse_speed: 5 };
let words = { gestures: {}, presets: [], nothing: '', run: '', next: '', most_profiles: 0 };
let problems = {};
let capName = '';
let apps = null;                         // [[назва, що запускати], ...]

const ic = (name) => ICONS[name];
for (const el of document.querySelectorAll('[data-icon]')) el.outerHTML = ic(el.dataset.icon);

// ---------- слоти ----------

function make(tag, className, html = '') {
  const el = document.createElement(tag);
  el.className = className;
  el.innerHTML = html;
  return el;
}

function buildSlots() {
  for (const name of Object.keys(words.gestures)) {
    const el = make('button', 'slot', `<span class="flash"></span><span class="top">${GLYPHS[name]}<span class="name"></span></span><span class="act"></span>`);
    el.style.gridArea = name;
    el.addEventListener('click', () => openPicker(name));
    $('#grid').append(el);
    slots[name] = { el, flash: el.querySelector('.flash') };
  }
  layout();
}

// Жест перемикання спільний для всіх профілів, решта дій у кожного своя.
const assigned = (name) => config.switch === name ? words.next : config.profiles[config.profile].actions[name];

// Режим мишки забирає кнопку й поворот. Що тоді робить кожен із цих жестів: [значок, напис].
const LEFT = { click: ['mouse_left', 'm_left'], click2: ['mouse_left', 'm_double'], click3: ['mouse_left', 'm_triple'], hold: ['mouse_right', 'm_right'] };
const ROLES = {
  tilt: { ...LEFT, button_held: ['drag', 'm_drag'], rot_right: ['scroll_down', 'm_scroll_down'], rot_left: ['scroll_up', 'm_scroll_up'],
    rot_right_held: ['scroll_side', 'm_scroll_side'], rot_left_held: ['scroll_side', 'm_scroll_side'] },
  turn: { ...LEFT, button_held: ['mouse', 'm_taken'], rot_right: ['arrow_right', 'm_pointer_right'], rot_left: ['arrow_left', 'm_pointer_left'],
    rot_right_held: ['arrow_down', 'm_pointer_down'], rot_left_held: ['arrow_up', 'm_pointer_up'] },
};
const roleOf = (name) => config.mouse && ROLES[config.mouse_by]?.[name];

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
  if (value in PRESET_ICONS) return { label: presetName(value), glyph: PRESET_ICONS[value] };
  return { keys: value.split('+').map((k) => k.trim()).filter(Boolean).map((k) => k.length > 1 ? k[0].toUpperCase() + k.slice(1) : k.toUpperCase()) };
}

function picture(it) {
  if (it.glyph) return make('span', 'badge', ic(it.glyph));
  const img = document.createElement('img');
  img.alt = '';
  img.draggable = false;
  loadIcon(it.target).then((src) => {
    if (src) img.src = src;
    else img.replaceWith(make('span', 'badge', ic(/^[a-z][\w.-]*:\/\//i.test(it.target) && !/^shell:/i.test(it.target) ? 'web' : 'app')));
  });
  return img;
}

function fillSlot(name) {
  const { el } = slots[name];
  el.querySelector('.name').textContent = gestureName(name);
  const act = el.querySelector('.act');
  const it = describe(assigned(name));
  const role = roleOf(name);
  act.replaceChildren();
  el.classList.toggle('mouse', Boolean(role));
  el.classList.toggle('idle', role?.[1] === 'm_taken');
  el.classList.toggle('empty', !it && !role);
  el.classList.toggle('bad', name in problems && !role);
  el.title = role ? t(role[1] === 'm_drag' ? 'm_drag_title' : 'm_note') : problems[name] ?? '';
  if (role) {
    act.append(make('span', 'badge', ic(role[0])), make('span', 'label'));
    act.lastChild.textContent = t(role[1]);
  } else if (problems[name]) {
    act.append(make('span', 'badge', ic('warning')), make('span', 'label'));
    act.lastChild.textContent = problems[name];
  } else if (!it) {
    act.append(make('span', 'badge', ic('plus')), t('assign'));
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
  $('#picker-title').textContent = gestureName(name);
  $('#picker-glyph').innerHTML = GLYPHS[name];
  $('#clear').hidden = !describe(assigned(name));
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
  if (it.keys) el.append(make('span', 'badge', ic('keyboard')));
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
  const now = assigned(current);
  const fits = (label) => label.toLowerCase().includes(low) || presetName(label).toLowerCase().includes(low);
  const groups = [];
  const typed = text && (isLink(text) || /^[a-z0-9;=,\-./`[\]\\']+(\s*\+\s*[a-z0-9;=,\-./`[\]\\']+)*$/i.test(text) && (text.includes('+') || /^f\d+$/i.test(text)));
  if (typed) {
    const it = describe(text);
    const el = option({ ...it, label: isLink(text) ? t('open_x', it.label) : t('press_x', it.keys.join(' + ')) }, () => choose(text));
    el.classList.add('wide');
    groups.push(['', [el]]);
  }
  const actions = Object.keys(PRESET_ICONS).filter((p) => words.presets.includes(p) && fits(p));
  groups.push([t('g_actions'), actions.map((p) => option(describe(p), () => choose(p), p === now))]);
  groups.push([t('g_apps'), (apps ?? []).filter(([label]) => fits(label))
    .map(([label, target]) => option({ label, target }, () => choose(label, target), now === words.run + label))]);
  const keys = words.presets.filter((p) => !(p in PRESET_ICONS) && fits(p));
  groups.push([t('g_keys'), keys.map((p) => option(describe(p), () => choose(p), p === now))]);

  const list = $('#list');
  list.replaceChildren();
  for (const [title, options] of groups) {
    if (!options.length) continue;
    if (title) list.append(Object.assign(document.createElement('h3'), { textContent: title }));
    list.append(make('div', 'options'));
    list.lastChild.append(...options);
  }
  if (!apps) list.append(Object.assign(document.createElement('p'), { textContent: t('loading') }));
  else if (!list.children.length) list.append(Object.assign(document.createElement('p'), { textContent: t('none') }));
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
  $('#record span').textContent = t(on ? 'recording' : 'record');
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

// ---------- профілі ----------

const renamer = $('#renamer');
const profileName = $('#profile-name');
let renaming = 0;                        // номер профілю, чия назва зараз у віконці
let adding = false;

const titleOf = (profile) => profile.name || t('profile_main');

function showProfiles() {
  const row = $('#profiles');
  while (row.children.length > config.profiles.length) row.lastChild.remove();
  config.profiles.forEach((profile, i) => {
    const name = titleOf(profile);
    const el = row.children[i] ?? row.appendChild(make('button', '', `<span></span>${ic('pencil')}`));
    const on = i === config.profile;
    el.firstChild.textContent = name;
    el.title = on ? t('profile_edit') : name;
    el.style.flexShrink = name.length > 8 ? 1 : 0;                       // коли тісно, скорочуються лише довгі назви
    el.setAttribute('aria-pressed', on);
    el.onclick = () => i === config.profile ? openRenamer() : send({ do: 'profile', index: i });
  });
  $('#profile-add').hidden = config.profiles.length >= words.most_profiles;
}

// Новий набір дій з'являється від кришечки назовні.
function swapActions() {
  for (const { el } of Object.values(slots)) {
    const delay = Math.hypot(el.wave.dx, el.wave.dy) * .22;
    el.querySelector('.act').animate([{ opacity: 0, transform: 'translateY(10px)' }, { opacity: 1, transform: 'none' }], { duration: 300, delay, fill: 'backwards', easing: 'cubic-bezier(.2,.8,.3,1)' });
  }
}

function askDelete(sure) {
  $('#profile-delete').classList.toggle('sure', sure);
  $('#profile-delete span').textContent = t(sure ? 'profile_sure' : 'profile_delete');
}

function openRenamer() {
  renaming = config.profile;
  profileName.value = titleOf(config.profiles[renaming]);
  $('#profile-delete').hidden = config.profiles.length < 2;
  askDelete(false);
  renamer.showModal();
  profileName.select();
}

$('#profile-add').addEventListener('click', () => { adding = true; send({ do: 'profile_add' }); });
renamer.querySelector('form').addEventListener('submit', () => send({ do: 'profile_name', index: renaming, name: profileName.value }));
renamer.addEventListener('click', (e) => e.target === renamer && renamer.close());
$('#profile-delete').addEventListener('click', (e) => {
  if (!e.currentTarget.classList.contains('sure')) return askDelete(true);
  send({ do: 'profile_delete', index: renaming });
  renamer.close();
});

// ---------- вирівнювання моделі ----------
// Датчик не знає, де екран і як у корпусі повернута літера. Два прості кроки з картинками це підказують:
// 1) кришечка лежить літерою Т догори, 2) ти піднімаєш ближчий край, і видно, куди дивиться ніжка Т.

const aligner = $('#aligner');
const LIFT = .3;                         // sin кута: щонайменше 17°
let aligning = 0;                        // 0 ні, 1 лежить, 2 чекаємо нахилу, 3 готово
let lean = { most: 0, x: 0, y: 0 };
let doneTimer = 0;

function alignStep(step) {
  aligning = step;
  aligner.dataset.step = step;
  aligner.classList.remove('lifted', 'live');
  aligner.querySelector('.art').innerHTML = step === 1 ? topView() : step === 2 ? sideView() : doneView();
  aligner.querySelector('h2').textContent = t(`a${step}_title`);
  aligner.querySelector('p').textContent = t(`a${step}_text`);
  const main = aligner.querySelector('.main');
  main.textContent = step === 1 ? t('a1_go') : t('a2_wait');
  main.disabled = step !== 1;
  if (main.disabled) main.blur();                                        // без рамки фокусу на неактивній кнопці
  aligner.querySelector('.meter i').style.width = '0%';
}

function stopAligning() {
  aligning = 0;
  clearTimeout(doneTimer);
  if (aligner.open) aligner.close();
}

$('#flip').addEventListener('click', () => send({ do: 'flip' }));
$('#align').addEventListener('click', () => { alignStep(1); aligner.show(); aligner.querySelector('.main').focus(); });
aligner.querySelector('.cancel').addEventListener('click', stopAligning);
aligner.addEventListener('close', () => { aligning = 0; });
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
  // Картинка повторює справжній нахил, щойно кришечку зрушили.
  const live = tilt > .04 || lean.most > LIFT;
  aligner.classList.toggle('live', live);
  aligner.style.setProperty('--tilt', `${(-Math.asin(Math.min(1, tilt)) * 180 / Math.PI).toFixed(1)}deg`);
  aligner.querySelector('.meter i').style.width = `${Math.min(100, lean.most / LIFT * 100).toFixed(0)}%`;
  if (lean.most > LIFT && !aligner.classList.contains('lifted')) {
    aligner.classList.add('lifted');
    aligner.querySelector('p').textContent = t('a2_back');
  }
  if (lean.most > LIFT && tilt < .12) {    // підняв і поклав назад
    scene.mount = Math.atan2(lean.y, lean.x) + Math.PI / 2;               // ніжка Т дивиться туди, де підняли
    scene.straighten();
    send({ do: 'set', mount: scene.mirror(scene.mount) * 180 / Math.PI });
    scene.waves.add(.8);
    alignStep(3);
    doneTimer = setTimeout(stopAligning, 1600);
  }
}

// ---------- стан і налаштування ----------

let shown = null;                       // останній стан, щоб перемалювати його іншою мовою

// Зсув гіроскопа в кожної кришечки свій. Пам'ятаємо його, щоб модель не повзла, поки кришечка в руці.
const biasKey = (name) => `bias ${name}`;

function showState(s) {
  shown = s;
  const awake = s.state === 'connected';
  body.classList.toggle('asleep', !awake);
  if (!awake) scene.motion.reset();
  else if (!scene.motion.ready) scene.motion.bias.fromArray(JSON.parse(localStorage.getItem(biasKey(s.name)) ?? '[0,0,0]'));
  capName = s.name;
  scene.asleep = !awake;
  scene.searching = s.state === 'searching' || s.state === 'connecting';
  if (!awake) scene.setPressed(false);
  if (!awake) stopAligning();
  $('#hint').textContent = s.state === 'searching' ? t('wake') : s.state === 'error' ? s.text : '';
  $('#link').dataset.state = s.state;
  $('#cap-name').textContent = s.name || t('cap');
  $('#cap-state').textContent = stateName(s.state);
  $('#toggle span').textContent = t(s.state === 'paused' ? 'connect' : 'disconnect');
  $('#toggle').title = s.toggle;
  const battery = $('#battery');
  battery.hidden = s.battery == null;
  battery.classList.toggle('low', s.battery < 15);
  battery.querySelector('b').textContent = `${s.battery}%`;
  battery.querySelector('.cells i').style.width = `${s.battery ?? 0}%`;
  wake();
}

function showSettings(message) {
  const old = config;
  config = message.config;
  problems = message.problems;
  if (config.lang !== lang) changeLang(config.lang);
  for (const name in slots) fillSlot(name);
  showProfiles();
  if (body.classList.contains('ready') && (old.profile !== config.profile || old.profiles.length > config.profiles.length)) swapActions();
  if (adding) openRenamer();
  adding = false;
  $('#enabled').checked = config.enabled;
  $('#reverse').checked = config.reverse;
  $('#step').textContent = `${config.step}°`;
  showMouse(old);
  body.classList.toggle('disabled', !config.enabled);
  scene.setSensor(config.mount * Math.PI / 180, config.up_sign < 0);
  scene.setStep(config.step);
  scene.dial.enabled = config.enabled;
  wake();
}

// ---------- мишка ----------

const mouseBar = $('#mouse');

// Прихована штука: перемикача не видно, доки мишку не ввімкне жест із дією «Мишка: увімкнути / вимкнути».
function showMouse(old) {
  const by = config.mouse ? config.mouse_by : '';
  mouseBar.hidden = !by;
  for (const b of mouseBar.querySelectorAll('[data-by]')) b.setAttribute('aria-pressed', b.dataset.by === by);
  mouseBar.classList.toggle('on', Boolean(by));
  const speed = mouseBar.querySelector('.speed');
  speed.hidden = !by;
  speed.title = t('speed', config.mouse_speed);
  $('#speed').textContent = config.mouse_speed;
  if (body.classList.contains('ready') && (old.mouse !== config.mouse || (config.mouse && old.mouse_by !== config.mouse_by))) {
    swapActions();
    if (config.mouse && !old.mouse) scene.waves.add(.5);
  }
}

for (const b of mouseBar.querySelectorAll('[data-by]')) {
  b.addEventListener('click', () => send(b.dataset.by ? { do: 'set', mouse: true, mouse_by: b.dataset.by } : { do: 'set', mouse: false }));
}
for (const [id, by] of [['#slower', -1], ['#faster', 1]]) {
  $(id).addEventListener('click', () => send({ do: 'set', mouse_speed: Math.max(1, Math.min(10, config.mouse_speed + by)) }));
}

// ---------- мова ----------

// Мови беруться з файлів assets/lang/*.json, тож меню росте саме, коли з'являється новий файл.
let langs = {};
const langMenu = $('#lang-menu');
const langButton = $('#lang-button');

async function changeLang(code) {
  await setLang(code);
  $('#lang-button .now').textContent = langs[lang] ?? lang;
  langMenu.replaceChildren(...Object.entries(langs).map(([key, name]) => {
    const el = make('button', 'item', `<span></span>${key === lang ? ic('check') : ''}`);
    el.firstChild.textContent = name;
    el.setAttribute('role', 'menuitemradio');
    el.setAttribute('aria-checked', key === lang);
    el.addEventListener('click', () => { openLangMenu(false); if (key !== lang) send({ do: 'set', lang: key }); });
    return el;
  }));
  for (const name in slots) fillSlot(name);
  showProfiles();
  if (shown) showState(shown);
  if (picker.open) openPicker(current);
  showMouse(config);
  if (aligning && aligning < 3) alignStep(aligning);
}

function openLangMenu(open) {
  langMenu.hidden = !open;
  langButton.setAttribute('aria-expanded', open);
  if (open) langMenu.querySelector('[aria-checked=true]')?.focus();
}

langButton.addEventListener('click', () => openLangMenu(langMenu.hidden));
document.addEventListener('pointerdown', (e) => !langMenu.hidden && !e.target.closest('.pick') && openLangMenu(false));
document.addEventListener('keydown', (e) => e.key === 'Escape' && !langMenu.hidden && (openLangMenu(false), langButton.focus()));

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
  async hello(message) {
    words = message;
    langs = message.langs ?? { uk: 'Українська' };
    await changeLang(message.config.lang ?? 'uk');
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
