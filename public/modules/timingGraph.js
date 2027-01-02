/**
 * timingGraph.js
 * Result screen graph of how early or late each note was hit, with the missed sections marked.
 */

const JUDGE_COLORS = {
  Perfect: "#4dbc94",
  Great: "#57d147",
  Good: "#43a7e0",
  Bad: "#b0675a",
};
const MISS_COLOR = "#ed4e32";
const BULLET_COLOR = "#d4d4d4";
const PERFECT_MS = 50;
const RANGES_MS = [75, 125, 200, 300];
const RANGE_COVERAGE = 0.95;
const SECTION_GAP_MS = 2000;

const missSections = (misses) => {
  const sections = [];
  for (const { ms } of misses.toSorted((a, b) => a.ms - b.ms)) {
    const last = sections.at(-1);
    if (last && ms - last.to <= SECTION_GAP_MS) last.to = ms;
    else sections.push({ from: ms, to: ms });
  }
  return sections;
};

/** Smallest range in milliseconds that holds most hits. The rest sit on the edge. */
const timingRange = (hits) =>
  RANGES_MS.find(
    (ms) => hits.filter(({ deltaMs }) => Math.abs(deltaMs) <= ms).length >= hits.length * RANGE_COVERAGE,
  ) ?? RANGES_MS.at(-1);

/**
 * @param {CanvasRenderingContext2D} ctx
 * @param {object} play
 * @param {{ ms: number, deltaMs: number, judge: string }[]} play.hits - deltaMs is negative for an early hit
 * @param {{ ms: number, isBullet: boolean }[]} play.misses
 * @param {number} play.songMs
 */
export const drawTimingGraph = (ctx, { hits, misses, songMs }) => {
  const { width, height } = ctx.canvas;
  const unit = height / 50;
  const pad = unit * 2;
  const mid = height / 2;
  const tick = unit * 7;
  const range = timingRange(hits);
  const scale = (mid - tick - unit * 2) / range;
  const xAt = (ms) => pad + (width - pad * 2) * Math.min(1, Math.max(0, ms / songMs));
  const yAt = (deltaMs) => mid + Math.min(range, Math.max(-range, deltaMs)) * scale;

  // Background
  ctx.clearRect(0, 0, width, height);
  ctx.fillStyle = "rgba(0, 0, 0, 0.3)";
  ctx.fillRect(0, 0, width, height);
  ctx.fillStyle = "rgba(255, 255, 255, 0.08)";
  ctx.fillRect(0, yAt(-PERFECT_MS), width, PERFECT_MS * 2 * scale);
  ctx.fillStyle = "rgba(255, 255, 255, 0.4)";
  ctx.fillRect(0, mid - unit / 2, width, unit);

  // Missed sections
  ctx.fillStyle = MISS_COLOR;
  ctx.globalAlpha = 0.35;
  for (const { from, to } of missSections(misses)) {
    ctx.fillRect(xAt(from) - unit * 2, 0, xAt(to) - xAt(from) + unit * 4, height);
  }
  ctx.globalAlpha = 1;
  for (const { ms, isBullet } of misses) {
    ctx.fillStyle = isBullet ? BULLET_COLOR : MISS_COLOR;
    ctx.fillRect(xAt(ms) - unit, isBullet ? height - tick : 0, unit * 2, tick);
  }

  // Hits
  ctx.globalAlpha = 0.9;
  for (const { ms, deltaMs, judge } of hits) {
    ctx.fillStyle = JUDGE_COLORS[judge];
    ctx.beginPath();
    ctx.arc(xAt(ms), yAt(deltaMs), unit * 1.4, 0, 2 * Math.PI);
    ctx.fill();
  }
  ctx.globalAlpha = 1;
};
