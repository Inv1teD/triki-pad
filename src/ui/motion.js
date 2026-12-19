// Кадри датчика -> положення кришечки в просторі. Осі: Z дивиться крізь літеру Т, світ теж Z догори.
import { Quaternion, Vector3 } from './three.module.js';

const RATE = 52;            // кадрів за секунду
const DT = 1 / RATE;
const LAG = 4.5;            // кадрів запасу: Bluetooth віддає їх пачками по 3–4, а рух має бути плавний
const UP = new Vector3(0, 0, 1);
const OVER = new Quaternion(1, 0, 0, 0);   // півоберта навколо осі X

export class Motion {
  constructor() {
    this.over = false;      // датчик у корпусі стоїть догори дном
    this.reset();
  }

  reset() {
    this.frames = [];       // { q, lin, turn, hit } з номерами від first
    this.first = 0;
    this.head = 0;          // який кадр показуємо зараз, дробове число
    this.q = null;
    this.bias = new Vector3();
    this.mean = new Vector3();
    this.calm = 0;
  }

  turnOver() {
    this.over = !this.over;
    for (const { q } of this.frames) q.multiply(OVER);
    this.q?.multiply(OVER);
  }

  get ready() {
    return this.frames.length > 0;
  }

  // turn: скільки радіан уже повернуто до наступного спрацювання
  push([gx, gy, gz, ax, ay, az], turn = 0) {
    const gyro = new Vector3(gx, gy, gz);
    const accel = new Vector3(ax, ay, az);
    const g = accel.length();
    if (this.over) accel.applyQuaternion(OVER);
    if (!this.q) {
      this.q = new Quaternion().setFromUnitVectors(accel.clone().normalize(), UP);
      this.mean.copy(gyro);
    }

    // Гіроскоп у спокої показує не нуль, а кілька градусів за секунду. Коли кришечка лежить, вчимо цей зсув.
    this.mean.lerp(gyro, 0.08);
    const steady = gyro.distanceTo(this.mean) < 2 && this.mean.length() < 9 && Math.abs(g - 1) < 0.08;
    this.calm = steady ? this.calm + DT : 0;
    if (this.calm > 0.5) {
      this.bias.lerp(this.mean, 0.1);
    } else {
      const turn = gyro.sub(this.bias).multiplyScalar(Math.PI / 180 * DT);
      if (this.over) turn.applyQuaternion(OVER);
      const angle = turn.length();
      if (angle > 1e-6) {
        this.q.multiply(new Quaternion().setFromAxisAngle(turn.divideScalar(angle), angle)).normalize();
      }
    }

    // Прискорення каже, де низ: повільно прибираємо нахил, який накопичив гіроскоп.
    const lin = accel.applyQuaternion(this.q);
    if (Math.abs(g - 1) < 0.15) {
      const fix = new Quaternion().setFromUnitVectors(lin.clone().normalize(), UP);
      this.q.premultiply(new Quaternion().slerp(fix, 0.04)).normalize();
    }
    lin.sub(UP);
    if (lin.length() < 0.08) lin.set(0, 0, 0);       // похибка датчика, а не рух
    this.frames.push({ q: this.q.clone(), lin, turn, hit: false });
    if (this.frames.length > 120) {
      this.frames.shift();
      this.first++;
    }
  }

  // На останньому кадрі спрацював поворот.
  mark() {
    if (this.ready) this.frames.at(-1).hit = true;
  }

  // Плавне положення через dt секунд після попереднього виклику. lin: прискорення без тяжіння, у g.
  // seen отримує кожен кадр, який за цей час з'явився на екрані.
  sample(dt, q, lin, seen) {
    const shown = Math.floor(this.head);
    const last = this.first + this.frames.length - 1;
    const behind = last - this.head;
    if (behind > 20 || behind < 0) this.head = Math.max(this.first, last - LAG);
    else this.head += dt * RATE * (1 + Math.max(-0.5, Math.min(1, (behind - LAG) * 0.08)));
    this.head = Math.max(this.first, Math.min(last, this.head));
    const i = Math.floor(this.head);
    for (let k = Math.max(shown + 1, this.first); k <= i; k++) seen(this.frames[k - this.first]);
    const a = this.frames[i - this.first];
    const b = this.frames[Math.min(last, i + 1) - this.first];
    q.slerpQuaternions(a.q, b.q, this.head - i);
    lin.lerpVectors(a.lin, b.lin, this.head - i);
  }

  // Куди зараз дивиться «верх» світу в осях кришечки.
  up(target) {
    return target.copy(UP).applyQuaternion(this.q.clone().invert());
  }

  // Поворот навколо вертикалі, радіани.
  yaw() {
    const x = new Vector3(1, 0, 0).applyQuaternion(this.q);
    return Math.atan2(x.y, x.x);
  }
}
