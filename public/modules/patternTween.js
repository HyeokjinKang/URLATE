/**
 * patternTween.js
 * Editor only: eases edited pattern elements from their previous values to the new ones.
 */
import { easeInQuad, easeOutCubic, easeOutQuart, isOffscreen } from "./utils.js";
import { Timing } from "./pattern.js";
import Updater from "./updater.js";

const SIDE_DURATION = 400;

const MOTIONS = {
  patterns: { duration: 300, ease: easeOutQuart },
  bullets: { duration: 200, ease: easeOutCubic },
  triggers: { duration: 300, ease: easeOutQuart },
};

const OUTSIDE_X = 110;

const ELEMENT_KEYS = ["patterns", "bullets", "triggers"];

const TWEEN_KEYS = {
  patterns: ["beat", "x", "y", "direction", "duration"],
  bullets: ["beat", "side", "location", "angle", "speed"],
  triggers: ["beat", "x", "y", "duration", "bpm", "opacity", "speed", "size", "weight"],
};

const valueOf = (element, key) => (key == "side" ? (element.side ?? (element.direction == "L" ? 0 : 1)) : element[key]);

const splitUnit = (value) => {
  if (typeof value == "number") return Number.isFinite(value) ? { number: value, unit: "" } : null;
  const match = /^(-?\d+(?:\.\d+)?)([a-z%]*)$/i.exec(value);
  return match && { number: Number(match[1]), unit: match[2] };
};

const isTweenable = (from, to) => {
  const [a, b] = [splitUnit(from), splitUnit(to)];
  return !!a && !!b && a.unit == b.unit && a.number != b.number;
};

const mix = (from, to, ratio) => {
  const [a, b] = [splitUnit(from), splitUnit(to)];
  const number = a.number + (b.number - a.number) * ratio;
  return typeof to == "number" ? number : `${number}${b.unit}`;
};

export default class PatternTween {
  constructor() {
    this.ids = new WeakMap();
    this.tweens = new Map();
  }

  /**
   * Deep copy of a pattern whose elements are still recognized as the originals.
   * @param {object} pattern
   * @returns {object}
   */
  clone(pattern) {
    const copy = structuredClone(pattern);
    for (const key of ELEMENT_KEYS) {
      pattern[key].forEach((element, i) => {
        if (!this.ids.has(element)) this.ids.set(element, Symbol());
        this.ids.set(copy[key][i], this.ids.get(element));
      });
    }
    return copy;
  }

  /**
   * Patterns in a form that can be stored as JSON without losing which elements are the same.
   * @param {object[]} patterns
   * @returns {{patterns: object[], ids: number[][][]}}
   */
  dump(patterns) {
    const numbers = new Map();
    const numberOf = (element) => {
      const id = this.ids.get(element) ?? element;
      if (!numbers.has(id)) numbers.set(id, numbers.size);
      return numbers.get(id);
    };
    return { patterns, ids: patterns.map((pattern) => ELEMENT_KEYS.map((key) => pattern[key].map(numberOf))) };
  }

  /**
   * Take back patterns from `dump`.
   * @param {{patterns: object[], ids: number[][][]}} dumped
   * @returns {object[]}
   */
  load({ patterns, ids }) {
    const symbols = new Map();
    patterns.forEach((pattern, i) => {
      ELEMENT_KEYS.forEach((key, v1) => {
        pattern[key].forEach((element, j) => {
          const number = ids[i][v1][j];
          if (!symbols.has(number)) symbols.set(number, Symbol());
          this.ids.set(element, symbols.get(number));
        });
      });
    });
    return patterns;
  }

  /**
   * Start easing every element whose values differ between two states of the pattern.
   * @param {object} before
   * @param {object} after
   */
  start(before, after) {
    const now = performance.now();
    for (const key of ELEMENT_KEYS) {
      const previous = new Map(before[key].map((element) => [this.ids.get(element), element]));
      for (const element of after[key]) {
        const id = this.ids.get(element);
        const old = id && previous.get(id);
        if (!old) continue;
        if (old.value !== element.value) {
          this.tweens.delete(id);
          continue;
        }
        if (TWEEN_KEYS[key].every((name) => valueOf(old, name) === valueOf(element, name))) continue;
        const shown = this.shown(key, old, now);
        const from = {};
        for (const name of TWEEN_KEYS[key]) {
          const value = valueOf(shown, name);
          if (isTweenable(value, valueOf(element, name))) from[name] = value;
        }
        this.tweens.set(id, { from, startedAt: now, duration: "side" in from ? SIDE_DURATION : MOTIONS[key].duration });
      }
    }
  }

  /**
   * The element as it should be drawn, or the element itself when it isn't moving.
   * @param {string} key - "patterns", "bullets" or "triggers"
   * @param {object} element
   * @param {number} [now]
   * @returns {object}
   */
  shown(key, element, now = performance.now()) {
    const tween = this.tweens.get(this.ids.get(element));
    if (!tween || now - tween.startedAt >= tween.duration) return element;
    const elapsed = Math.max(now - tween.startedAt, 0);
    const { duration, ease } = MOTIONS[key];
    const eased = ease(Math.min(elapsed / duration, 1));
    const result = { ...element };
    for (const name of TWEEN_KEYS[key]) {
      if (!(name in tween.from)) continue;
      const ratio = name == "side" ? elapsed / SIDE_DURATION : eased;
      result[name] = mix(tween.from[name], valueOf(element, name), ratio);
    }
    return result;
  }

  /**
   * The pattern as it should be drawn. Moving elements are replaced and re-sorted by beat,
   * `indexes` holds the index in the pattern of each element, or null when nothing moved.
   * @param {object} pattern
   * @param {Timing} timing - the pattern's timing
   * @returns {{isMoving: boolean, elements: object[][], indexes: (number[]|null)[], timing: Timing}}
   */
  view(pattern, timing) {
    const now = performance.now();
    for (const [id, { startedAt, duration }] of this.tweens) {
      if (now - startedAt >= duration) this.tweens.delete(id);
    }
    const view = {
      isMoving: this.tweens.size > 0,
      elements: ELEMENT_KEYS.map((key) => pattern[key]),
      indexes: [null, null, null],
      timing,
    };
    if (!view.isMoving) return view;
    ELEMENT_KEYS.forEach((key, v1) => {
      if (!pattern[key].some((element) => this.tweens.has(this.ids.get(element)))) return;
      const entries = pattern[key].map((element, index) => ({ element: this.shown(key, element, now), index }));
      entries.sort((a, b) => a.element.beat - b.element.beat);
      view.elements[v1] = entries.map(({ element }) => element);
      view.indexes[v1] = entries.map(({ index }) => index);
    });
    if (view.indexes[2]) view.timing = new Timing({ information: pattern.information, triggers: view.elements[2] });
    return view;
  }

  /**
   * Position of a bullet from a view. While its side changes, it leaves through the edge
   * of the old side and then enters from the edge of the new one.
   * @param {object} bullet
   * @param {number} beat
   * @param {Timing} timing
   * @returns {{x: number, y: number, angle: number, direction: string}}
   */
  static bulletPos(bullet, beat, timing) {
    if (bullet.side === undefined) {
      return { ...Updater.bulletPos(bullet, beat, timing), direction: bullet.direction };
    }
    const direction = bullet.side < 0.5 ? "L" : "R";
    const pos = Updater.bulletPos({ ...bullet, direction }, beat, timing);
    if (isOffscreen(pos.x, pos.y)) return { ...pos, direction };
    const hidden = 1 - Math.abs(bullet.side - 0.5) * 2;
    const isLeaving = direction != bullet.direction;
    const ratio = isLeaving ? easeInQuad(hidden) : 1 - easeOutCubic(1 - hidden);
    return { ...pos, x: mix(pos.x, direction == "L" ? -OUTSIDE_X : OUTSIDE_X, ratio), direction };
  }
}
