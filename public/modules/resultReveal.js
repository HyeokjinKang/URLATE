/**
 * resultReveal.js
 * Timeline of the result screen, counted in 16th notes.
 */

const SHOW_STEP = 7;
const RANK_STEP = 16;
const COUNT_STEPS = {
  scoreText: [7, 16],
  comboText: [8, 15],
  accuracyText: [10, 16],
  perfectResult: [10, 12],
  greatResult: [11, 13],
  goodResult: [12, 14],
  badResult: [13, 15],
  missResult: [14, 16],
  bulletResult: [15, 16],
};

const easeOutCubic = (x) => 1 - (1 - x) ** 3;

/**
 * Play the result screen.
 * @param {object} options
 * @param {HTMLElement} options.container
 * @param {number} options.lead Milliseconds before the first step.
 * @param {number} options.step Milliseconds of a 16th note.
 * @param {Record<string, { value: number, format: (value: number) => string }>} options.counters By element id.
 * @param {() => void} options.onShow
 * @param {() => void} options.onRank
 * @returns {{ isFinished: () => boolean, finish: () => void }}
 */
export const revealResult = ({ container, lead, step, counters, onShow, onRank }) => {
  const startedAt = performance.now() + lead;
  let isShown = false;
  let isRanked = false;

  const render = (position) => {
    for (const [id, { value, format }] of Object.entries(counters)) {
      const [from, to] = COUNT_STEPS[id];
      const progress = Math.min(1, Math.max(0, (position - from) / (to - from)));
      document.getElementById(id).textContent = format(progress == 1 ? value : value * easeOutCubic(progress));
    }
    if (!isShown && position >= SHOW_STEP) {
      isShown = true;
      onShow();
    }
    if (!isRanked && position >= RANK_STEP) {
      isRanked = true;
      onRank();
    }
  };

  const tick = () => {
    if (isRanked) return;
    render((performance.now() - startedAt) / step);
    requestAnimationFrame(tick);
  };

  document.documentElement.style.setProperty("--lead", `${lead}ms`);
  document.documentElement.style.setProperty("--step", `${step}ms`);
  container.classList.add("reveal");
  tick();

  return {
    isFinished: () => isRanked,
    finish: () => {
      if (!isShown) return;
      render(Infinity);
      container
        .getAnimations({ subtree: true })
        .filter((animation) => animation.effect.getComputedTiming().endTime != Infinity)
        .forEach((animation) => animation.finish());
    },
  };
};
