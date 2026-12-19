// Сцена: кришечка Triki, світло діода й поверхня, по якій ідуть хвилі.
// Одиниця довжини дорівнює радіусу кришечки (16 мм). Модель побудована в осях датчика: Z крізь літеру Т.
import * as THREE from './three.module.js';
import { Motion } from './motion.js';
import { Dial } from './dial.js';

const TEETH = 21;                       // стільки зубців у кожної кронен-кришки
const LED = new THREE.Color(0x35ff7a);
const TAU = Math.PI * 2;

// ---------- геометрія ----------

// Профіль оболонки: від центра зовнішнього боку через край до внутрішнього. [радіус, висота, сила зубців]
const PROFILE = [
  [0, .235, 0], [.4, .234, 0], [.7, .230, 0], [.775, .222, 0], [.82, .202, 0], [.848, .165, .05], [.862, .115, .2],
  [.872, .06, .42], [.888, -.005, .66], [.91, -.07, .86], [.934, -.125, 1], [.944, -.15, 1], [.937, -.163, 1],
  [.922, -.152, 1], [.898, -.10, .9], [.874, -.04, .66], [.852, .02, .42], [.836, .07, .2], [.826, .10, 0],
];

function shellGeometry() {
  const curve = new THREE.CatmullRomCurve3(PROFILE.map((p) => new THREE.Vector3(...p)), false, 'centripetal');
  const rows = 150;
  const cols = TEETH * 22;
  const profile = curve.getSpacedPoints(rows);
  const position = [];
  const uv = [];
  const index = [];
  for (let i = 0; i <= rows; i++) {
    const [r0, h, k] = profile[i].toArray();
    const inner = i > rows * .62 ? .8 : 1;
    for (let j = 0; j <= cols; j++) {
      const a = (j / cols) * TAU;
      const ridge = Math.pow(.5 + .5 * Math.cos(a * TEETH), 1.7);       // вузькі гребені, широкі ямки
      const r = Math.max(0, r0) + Math.max(0, k) * (ridge * .085 - .022) * inner;
      const z = h - Math.max(0, k) * ridge * .02;
      const x = Math.cos(a) * r;
      const y = Math.sin(a) * r;
      position.push(x, y, z);
      uv.push(x / 2 + .5, y / 2 + .5);
      if (i < rows && j < cols) {
        const p = i * (cols + 1) + j;
        index.push(p, p + cols + 1, p + 1, p + 1, p + cols + 1, p + cols + 2);
      }
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(position, 3));
  geometry.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
  geometry.setIndex(index);
  geometry.computeVertexNormals();
  const n = geometry.attributes.normal;                                  // зшити нормалі на стику
  const v = new THREE.Vector3();
  const w = new THREE.Vector3();
  for (let i = 0; i <= rows; i++) {
    const p = i * (cols + 1);
    v.fromBufferAttribute(n, p).add(w.fromBufferAttribute(n, p + cols)).normalize();
    n.setXYZ(p, v.x, v.y, v.z);
    n.setXYZ(p + cols, v.x, v.y, v.z);
    if (i === 0) for (let j = 0; j <= cols; j++) n.setXYZ(j, 0, 0, 1);
  }
  return geometry;
}

// ---------- текстури ----------

function canvas(size) {
  const c = document.createElement('canvas');
  c.width = c.height = size;
  return [c, c.getContext('2d')];
}

function texture(c, color) {
  const t = new THREE.CanvasTexture(c);
  t.anisotropy = 8;
  if (color) t.colorSpace = THREE.SRGBColorSpace;
  return t;
}

// Літера Т з трьох заокруглених плашок, координати в радіусах кришечки, Y догори.
function letter(ctx, size) {
  const s = size / 2;
  ctx.save();
  ctx.translate(s, s);
  ctx.scale(s, -s);
  const r = .094;
  const bar = (x0, y0, x1, y1, corners) => {
    ctx.beginPath();
    ctx.roundRect(x0, y0, x1 - x0, y1 - y0, corners);
    ctx.fill();
  };
  bar(-.505, -.035, .1, .153, [r, 0, 0, r]);                             // ліве плече
  bar(-.092, -.435, .1, .153, [r, r, 0, 0]);                             // ніжка
  bar(.1, .153, .5, .341, [0, r, r, r * .9]);                            // праве плече
  for (const [x, y, ax, ay] of [[.1, .153, -1, 1], [.1, .153, 1, -1], [-.092, -.035, -1, -1]]) {   // м'які кути
    const f = .05;
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(x + ax * f, y);
    ctx.quadraticCurveTo(x, y, x, y + ay * f);
    ctx.fill();
  }
  ctx.restore();
}

function noise(ctx, size, amount, seed) {
  const image = ctx.getImageData(0, 0, size, size);
  let s = seed;
  for (let i = 0; i < image.data.length; i += 4) {
    s = (s * 16807) % 2147483647;
    const n = (s / 2147483647 - .5) * amount;
    image.data[i] += n;
    image.data[i + 1] += n;
    image.data[i + 2] += n;
  }
  ctx.putImageData(image, 0, 0);
}

function metalMaps() {
  const size = 2048;
  const [color, cc] = canvas(size);
  cc.fillStyle = '#b9bcc1';
  cc.fillRect(0, 0, size, size);
  cc.fillStyle = '#141517';
  letter(cc, size);

  const [surface, sc] = canvas(size);                                    // G: шорсткість, B: металевість
  sc.fillStyle = 'rgb(0,88,255)';
  sc.fillRect(0, 0, size, size);
  sc.fillStyle = 'rgb(0,120,70)';
  letter(sc, size);

  const [bump, bc] = canvas(size);
  bc.fillStyle = '#c8c8c8';
  bc.fillRect(0, 0, size, size);
  bc.filter = 'blur(5px)';
  bc.fillStyle = '#202020';
  letter(bc, size);
  bc.filter = 'none';
  noise(bc, size, 9, 7);
  bc.strokeStyle = '#c8c8c8';                                             // на зубцях зерно дало б іскри
  bc.lineWidth = size * .4;
  bc.beginPath();
  bc.arc(size / 2, size / 2, size * .585, 0, TAU);
  bc.stroke();
  return { map: texture(color, true), surface: texture(surface), bump: texture(bump) };
}

function boardMap() {
  const size = 1024;
  const [c, x] = canvas(size);
  const s = size / 2;
  const g = x.createRadialGradient(s, s * .8, 20, s, s, s);
  g.addColorStop(0, '#0b5a3c');
  g.addColorStop(.7, '#063f2b');
  g.addColorStop(1, '#02231a');
  x.fillStyle = g;
  x.fillRect(0, 0, size, size);
  x.translate(s, s);
  x.scale(s, -s);
  x.fillStyle = 'rgba(3,44,32,.45)';                                     // ділянки без міді
  for (const p of [[[-.2, .33], [.12, .33], [.12, .2], [.02, .2], [-.3, -.4], [-.62, -.4], [-.62, -.2], [-.3, -.2], [-.2, 0]],
    [[.12, -.3], [.62, -.3], [.62, -.46], [-.2, -.62], [-.42, -.5], [-.3, -.42], [.12, -.42]],
    [[.18, .6], [.5, .6], [.62, .34], [.3, .34]]]) {
    x.beginPath();
    p.forEach(([a, b]) => x.lineTo(a, b));
    x.fill();
  }
  x.lineWidth = .009;                                                     // доріжки
  x.strokeStyle = 'rgba(42,140,98,.55)';
  let seed = 11;
  const rnd = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
  for (let i = 0; i < 46; i++) {
    const a = rnd() * TAU;
    let px = Math.cos(a) * (.25 + rnd() * .5);
    let py = Math.sin(a) * (.25 + rnd() * .5);
    x.beginPath();
    x.moveTo(px, py);
    for (let k = 0; k < 3; k++) {
      const dir = Math.round(rnd() * 8) * Math.PI / 4;
      const len = .05 + rnd() * .16;
      px += Math.cos(dir) * len;
      py += Math.sin(dir) * len;
      x.lineTo(px, py);
    }
    x.stroke();
    x.beginPath();
    x.arc(px, py, .013, 0, TAU);
    x.fillStyle = '#5da487';
    x.fill();
  }
  x.strokeStyle = 'rgba(170,220,195,.38)';                                // шовкографія
  x.lineWidth = .008;
  for (const [a, b, r] of [[-.22, .72, .06], [.3, .68, .05], [.7, .34, .06], [-.7, .33, .06], [.72, -.3, .05], [-.42, -.66, .07], [.03, -.8, .06]]) {
    x.beginPath();
    x.arc(a, b, r, 0, TAU);
    x.stroke();
  }
  x.beginPath();
  x.arc(0, 0, .66, Math.PI * 1.22, Math.PI * 1.78);
  x.stroke();
  x.beginPath();
  x.arc(0, 0, .56, Math.PI * 1.22, Math.PI * 1.78);
  x.stroke();
  x.fillStyle = '#d9c68a';                                               // золоті майданчики
  for (const [a, b] of [[-.28, .43], [-.16, .27], [.55, .53], [-.02, -.79]]) {
    x.beginPath();
    x.arc(a, b, .045, 0, TAU);
    x.fill();
  }
  return texture(c, true);
}

// ---------- деталі на платі ----------

function boardParts(group) {
  const material = (color, metalness, roughness) => new THREE.MeshStandardMaterial({ color, metalness, roughness });
  const black = material(0x15191a, .2, .5);
  const tan = material(0xb9a27c, .1, .6);
  const steel = material(0xd5d8da, 1, .3);
  const gold = material(0xc9a24c, 1, .32);
  const box = (x, y, w, h, d, m, turn = 0) => {
    const mesh = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), m);
    mesh.position.set(x, y, d / 2);
    mesh.rotation.z = turn;
    group.add(mesh);
  };
  box(.37, .01, .34, .34, .05, black);
  for (let i = 0; i < 10; i++) {                                          // ніжки мікросхеми
    const t = -.145 + i * .032;
    for (const [x, y, w, h] of [[.37 + t, .19, .014, .03], [.37 + t, -.17, .014, .03], [.19, .01 + t, .03, .014], [.55, .01 + t, .03, .014]]) box(x, y, w, h, .012, steel);
  }
  box(.04, .4, .15, .17, .05, steel);
  box(-.09, -.27, .13, .16, .05, black, .2);
  box(.16, -.44, .12, .09, .04, steel);
  const small = [[-.6, .24], [-.52, .24], [-.6, .16], [-.52, .16], [.2, .42], [.28, .42], [.34, .5], [.36, .3], [-.36, -.04], [-.28, -.04],
    [-.36, -.14], [-.6, -.2], [.1, .16], [-.12, -.12], [.36, -.36], [-.5, -.5], [-.38, -.52], [.5, -.5], [.42, -.56], [.2, -.6], [-.02, -.36], [.62, -.2]];
  small.forEach(([x, y], i) => {
    const turn = i % 3 === 0 ? Math.PI / 2 : 0;
    box(x, y, .03, .036, .028, tan, turn);
    const dx = turn ? 0 : .026;
    const dy = turn ? .026 : 0;
    box(x + dx, y + dy, .018, .036, .03, steel, turn);
    box(x - dx, y - dy, .018, .036, .03, steel, turn);
  });
  const ring = new THREE.Mesh(new THREE.TorusGeometry(.066, .026, 12, 40), gold);
  ring.position.z = .02;
  group.add(ring);
  for (const x of [-.74, .74]) {                                          // прозорі стійки
    const post = new THREE.Mesh(new THREE.CylinderGeometry(.062, .085, .06, 32), material(0x86b596, 0, .2));
    post.rotation.x = Math.PI / 2;
    post.position.set(x, 0, .03);
    group.add(post);
  }
  box(.0, .68, .16, .09, .03, steel);
}

function glowTexture(stops) {
  const [c, x] = canvas(256);
  const g = x.createRadialGradient(128, 128, 0, 128, 128, 128);
  stops.forEach(([at, alpha]) => g.addColorStop(at, `rgba(255,255,255,${alpha})`));
  x.fillStyle = g;
  x.fillRect(0, 0, 256, 256);
  return texture(c);
}

// Студійне світло для відблисків на металі: велика м'яка панель згори, дві смуги з боків.
function studio(renderer) {
  const scene = new THREE.Scene();
  scene.background = new THREE.Color(.075, .08, .088);
  const panel = (w, h, at, power) => {
    const mesh = new THREE.Mesh(new THREE.PlaneGeometry(w, h),
      new THREE.MeshBasicMaterial({ color: new THREE.Color(power, power, power * 1.03), side: THREE.DoubleSide }));
    mesh.position.set(...at);
    mesh.lookAt(0, 0, 0);
    scene.add(mesh);
  };
  panel(6, 3.2, [-3, 8, -5], 4.6);
  panel(3, 3, [3, 8, 0], .9);
  panel(2.4, 8, [-9, 1.5, 3], 4.2);
  panel(1.6, 8, [9, 1.5, 1], 5);
  panel(7, 2.4, [-1, 1.2, 9], 2.6);
  panel(5, .8, [4, -2, 8], 1.6);
  panel(14, 14, [0, -8, 0], .16);
  panel(16, 7, [0, 5, 14], .42);
  panel(9, 7, [-3, 4, -14], .5);
  const pmrem = new THREE.PMREMGenerator(renderer);
  const map = pmrem.fromScene(scene, .02).texture;
  pmrem.dispose();
  return map;
}

// ---------- хвилі ----------

const SPEED = 1050;                     // пікселів за секунду
const LENGTH = 118;                     // довжина хвилі
const WIDTH = 125;                      // скільки гребенів видно
const SQUASH = .82;                     // камера дивиться зверху навскіс, тож кола стають еліпсами

export class Waves {
  constructor() {
    this.list = [];
  }

  add(power) {
    this.list.push({ t: 0, power });
    if (this.list.length > 6) this.list.shift();
  }

  step(dt) {
    for (const w of this.list) w.t += dt;
    this.list = this.list.filter((w) => w.t < 1.7);
  }

  // Висота поверхні в точці (dx, dy) від кришечки, приблизно від -1 до 1.
  height(dx, dy) {
    const d = Math.hypot(dx, dy / SQUASH);
    let sum = 0;
    for (const w of this.list) {
      const x = d - w.t * SPEED;
      sum += w.power * Math.exp(-((x / WIDTH) ** 2) - d / 900) * Math.cos((x / LENGTH) * TAU) * Math.min(1, d / 90);
    }
    return sum;
  }
}

const FLOOR = `
  precision highp float;
  uniform vec2 center, size;
  uniform vec4 waves[6];                // x: час, y: сила
  uniform float ratio, led;
  varying vec2 vUv;
  float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
  void main() {
    vec2 p = vec2(vUv.x, 1. - vUv.y) * size - center;
    vec2 q = vec2(p.x, p.y / ${SQUASH.toFixed(2)});
    float d = length(q);
    float slope = 0., crest = 0.;
    for (int i = 0; i < 6; i++) {
      float x = d - waves[i].x * ${SPEED.toFixed(1)};
      float e = waves[i].y * exp(-pow(x / ${WIDTH.toFixed(1)}, 2.) - d / 900.) * min(1., d / 90.);
      float a = x / ${LENGTH.toFixed(1)} * 6.28318;
      slope += e * (-sin(a) - cos(a) * x / ${(WIDTH * 2).toFixed(1)});
      crest += e * max(0., cos(a));
    }
    vec2 dir = d > 0. ? q / d : vec2(0.);
    vec3 n = normalize(vec3(-dir * slope * .9, 1.));
    vec3 light = normalize(vec3(-.45, -.75, .75));
    float lit = max(0., dot(n, light)) - light.z;
    lit = lit > 0. ? lit : lit * .45;
    float shine = pow(max(0., dot(n, normalize(light + vec3(0., 0., 1.)))), 60.);
    float pool = exp(-d * d / 260000.);
    vec3 color = mix(vec3(.0030, .0034, .0040), vec3(.0150, .0165, .0185), pool);
    color += vec3(.055, .060, .066) * lit * (.35 + pool);
    color += vec3(.30, .32, .34) * shine * step(.002, abs(slope)) * smoothstep(0., .5, abs(slope)) * .35;
    color += vec3(.02, .60, .18) * pow(crest, 5.) * .55;
    color += vec3(.01, .30, .09) * led * exp(-d * d / 34000.) * .3;
    color += (hash(gl_FragCoord.xy) - .5) * .0016;
    gl_FragColor = vec4(max(color, 0.), 1.);
    #include <colorspace_fragment>
  }`;

// ---------- сцена ----------

export class CapScene {
  constructor(element) {
    const renderer = new THREE.WebGLRenderer({ canvas: element, antialias: true, powerPreference: 'high-performance' });
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.05;
    renderer.autoClear = false;
    this.renderer = renderer;
    this.motion = new Motion();
    this.waves = new Waves();
    this.center = { x: 0, y: 0 };
    this.align = 0;                     // поворот світу навколо вертикалі, щоб «до себе» збігалося з екраном
    this.mount = 0;                     // поворот літери, якщо дивитися на неї
    this.turning = 0;                   // скільки ще перегортатися після зміни setSensor, радіани
    this.asleep = true;                 // кришечка не підключена
    this.pressed = false;
    this.press = { x: 0, v: 0 };
    this.offset = new THREE.Vector3();
    this.speed = new THREE.Vector3();
    this.led = 0;
    this.up = new THREE.Vector3();
    this.wake = 0;
    this.time = 0;
    this.still = 0;

    this.floor = new THREE.Scene();
    this.floorMaterial = new THREE.ShaderMaterial({
      fragmentShader: FLOOR,
      vertexShader: 'varying vec2 vUv; void main() { vUv = uv; gl_Position = vec4(position.xy, 0., 1.); }',
      uniforms: {
        center: { value: new THREE.Vector2() }, size: { value: new THREE.Vector2(1, 1) }, led: { value: 0 }, ratio: { value: 1 },
        waves: { value: Array.from({ length: 6 }, () => new THREE.Vector4()) },
      },
      depthTest: false, depthWrite: false, toneMapped: false,
    });
    const floor = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), this.floorMaterial);
    floor.frustumCulled = false;
    floor.renderOrder = -1;
    this.floor.add(floor);

    this.scene = new THREE.Scene();
    this.scene.environment = studio(renderer);
    this.camera = new THREE.PerspectiveCamera(24, 1, .1, 100);
    this.camera.position.set(0, 7.1, 5.0);
    this.camera.lookAt(0, 0, 0);

    const key = new THREE.DirectionalLight(0xffffff, 1.1);
    key.position.set(-3, 6, 1);
    this.scene.add(key);

    this.shadow = new THREE.Mesh(new THREE.PlaneGeometry(3.4, 3.4), new THREE.MeshBasicMaterial({
      map: glowTexture([[0, .95], [.5, .75], [.72, .3], [1, 0]]), color: 0x000000, transparent: true, depthWrite: false, toneMapped: false }));
    this.shadow.rotation.x = -Math.PI / 2;
    this.halo = new THREE.Mesh(new THREE.PlaneGeometry(4, 4), new THREE.MeshBasicMaterial({
      map: glowTexture([[0, .9], [.35, .6], [.6, .18], [1, 0]]), color: LED, transparent: true, opacity: 0, depthWrite: false,
      blending: THREE.AdditiveBlending, toneMapped: false }));
    this.halo.rotation.x = -Math.PI / 2;
    this.dial = new Dial(LED);
    this.floor.environment = this.scene.environment;
    this.floor.add(this.shadow, this.halo, this.dial.group);              // під кришечкою, хоч як вона нахилена
    this.scene.add(this.dial.lamp);

    // world: Z датчика -> Y сцени; body: положення кришечки; face: літера Т
    this.world = new THREE.Group();
    this.world.rotation.x = -Math.PI / 2;
    this.body = new THREE.Group();
    this.face = new THREE.Group();
    this.scene.add(this.world);
    this.world.add(this.body);
    this.body.add(this.face);
    this.buildCap();
  }

  buildCap() {
    const maps = metalMaps();
    const metal = new THREE.MeshPhysicalMaterial({
      map: maps.map, metalnessMap: maps.surface, roughnessMap: maps.surface, bumpMap: maps.bump, bumpScale: 2.2,
      metalness: 1, roughness: 1, clearcoat: .25, clearcoatRoughness: .35, side: THREE.DoubleSide,
    });
    this.face.add(new THREE.Mesh(shellGeometry(), metal));

    const back = new THREE.Group();                                       // дно: плата під прозорим пластиком
    back.rotation.x = Math.PI;
    back.position.z = .035;
    back.add(new THREE.Mesh(new THREE.CircleGeometry(.85, 96), new THREE.MeshStandardMaterial({ map: boardMap(), roughness: .42, metalness: 0, envMapIntensity: .6 })));
    boardParts(back);
    this.bulb = new THREE.Mesh(new THREE.BoxGeometry(.1, .07, .05), new THREE.MeshBasicMaterial({ color: 0x9fb5a6, toneMapped: false }));
    this.bulb.position.set(0, .68, .05);
    this.flare = new THREE.Sprite(new THREE.SpriteMaterial({
      map: glowTexture([[0, 1], [.12, .8], [.35, .22], [1, 0]]), color: LED, transparent: true, opacity: 0, depthWrite: false, blending: THREE.AdditiveBlending, toneMapped: false }));
    this.flare.position.set(0, .68, .14);
    this.flare.scale.setScalar(1.15);
    this.lamp = new THREE.PointLight(LED, 0, 4, 1.6);
    this.lamp.position.set(0, .6, .22);
    const dome = [];
    for (let i = 0; i <= 24; i++) {
      const t = i / 24;
      dome.push(new THREE.Vector2(.85 * Math.sin(t * Math.PI / 2), .13 * Math.pow(Math.cos(t * Math.PI / 2), .55)));
    }
    const glass = new THREE.Mesh(new THREE.LatheGeometry(dome, 96), new THREE.MeshPhysicalMaterial({
      color: 0x1d5a3c, transparent: true, opacity: .2, roughness: .05, envMapIntensity: 1.6, metalness: 0, clearcoat: 1, clearcoatRoughness: .04, depthWrite: false, side: THREE.DoubleSide }));
    glass.rotation.x = Math.PI / 2;
    back.add(this.bulb, this.flare, this.lamp, glass);
    this.face.add(back);
  }

  resize(width, height, center, radius) {
    const ratio = Math.min(window.devicePixelRatio, 2);
    this.renderer.setPixelRatio(ratio);
    this.renderer.setSize(width, height, false);
    this.center = center;
    this.ringRadius = radius * 1.2;
    const u = this.floorMaterial.uniforms;
    u.size.value.set(width, height);
    u.center.value.set(center.x, center.y);
    // Камера дивиться рівно на кришечку, а зсув кадру ставить її в потрібне місце вікна.
    const distance = this.camera.position.length();
    this.camera.aspect = width / height;
    this.camera.fov = 2 * Math.atan((height / 2) / (radius * distance)) * 180 / Math.PI;
    this.camera.setViewOffset(width, height, width / 2 - center.x, height / 2 - center.y, width, height);
    this.camera.updateProjectionMatrix();
    this.still = 0;
  }

  // Як датчик стоїть у корпусі: на скільки повернута літера відносно його осей і чи він догори дном.
  setSensor(mount, over) {
    if (over !== this.motion.over) {
      this.motion.turnOver();
      if (this.motion.ready) this.turning = Math.PI;
    }
    this.mount = this.mirror(mount);
  }

  // Той самий поворот літери в осях датчика й з боку літери. Працює в обидва боки.
  mirror(mount) {
    return this.motion.over ? Math.PI - mount : mount;
  }

  setStep(degrees) {
    this.dial.step = degrees * Math.PI / 180;
  }

  // Напрям верху літери Т навколо вертикалі для положення q.
  heading(q) {
    const top = new THREE.Vector3(-Math.sin(this.mount), Math.cos(this.mount), 0).applyQuaternion(q);
    return Math.atan2(top.y, top.x);
  }

  // Те, як кришечка повернута зараз, вважати «рівно до глядача».
  straighten() {
    if (this.motion.ready) this.align = Math.PI / 2 - this.heading(this.motion.q);
  }

  // Чи є що показати, поки анімація спить.
  stirred() {
    const q = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 0, 1), this.align).multiply(this.motion.q);
    return this.pressed || q.angleTo(this.body.quaternion) > .004;
  }

  setPressed(down) {
    if (down === this.pressed) return;
    this.pressed = down;
    if (down) {
      this.led = 1.6;
      this.press.v = 9;
      this.waves.add(1);
    } else {
      this.waves.add(.3);
    }
    this.still = 0;
  }

  // Один крок анімації. Повертає false, коли нічого не змінюється й малювати нема чого.
  step(dt) {
    this.time += dt;
    this.waves.step(dt);
    const q = new THREE.Quaternion();
    const lin = new THREE.Vector3();
    if (!this.asleep && this.motion.ready) {
      if (!this.wake) this.straighten();
      this.motion.sample(dt, q, lin, (f) => this.dial.follow(this.heading(f.q) + this.align, f.turn, f.hit));
      q.premultiply(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 0, 1), this.align));
      lin.applyAxisAngle(new THREE.Vector3(0, 0, 1), this.align);
      this.wake = Math.min(1, this.wake + dt * 2.5);
    } else {                                                              // чекає: повільно погойдується
      q.setFromEuler(new THREE.Euler(Math.sin(this.time * .7) * .13 - .05, Math.cos(this.time * .53) * .15, Math.sin(this.time * .23) * .5 - this.mount));
      this.wake = Math.max(0, this.wake - dt * 2.5);
    }
    const before = this.body.quaternion.clone();
    this.body.quaternion.slerp(q, this.wake >= 1 ? 1 : 1 - Math.exp(-dt * 9));

    // Поштовхи: пружина повертає модель на місце, хоч як сильно трусять справжню.
    this.speed.addScaledVector(lin, 34 * dt).addScaledVector(this.offset, -150 * dt).multiplyScalar(Math.exp(-13 * dt));
    this.offset.addScaledVector(this.speed, dt);
    const reach = this.offset.length();
    this.body.position.copy(this.offset);
    if (reach > .001) this.body.position.multiplyScalar(Math.tanh(reach / .55) * .55 / reach);

    const p = this.press;
    p.v += ((this.pressed ? 1 : 0) - p.x) * 620 * dt - p.v * 26 * dt;
    p.x += p.v * dt;
    this.face.position.z = -p.x * .13;
    this.face.scale.set(1 + p.x * .012, 1 + p.x * .012, 1 - p.x * .12);
    this.turning *= Math.exp(-dt * 6);
    this.face.rotation.set(0, this.turning, this.mount, 'ZYX');

    const rest = this.asleep ? (this.searching ? Math.pow(Math.max(0, Math.sin(this.time * 2.6)), 6) * .8 : 0) : this.pressed ? .75 : 0;
    this.led += (rest - this.led) * (1 - Math.exp(-dt * (this.led > rest ? 5 : 22)));

    this.dial.update(dt, {
      heading: this.heading(this.body.quaternion), awake: !this.asleep && this.motion.ready, glow: this.led,
      scan: this.asleep && this.searching ? Math.PI / 2 + Math.sin(this.time * 1.5) * 1.75 : null,
      swell: this.waves.height(this.ringRadius, 0),
    });
    const moving = this.asleep || this.dial.moving || this.turning > .002 || this.waves.list.length || before.angleTo(this.body.quaternion) > .0004 || reach > .004
      || this.speed.lengthSq() > 1e-4 || Math.abs(p.v) > .01 || Math.abs(this.led - rest) > .004 || this.wake < 1;
    this.still = moving ? 0 : this.still + dt;
    return this.still < .3;
  }

  render() {
    const u = this.floorMaterial.uniforms;
    u.waves.value.forEach((v, i) => v.set(this.waves.list[i]?.t ?? 0, this.waves.list[i]?.power ?? 0, 0, 0));
    u.led.value = this.led;
    const down = new THREE.Vector3(0, 0, -1).applyQuaternion(this.body.quaternion).z;   // -1: дно лежить на поверхні
    const face = Math.max(.25, -down);
    this.halo.material.opacity = this.led * (.2 + .25 * face);
    this.halo.position.set(this.body.position.x, -.31, -this.body.position.y);
    this.shadow.position.set(this.body.position.x * .8, -.32, -this.body.position.y * .8);
    const lift = 1 + Math.max(0, this.body.position.z) * .5;
    this.shadow.scale.setScalar(lift);
    this.shadow.material.opacity = .85 / lift;
    this.bulb.material.color.setRGB(.35 + this.led * .9, .42 + this.led * 1.6, .38 + this.led);
    this.flare.material.opacity = Math.min(1, this.led);
    this.lamp.intensity = this.led * 3.2;
    this.scene.environmentIntensity = .42 + .58 * this.wake;
    this.floor.environmentIntensity = .6;
    this.renderer.clear();
    this.renderer.render(this.floor, this.camera);
    this.renderer.clearDepth();
    this.renderer.render(this.scene, this.camera);
  }
}
