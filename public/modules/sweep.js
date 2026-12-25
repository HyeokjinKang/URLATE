/**
 * sweep.js
 * Bullet hits along the cursor's path between two moments, independent of the frame rate.
 */

/** A still mouse sends no events, so a move after a longer silence is taken to start this long before it arrived. */
const MAX_MOVE_MS = 16;
/** After a longer stall the path is dropped instead of judged. */
const MAX_SWEEP_MS = 100;

export class CursorSweep {
  #from = null;
  #moves = [];

  reset() {
    this.#from = null;
    this.#moves = [];
  }

  move(t, x, y) {
    if (this.#from) this.#moves.push({ t, x, y });
  }

  /**
   * Consume the path up to `t`.
   * @param {number} t - time in ms, on the same clock as move()
   * @param {number} songMs - the song position at `t`
   * @param {{x: number, y: number}} cursor - the latest cursor position
   * @returns {{ fromMs: number, points: {u: number, x: number, y: number}[] } | null} the song position the path starts
   *   at and its corners, where u runs from 0 at the start to 1 at `t`
   */
  advance(t, songMs, cursor) {
    const from = this.#from;
    if (!from || t - from.t > MAX_SWEEP_MS) {
      this.#from = { t, songMs, x: cursor.x, y: cursor.y };
      this.#moves = [];
      return null;
    }
    if (t <= from.t) return null;

    const points = [{ t: from.t, x: from.x, y: from.y }];
    let used = 0;
    for (; used < this.#moves.length && this.#moves[used].t <= t; used++) {
      const move = this.#moves[used];
      const last = points[points.length - 1];
      const at = Math.max(move.t, last.t);
      if (at - last.t > MAX_MOVE_MS) points.push({ t: at - MAX_MOVE_MS, x: last.x, y: last.y });
      points.push({ t: at, x: move.x, y: move.y });
    }
    this.#moves.splice(0, used);
    const end = this.#moves.length ? points[points.length - 1] : cursor;
    points.push({ t, x: end.x, y: end.y });

    this.#from = { t, songMs, x: end.x, y: end.y };
    const span = t - from.t;
    return { fromMs: from.songMs, points: points.map((p) => ({ u: (p.t - from.t) / span, x: p.x, y: p.y })) };
  }
}

/** Smallest s in [0, 1] where the point moving from (ax, ay) to (bx, by) is within `radius` of the origin, or -1. */
const enterCircle = (ax, ay, bx, by, radius) => {
  const c = ax * ax + ay * ay - radius * radius;
  if (c <= 0) return 0;
  const dx = bx - ax;
  const dy = by - ay;
  const a = dx * dx + dy * dy;
  const b = ax * dx + ay * dy;
  const disc = b * b - a * c;
  if (b >= 0 || disc < 0) return -1;
  const s = (-b - Math.sqrt(disc)) / a;
  return s <= 1 ? s : -1;
};

/**
 * First moment the cursor path touches a bullet that moves in a straight line.
 * @param {{u: number, x: number, y: number}[]} points - the path from CursorSweep.advance
 * @param {{u0: number, u1: number, from: {x: number, y: number}, to: {x: number, y: number}}} bullet - the part of the
 *   path during which the bullet exists and its position at both ends
 * @param {number} radius - the hit radius in x units
 * @param {number} aspect - the height of a y unit in x units
 * @returns {{ u: number, cursor: {x: number, y: number}, bullet: {x: number, y: number} } | null}
 */
export const firstHit = (points, { u0, u1, from, to }, radius, aspect) => {
  const bulletAt = (u) => {
    const k = u1 > u0 ? (u - u0) / (u1 - u0) : 0;
    return { x: from.x + (to.x - from.x) * k, y: from.y + (to.y - from.y) * k };
  };
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1];
    const b = points[i];
    const start = Math.max(a.u, u0);
    const end = Math.min(b.u, u1);
    if (start > end) continue;
    const cursorAt = (u) => {
      const k = b.u > a.u ? (u - a.u) / (b.u - a.u) : 1;
      return { x: a.x + (b.x - a.x) * k, y: a.y + (b.y - a.y) * k };
    };
    const c0 = cursorAt(start);
    const c1 = cursorAt(end);
    const b0 = bulletAt(start);
    const b1 = bulletAt(end);
    const s = enterCircle(c0.x - b0.x, (c0.y - b0.y) * aspect, c1.x - b1.x, (c1.y - b1.y) * aspect, radius);
    if (s < 0) continue;
    const u = start + (end - start) * s;
    return { u, cursor: cursorAt(u), bullet: bulletAt(u) };
  }
  return null;
};
