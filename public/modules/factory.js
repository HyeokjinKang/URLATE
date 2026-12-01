/**
 * factory.js
 * Creates game objects.
 */
import { Config } from "./constants.js";

const EXPLOSION_POOL = [];
const CLICK_POOL = [];
const JUDGE_POOL = [];

const rand = (min, max) => min + Math.random() * (max - min);

/** Builds the plain data for the game objects (particles, notes, ...) drawn on the canvas. */
export default class Factory {
  /**
   * Build the particle data for an explosion effect.
   * @returns {Array<object>} the particle objects
   */
  static createExplosions(x, y) {
    const particles = [];
    const conf = Config.EXPLODE_EFFECT;
    const now = Date.now();

    for (let i = 0; i < conf.COUNT; i++) {
      const angle = Math.random() * Math.PI * 2;
      const distance = conf.SPEED * (0.8 + Math.random() * 0.4);

      const p = EXPLOSION_POOL.pop() || {};
      p.startX = x;
      p.startY = y;
      p.dx = Math.cos(angle) * distance;
      p.dy = Math.sin(angle) * distance;
      p.createdAt = now;
      p.lifeTime = conf.LIFETIME;
      p.type = "explosion";

      particles.push(p);
    }

    return particles;
  }

  /**
   * Build the data for the default click effect.
   * @returns { object }
   */
  static createClickDefault(x, y) {
    const p = CLICK_POOL.pop() || {};
    p.type = "default";
    p.x = x;
    p.y = y;
    p.createdAt = Date.now();
    p.lifeTime = Config.CLICK_EFFECT.LIFETIME;
    return p;
  }

  /**
   * Build the data for the note click effect.
   * @param {number} noteType - 0: tap, 1: wheel, 2: hold press
   * @param {boolean} judgeSkin - settings.game.judgeSkin
   * @param {string} judge
   * @param {number} [direction] - wheel direction, 1: up, -1: down
   * @returns { object }
   */
  static createClickNote(x, y, noteType, judgeSkin, judge, direction = 1) {
    const p = Factory.#clickNote(x, y, judgeSkin, judge, "hit");
    p.noteType = noteType;
    p.direction = direction;

    if (judge == "Miss") {
      p.lifeTime = Config.NOTE_CLICK_EFFECT.LIFETIME;
      return p;
    }

    p.lifeTime = Config.NOTE_HIT_EFFECT.LIFETIME;
    p.dustRise = Config.NOTE_HIT_EFFECT.DUST.RISE;
    if (noteType == 1) {
      const conf = Config.FLICK_HIT_EFFECT.DUST;
      const angle = direction > 0 ? -Math.PI / 2 : Math.PI / 2;
      p.dustRise = 0;
      Factory.#fillDust(p, conf.COUNT, () => angle + rand(-conf.CONE, conf.CONE));
    } else if (noteType == 2) {
      p.lifeTime = Config.HOLD_EFFECT.PRESS.LIFETIME;
      Factory.#fillDust(p, 0);
    } else {
      Factory.#fillDust(p, Config.NOTE_HIT_EFFECT.DUST.COUNT);
    }
    p.sparks = p.sparks || [];
    p.sparks.length = 0;
    return p;
  }

  /**
   * Build the data for the ring shown on each hold tick.
   * @param {boolean} judgeSkin - settings.game.judgeSkin
   * @param {string} judge - the judgement of the hold press
   * @returns { object }
   */
  static createHoldTick(x, y, judgeSkin, judge) {
    const p = Factory.#clickNote(x, y, judgeSkin, judge, "tick");
    p.noteType = 2;
    p.lifeTime = Config.HOLD_EFFECT.TICK.LIFETIME;
    return p;
  }

  /**
   * Build the data for the burst shown when a hold is released.
   * @param {boolean} judgeSkin - settings.game.judgeSkin
   * @param {string} judge - the judgement of the release
   * @returns { object }
   */
  static createHoldRelease(x, y, judgeSkin, judge) {
    const p = Factory.#clickNote(x, y, judgeSkin, judge, "release");
    const conf = Config.HOLD_EFFECT.RELEASE.SPARK;
    p.noteType = 2;
    p.lifeTime = Config.NOTE_HIT_EFFECT.LIFETIME;
    p.dustRise = Config.NOTE_HIT_EFFECT.DUST.RISE;
    Factory.#fillDust(p, Config.NOTE_HIT_EFFECT.DUST.COUNT);
    p.sparks = p.sparks || [];
    p.sparks.length = conf.COUNT;
    for (let i = 0; i < conf.COUNT; i++) {
      const spark = p.sparks[i] || {};
      spark.angle = (i / conf.COUNT) * Math.PI * 2 + rand(-0.2, 0.2);
      spark.speed = rand(conf.SPEED_MIN, conf.SPEED_MAX);
      spark.length = rand(0.5, 0.9);
      spark.delay = rand(0, conf.DELAY_MAX);
      spark.lifeTime = rand(conf.LIFETIME_MIN, conf.LIFETIME_MAX);
      p.sparks[i] = spark;
    }
    return p;
  }

  static #clickNote(x, y, judgeSkin, judge, stage) {
    const p = CLICK_POOL.pop() || {};
    p.type = "note";
    p.stage = stage;
    p.x = x;
    p.y = y;
    p.judgeSkin = judgeSkin;
    p.judge = judge;
    p.createdAt = Date.now();
    return p;
  }

  static #fillDust(p, count, angle = () => rand(0, Math.PI * 2)) {
    const conf = Config.NOTE_HIT_EFFECT.DUST;
    p.dust = p.dust || [];
    p.dust.length = count;
    for (let i = 0; i < count; i++) {
      const dust = p.dust[i] || {};
      dust.delay = rand(0, conf.DELAY_MAX);
      dust.lifeTime = rand(conf.LIFETIME_MIN, conf.LIFETIME_MAX);
      dust.angle = angle();
      dust.speed = rand(conf.SPEED_MIN, conf.SPEED_MAX);
      dust.size = rand(conf.SIZE_MIN, conf.SIZE_MAX);
      dust.phase = rand(0, Math.PI * 2);
      dust.color = Math.floor(Math.random() * 3);
      p.dust[i] = dust;
    }
  }

  /**
   * Build the data for the judgement text effect.
   * @param {number} x
   * @param {number} y
   * @param {boolean} judgeSkin - settings.game.judgeSkin
   * @param {string} judge
   * @param {string} [timing] - "FAST" or "LATE"
   */
  static createJudge(x, y, judgeSkin, judge, timing = null) {
    const p = JUDGE_POOL.pop() || {};
    p.x = x;
    p.y = y;
    p.judgeSkin = judgeSkin;
    p.judge = judge;
    p.timing = timing;
    p.createdAt = Date.now();
    p.lifeTime = Config.JUDGE_EFFECT.LIFETIME;
    p.type = "judge";
    return p;
  }

  /**
   * Return an object that reached the end of its life to the pool.
   */
  static recycle(p) {
    if (!p) return;
    if (p.type === "explosion") EXPLOSION_POOL.push(p);
    else if (p.type === "judge") JUDGE_POOL.push(p);
    else if (p.type === "default" || p.type === "note") CLICK_POOL.push(p);
    else console.warn("Attempted to recycle unknown object type:", p.type);
  }
}
