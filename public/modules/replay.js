/**
 * replay.js
 * Replay log parsing and the score simulation the replay viewer plays back.
 * Mirrors the scoring in public/js/player.js and URLATE-v3l-backend src/replay-judge.ts.
 */
import { holdTickCount, msToFrames, lowerBound, upperBound } from "./utils.js";

const HOLD_NOTE = 2;
const SCORE_BASE = 100000000;
/** Same as the note hit radius in player.js trackMouseSelection, in canvas widths. */
export const NOTE_RADIUS_RATIO = 1 / 40;
export const BULLET_RADIUS_RATIO = 1 / 80;

const toEvent = (row) => ({
  seekMs: Number(row[0]),
  wallMs: Number(row[1]),
  kind: String(row[2]),
  index: Number(row[3]),
  x: Number(row[4]),
  y: Number(row[5]),
  judge: String(row[6] ?? ""),
  key: String(row[7] ?? ""),
});

/**
 * Decode the cursor track that player.js encodeCursorTrack writes into points sorted by song time.
 * @param {{ hz: number, scale: number, data: number[] } | undefined} cursor
 * @returns {{ seekMs: number, wallMs: number, x: number, y: number }[]}
 */
export const decodeCursorTrack = (cursor) => {
  if (!cursor || !Array.isArray(cursor.data) || !(cursor.scale > 0)) return [];
  const { data, scale } = cursor;
  const points = [];
  let wallMs = 0;
  let seekMs = 0;
  let x = 0;
  let y = 0;
  for (let i = 0; i + 3 < data.length; i += 4) {
    wallMs += Number(data[i]);
    seekMs += Number(data[i + 1]);
    x += Number(data[i + 2]);
    y += Number(data[i + 3]);
    if (!Number.isFinite(wallMs + seekMs + x + y)) return [];
    points.push({ seekMs, wallMs, x: x / scale, y: y / scale });
  }
  return points;
};

const bySongTime = (a, b) => a.seekMs - b.seekMs || a.wallMs - b.wallMs;

/**
 * Read a replay log as the backend stores it (an envelope with `replay`) or a bare `{ v: 2, events }` record.
 * @param {string} text
 * `path` is every known cursor position (the cursor track and the events) sorted by song time.
 * @returns {{ meta: object, settings: object, events: object[], track: object[], path: object[], client: string | null }}
 */
export const parseReplayFile = (text) => {
  const data = JSON.parse(text);
  const replay = data && typeof data == "object" && "replay" in data ? data.replay : data;
  if (!replay || typeof replay != "object" || !Array.isArray(replay.events)) {
    throw new Error("No replay events in this file.");
  }
  if (replay.v != 2) throw new Error(`Unsupported replay version: ${replay.v}`);
  const meta = replay === data ? {} : data;
  const events = replay.events.filter((row) => Array.isArray(row) && row.length >= 8).map(toEvent);
  events.sort(bySongTime);
  const track = decodeCursorTrack(replay.cursor);
  const path = track.length ? [...track, ...events].sort(bySongTime) : events;
  return { meta, settings: replay.settings ?? {}, events, track, path, client: replay.client ?? null };
};

export const rateFactor = (rate) => (rate >= 1 ? rate * 0.5 + 0.5 : rate * rate * 1.3 - 0.3);

export const lastAt = (events, seekMs) => {
  let low = 0;
  let high = events.length;
  while (low < high) {
    const mid = (low + high) >> 1;
    if (events[mid].seekMs <= seekMs) low = mid + 1;
    else high = mid;
  }
  return low - 1;
};

/** Cursor position at a song time, interpolated between the logged points. `gap` is the ms between the two points. */
export const cursorAt = (events, seekMs) => {
  if (!events.length) return { x: 0, y: 0, gap: Infinity };
  const i = lastAt(events, seekMs);
  if (i < 0) return { x: events[0].x, y: events[0].y, gap: Infinity };
  const a = events[i];
  const b = events[i + 1];
  if (!b || b.seekMs == a.seekMs) return { x: a.x, y: a.y, gap: b ? 0 : Infinity };
  const t = (seekMs - a.seekMs) / (b.seekMs - a.seekMs);
  return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, gap: b.seekMs - a.seekMs };
};

export class ReplaySim {
  /**
   * @param {object} options - { pattern, timing, events, soundOffset, displayOffset, rate }
   */
  constructor({ pattern, timing, events, soundOffset, displayOffset, rate }) {
    this.pattern = pattern;
    this.timing = timing;
    this.events = events;
    this.soundOffset = soundOffset;
    this.displayOffset = displayOffset;
    this.rate = rate;
    this.noteCount = pattern.patterns.length;
    this.basic = SCORE_BASE / this.noteCount;
    this.factor = rateFactor(rate);
    this.lastBulletBeat = pattern.bullets.length ? pattern.bullets[pattern.bullets.length - 1].beat : null;
    this.reset();
  }

  reset() {
    this.cursor = 0;
    this.seekMs = -Infinity;
    this.triggerIndex = 0;
    this.score = 0;
    this.combo = 0;
    this.maxCombo = 0;
    this.counts = { perfect: 0, great: 0, good: 0, bad: 0, miss: 0, bullet: 0 };
    this.noteBeats = this.pattern.patterns.map((note) => note.beat);
    this.destroyedNotes = new Set();
    this.missedNotes = new Set();
    this.grabbedNotes = new Set();
    this.releasedNotes = new Set();
    this.holds = new Map();
    this.destroyedBullets = new Set();
    this.hitBullets = new Set();
    this.finishedAt = null;
  }

  beatsAt(seekMs) {
    return Number(this.timing.beatAt(seekMs - (this.pattern.information.offset + this.soundOffset)).toPrecision(10));
  }

  renderBeatsAt(seekMs) {
    return this.beatsAt(seekMs + this.displayOffset);
  }

  framesFrom(target, beats) {
    return msToFrames((this.timing.msAt(beats) - this.timing.msAt(target)) / this.rate);
  }

  addScore(judge, weight = 1) {
    if (judge == "Miss") {
      this.combo = 0;
      return;
    }
    this.combo++;
    this.maxCombo = Math.max(this.maxCombo, this.combo);
    const base = this.basic * weight;
    if (judge == "Perfect") this.score += Math.round((base + this.combo * 5) * this.factor);
    else if (judge == "Great") this.score += Math.round((base * 0.8 + this.combo * 5) * this.factor);
    else if (judge == "Good") this.score += Math.round((base * 0.4 + this.combo * 3) * this.factor);
    else {
      this.combo = 0;
      this.score += Math.round(base * 0.1 * this.factor);
    }
  }

  countJudge(judge) {
    const key = judge.toLowerCase();
    if (key in this.counts) this.counts[key]++;
    else this.counts.miss++;
  }

  advanceTicks(beats, hooks) {
    for (const [i, hold] of this.holds) {
      const beat = this.pattern.patterns[i].beat;
      const from = hold.next;
      while (hold.next < hold.total - 1 && beat + hold.next <= beats) {
        hold.next++;
        this.addScore("Perfect", 2 / hold.total);
      }
      if (hold.next > from) hooks?.tick?.(i, hold);
    }
  }

  destroyBulletsUntil(beat, hooks) {
    const end = upperBound(this.pattern.bullets, beat);
    for (let j = 0; j < end; j++) {
      if (this.destroyedBullets.has(j)) continue;
      this.destroyedBullets.add(j);
      hooks?.explode?.(j);
    }
  }

  checkLastNote(i, hooks) {
    if (i != this.noteCount - 1) return;
    this.finishedAt = this.seekMs;
    if (this.lastBulletBeat !== null) this.destroyBulletsUntil(this.lastBulletBeat, hooks);
  }

  applyEvent(event, hooks) {
    const note = this.pattern.patterns[event.index];
    const beats = this.beatsAt(event.seekMs);
    this.advanceTicks(this.renderBeatsAt(event.seekMs), hooks);
    switch (event.kind) {
      case "press": {
        if (!note || this.destroyedNotes.has(event.index)) break;
        this.countJudge(event.judge);
        this.destroyedNotes.add(event.index);
        if (note.value == HOLD_NOTE) {
          const hold = { total: holdTickCount(note.duration), next: 1, judge: event.judge, motes: [] };
          while (hold.next < hold.total - 1 && note.beat + hold.next <= beats) hold.next++;
          this.holds.set(event.index, hold);
          this.grabbedNotes.add(event.index);
          this.addScore(event.judge, 2 / hold.total);
        } else {
          this.noteBeats[event.index] = beats;
          this.addScore(event.judge);
          this.checkLastNote(event.index, hooks);
        }
        break;
      }
      case "release": {
        const hold = this.holds.get(event.index);
        if (!note || !hold) break;
        this.advanceTicks(beats, hooks);
        this.holds.delete(event.index);
        this.grabbedNotes.delete(event.index);
        this.releasedNotes.add(event.index);
        this.countJudge(event.judge || "Miss");
        this.noteBeats[event.index] = beats - note.duration;
        this.addScore(event.judge, 2 / hold.total);
        this.checkLastNote(event.index, hooks);
        break;
      }
      case "miss":
        if (!note) break;
        this.destroyedNotes.add(event.index);
        this.missedNotes.add(event.index);
        this.counts.miss += note.value == HOLD_NOTE ? 2 : 1;
        this.addScore("Miss");
        this.checkLastNote(event.index, hooks);
        break;
      case "bullet":
        this.counts.bullet++;
        this.combo = 0;
        this.destroyedBullets.add(event.index);
        this.hitBullets.add(event.index);
        break;
    }
    hooks?.event?.(event, note);
  }

  /**
   * Move forward to a song time, applying every event up to it. Going back needs reset() first.
   * @param {number} seekMs
   * @param {object} [hooks] - { event, tick, explode } callbacks for the effects of a live playback
   */
  advanceTo(seekMs, hooks) {
    if (seekMs < this.seekMs) this.reset();
    while (this.cursor < this.events.length && this.events[this.cursor].seekMs <= seekMs) {
      this.seekMs = this.events[this.cursor].seekMs;
      this.applyEvent(this.events[this.cursor], hooks);
      this.cursor++;
    }
    this.seekMs = seekMs;
    const beats = this.renderBeatsAt(seekMs);
    this.advanceTicks(beats, hooks);
    const triggers = this.pattern.triggers;
    while (this.triggerIndex < triggers.length && triggers[this.triggerIndex].beat <= beats) {
      const trigger = triggers[this.triggerIndex];
      if (trigger.value == 0 && !this.destroyedBullets.has(trigger.num)) {
        this.destroyedBullets.add(trigger.num);
        hooks?.explode?.(trigger.num);
      } else if (trigger.value == 1) {
        this.destroyBulletsUntil(trigger.beat, hooks);
      }
      this.triggerIndex++;
    }
  }

  /** The visible bullet indexes at a render beat, the same range the game draws. */
  bulletRange(beats) {
    return [lowerBound(this.pattern.bullets, beats - 32), upperBound(this.pattern.bullets, beats)];
  }
}

/**
 * Timing and pacing numbers for a whole replay.
 * @returns {{ presses: object[], meanMs: number, sdMs: number, farPresses: number, wallRatio: number | null, pauses: object[] }}
 */
export const analyzeReplay = ({ pattern, timing, events, settings, rate, soundOffset }) => {
  const offset = pattern.information.offset + soundOffset;
  const beatsAt = (seekMs) => timing.beatAt(seekMs - offset);
  const presses = [];
  let farPresses = 0;
  const width = Number(settings.canvasWidth) || 16;
  const height = Number(settings.canvasHeight) || 9;
  for (const event of events) {
    if (event.kind != "press" && event.kind != "release") continue;
    const note = pattern.patterns[event.index];
    if (!note) continue;
    const target = event.kind == "release" ? note.beat + note.duration : note.beat;
    const deltaMs = (timing.msAt(beatsAt(event.seekMs)) - timing.msAt(target)) / rate;
    presses.push({ seekMs: event.seekMs, deltaMs, kind: event.kind, judge: event.judge, index: event.index });
    if (event.kind == "press") {
      const dx = ((event.x - note.x) * width) / 200;
      const dy = ((event.y - note.y) * height) / 200;
      if (Math.hypot(dx, dy) > width * NOTE_RADIUS_RATIO * 1.25) farPresses++;
    }
  }
  const taps = presses.filter((p) => p.kind == "press");
  const meanMs = taps.length ? taps.reduce((sum, p) => sum + p.deltaMs, 0) / taps.length : 0;
  const sdMs = taps.length ? Math.sqrt(taps.reduce((sum, p) => sum + (p.deltaMs - meanMs) ** 2, 0) / taps.length) : 0;

  const pauses = [];
  let pausedWall = 0;
  let open = null;
  for (const event of events) {
    if (event.kind == "pause" && !open) open = event;
    else if (event.kind == "resume" && open) {
      pauses.push({ seekMs: open.seekMs, wallMs: event.wallMs - open.wallMs });
      pausedWall += event.wallMs - open.wallMs;
      open = null;
    }
  }
  let wallRatio = null;
  if (events.length > 1) {
    const first = events[0];
    const last = events[events.length - 1];
    const songSpan = last.seekMs - first.seekMs;
    const wallSpan = last.wallMs - first.wallMs - pausedWall;
    if (songSpan > 1000) wallRatio = (wallSpan * rate) / songSpan;
  }
  return { presses, meanMs, sdMs, farPresses, wallRatio, pauses };
};
