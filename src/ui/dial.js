// Кільце навколо кришечки: металеві штифти, які піднімаються й світяться слідом за верхом літери Т.
// Між двома яскравішими «воротами» видно шлях до спрацювання: дійшов до воріт, і вони спалахують.
// Кути рахуються проти годинникової стрілки, якщо дивитися згори; 0 праворуч, π/2 від глядача.
import * as THREE from './three.module.js';

const COUNT = 120;
const TAU = Math.PI * 2;
const GAP = TAU / COUNT;
const RADIUS = 1.2;
const FLOOR_Y = -.33;

const wrap = (a) => a - TAU * Math.round(a / TAU);
const bell = (x, width) => Math.exp(-((x / width) ** 2));
const clamp = (x) => Math.max(0, Math.min(1, x));
const ease = (dt, rate) => 1 - Math.exp(-dt * rate);

const PLATE = `
  precision highp float;
  uniform sampler2D ring;               // по колу: r зелене світло, g біле, b наскільки кільце розкрите
  uniform vec3 tint;
  uniform float pointer;
  varying vec2 vUv;
  float line(float r, float at, float width) { float w = fwidth(r); return smoothstep(width + w, width, abs(r - at)); }
  void main() {
    vec2 p = (vUv - .5) * 4.;
    float r = length(p);
    float a = atan(p.y, p.x);
    vec4 e = texture2D(ring, vec2(a / ${TAU} + ${.5 / COUNT}, .5));
    float w = fwidth(r);
    float groove = smoothstep(-w, w, r - 1.105) * smoothstep(-w, w, 1.295 - r);
    float sheen = .35 + .65 * pow(.5 + .5 * cos(a - 2.2), 2.);          // світло падає зліва згори
    vec3 color = vec3(.62, .66, .70) * e.b * (line(r, 1.105, .002) * .16 + line(r, 1.295, .003) * .30) * sheen;

    float turn = a - pointer;                                           // ноніус: дрібна насічка, що їде разом із кришечкою
    float cell = abs(fract(turn / ${TAU} * 180. + .5) - .5) / 180. * ${TAU} * r;
    float major = step(abs(fract(turn / ${TAU} * 12. + .5) - .5), .5 / 15.);
    float inner = mix(1.052, 1.03, major);
    float notch = smoothstep(.0035 + fwidth(cell), .0035, cell) * smoothstep(-w, w, r - inner) * smoothstep(-w, w, 1.078 - r);
    float near = exp(-pow((mod(turn + 3.14159265, ${TAU}) - 3.14159265) / .35, 2.));
    color += vec3(.62, .66, .70) * notch * e.b * (.10 + .14 * major + .5 * near);
    color += tint * notch * e.r * 1.2;

    float d = r - ${RADIUS.toFixed(2)};
    float spill = exp(-d * d / .0075) * .42 + exp(-abs(d) / .12) * .20;
    color += tint * e.r * 2. * spill + tint * e.r * line(r, 1.295, .003) * 1.4;
    color += vec3(.75, .82, .86) * e.g * spill * .55;
    gl_FragColor = vec4(color, groove * e.b * .6);                      // alpha лише затемнює жолоб, світло додається
    #include <colorspace_fragment>
  }`;

// Штифт зі скошеним верхом: кожен ловить світло під своїм кутом, тож по кільцю йде металевий відблиск.
function pinGeometry() {
  const geometry = new THREE.BoxGeometry(.03, 1, .15).translate(0, .5, 0);
  const p = geometry.attributes.position;
  for (let i = 0; i < p.count; i++) {
    if (p.getY(i) < .5) continue;
    if (p.getZ(i) > 0) p.setY(i, .62);
    p.setX(i, p.getX(i) * .72);
  }
  geometry.computeVertexNormals();
  return geometry;
}

export class Dial {
  constructor(led) {
    this.led = led;
    this.trail = new Float32Array(COUNT);      // слід світла за літерою
    this.pointer = Math.PI / 2;                // куди дивиться верх літери Т
    this.from = Math.PI / 2;                   // звідки почався поворот
    this.turn = 0;                             // скільки вже повернуто, додатне за годинниковою стрілкою
    this.step = .87;                           // скільки треба до спрацювання
    this.gates = [this.from - this.step, this.from + this.step];
    this.charge = 0;
    this.live = 0;                             // 1, поки крутять
    this.open = 0;                             // 0 сховане, 1 розкрите
    this.flash = 0;                            // відблиск хвилі від натискання
    this.enabled = true;
    this.moving = true;

    this.data = new Uint8Array(COUNT * 4);
    this.texture = new THREE.DataTexture(this.data, COUNT, 1);
    this.texture.wrapS = THREE.RepeatWrapping;
    this.texture.magFilter = this.texture.minFilter = THREE.LinearFilter;
    this.tint = { value: led.clone() };
    this.plate = new THREE.Mesh(new THREE.PlaneGeometry(4, 4), new THREE.ShaderMaterial({
      fragmentShader: PLATE,
      vertexShader: 'varying vec2 vUv; void main() { vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }',
      uniforms: { ring: { value: this.texture }, tint: this.tint, pointer: { value: 0 } },
      transparent: true, depthWrite: false, toneMapped: false,
      blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor,
    }));
    this.plate.rotation.x = -Math.PI / 2;
    this.plate.position.y = FLOOR_Y + .002;

    const material = new THREE.MeshStandardMaterial({ color: 0x9a9fa6, metalness: 1, roughness: .34 });
    material.onBeforeCompile = (shader) => {
      shader.uniforms.tint = this.tint;
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', '#include <common>\nattribute vec2 light;\nvarying vec2 vLight;\nvarying float vTop;')
        .replace('#include <begin_vertex>', '#include <begin_vertex>\nvLight = light;\nvTop = position.y;');
      shader.fragmentShader = shader.fragmentShader
        .replace('#include <common>', '#include <common>\nuniform vec3 tint;\nvarying vec2 vLight;\nvarying float vTop;')
        .replace('#include <emissivemap_fragment>', `
          float up = .25 + .75 * smoothstep(0., .8, vTop);
          totalEmissiveRadiance += tint * (vLight.x * up * 1.5 + pow(vLight.x, 3.) * up * .5) + vec3(.80, .86, .90) * vLight.y * up;`);
    };
    this.pins = new THREE.InstancedMesh(pinGeometry(), material, COUNT);
    this.pins.frustumCulled = false;
    this.light = new THREE.InstancedBufferAttribute(new Float32Array(COUNT * 2), 2);
    this.pins.geometry.setAttribute('light', this.light);
    this.group = new THREE.Group();
    this.group.add(this.plate, this.pins);

    this.lamp = new THREE.PointLight(led, 0, 2.2, 1.8);                 // відсвіт кільця на боці кришечки
  }

  // Кадр датчика, який щойно показали: turn як вище, hit: спрацював поворот.
  follow(heading, turn, hit) {
    this.turn = turn;
    this.from = heading + turn;
    if (hit) this.strike(heading);
  }

  strike(at) {
    for (let i = 0; i < COUNT; i++) this.trail[i] = Math.max(this.trail[i], bell(wrap(i * GAP - at), .13) * 1.25);
  }

  // heading: верх літери Т; swell: висота загальної хвилі під кільцем; scan: кут променя, поки шукаємо кришечку.
  update(dt, { heading, awake, scan, swell, glow }) {
    this.open = awake ? Math.min(1, this.open + dt * 1.15) : Math.max(0, this.open - dt * 2.2);
    if (!awake) this.turn = 0;
    const before = this.pointer;
    this.pointer += wrap(heading - this.pointer) * ease(dt, 40);
    const moved = wrap(this.pointer - before);
    this.live += ((this.turn ? 1 : 0) - this.live) * ease(dt, this.turn ? 14 : 4);
    if (!this.turn) this.from = this.pointer;

    const side = Math.sign(this.turn);
    const done = side ? Math.max(0, Math.min(this.step, side * wrap(this.from - this.pointer))) : 0;
    const progress = done / this.step;
    this.charge += (progress - this.charge) * ease(dt, 18);
    const targets = [this.from - this.step, this.from + this.step];
    let shift = 0;
    this.gates.forEach((gate, k) => {
      const way = wrap(targets[k] - gate);
      this.gates[k] = wrap(gate + way * ease(dt, 16));
      shift = Math.max(shift, Math.abs(way));
    });

    const color = this.enabled ? this.led : WHITE;
    this.tint.value.lerp(color, ease(dt, 8));

    let busy = shift > .002 || Math.abs(moved) > .0004 || this.turn !== 0 || this.live > .01 || this.charge > .01
      || (this.open > 0 && this.open < 1) || scan !== null || this.flash > .01;
    const fade = Math.exp(-dt * 2.1);
    const hide = Math.exp(-dt * 16);                                     // крутиш назад: старий слід попереду одразу гасне
    this.flash = Math.max(this.flash * Math.exp(-dt * 4.5), Math.max(0, swell) ** 1.5);       // один спалах на всю хвилю, без блимання
    const matrix = this.pins.instanceMatrix.array;
    for (let i = 0; i < COUNT; i++) {
      const a = i * GAP;
      const off = wrap(a - this.pointer);
      const along = clamp(moved ? -off / moved : 0);                     // найближча точка шляху за цей кадр
      const path = bell(off + moved * along, .075);
      this.trail[i] = Math.max(this.trail[i] * (side * off < 0 ? hide : fade), path * this.live);

      // Розкриття: від верху двома фронтами донизу. Поки шукаємо, штифти виринають лише там, де проходить промінь.
      const away = Math.abs(wrap(a - Math.PI / 2)) / Math.PI;
      const opened = clamp(this.open * 2 - away);
      const beam = scan === null ? 0 : bell(wrap(a - scan), .3);
      const shown = Math.max(opened * opened * (3 - 2 * opened), beam * .8);
      const front = opened * (1 - opened) * 3;

      const arc = side ? clamp(side * wrap(this.from - a) / GAP + .5) * clamp(side * wrap(a - this.pointer) / GAP + 1) : 0;
      const gate = Math.max(bell(wrap(a - this.gates[0]), .034) * (side > 0 ? .3 + .9 * this.charge ** 2 : side < 0 ? 0 : .34),
        bell(wrap(a - this.gates[1]), .034) * (side < 0 ? .3 + .9 * this.charge ** 2 : side > 0 ? 0 : .34));
      const tip = bell(off, .085);
      const height = .045 + gate * .075 + tip * (.05 + .17 * this.live) + arc * .022 * (1 + this.charge) + this.trail[i] * .03
        + swell * (swell > 0 ? .13 : .03) + front * .09;
      const size = Math.max(.0001, height * shown);
      const green = Math.max(this.trail[i], arc * (.28 + .4 * this.charge), front * .7, beam * .85)
        + this.flash * .6 + glow * .16;
      const white = (gate + tip * (.42 * (1 - this.live) + .25 * this.live)) * shown;

      const seen = Math.min(1, shown * 5);                               // сховані штифти зникають зовсім
      const sin = Math.sin(a) * seen;
      const cos = Math.cos(a) * seen;
      const m = i * 16;
      matrix[m] = -sin;                                                  // вісь X штифта вздовж кола, Z назовні
      matrix[m + 2] = -cos;
      matrix[m + 5] = size;
      matrix[m + 8] = cos;
      matrix[m + 10] = -sin;
      matrix[m + 12] = Math.cos(a) * RADIUS;
      matrix[m + 13] = FLOOR_Y;
      matrix[m + 14] = -Math.sin(a) * RADIUS;
      matrix[m + 15] = 1;
      this.light.array[i * 2] = green * shown;
      this.light.array[i * 2 + 1] = white;
      this.data[i * 4] = Math.min(255, green * shown * 127);
      this.data[i * 4 + 1] = Math.min(255, tip * shown * 60);
      this.data[i * 4 + 2] = shown * 255;
      if (this.trail[i] > .012) busy = true;
    }
    this.pins.instanceMatrix.needsUpdate = true;
    this.light.needsUpdate = true;
    this.texture.needsUpdate = true;
    this.plate.material.uniforms.pointer.value = this.pointer;

    const beam = scan === null ? this.pointer : scan;
    this.lamp.position.set(Math.cos(beam) * 1.25, -.12, -Math.sin(beam) * 1.25);
    this.lamp.color.copy(this.tint.value);
    this.lamp.intensity = (scan === null ? this.live * this.open : .5) * (1.1 + this.charge * .9);
    this.moving = busy;
  }
}

const WHITE = new THREE.Color(.62, .66, .70);
