/**
 * uiSound.js
 * Menu sounds and press feedback, built from the hit sound picked in the settings.
 */
/* global Howler */
import { hitSoundSrc, holdTickSoundSrc } from "./utils.js";

const SAMPLES = { hit: hitSoundSrc, tick: holdTickSoundSrc };

// rate: playback rate (1.122 = +2 semitones), at: seconds from the start of the cue
const CUES = {
  hover: [{ sample: "tick", gain: 0.4 }],
  move: [{ sample: "tick", gain: 0.8 }],
  select: [{ sample: "hit", gain: 0.6 }],
  back: [{ sample: "hit", gain: 0.5, rate: 0.794 }],
  on: [{ sample: "tick", gain: 0.9, rate: 1.189 }],
  off: [{ sample: "tick", gain: 0.9, rate: 0.841 }],
  start: [
    { sample: "hit", gain: 0.8 },
    { sample: "tick", gain: 0.9, rate: 1.122, at: 0.08 },
    { sample: "tick", gain: 0.6, rate: 1.335, at: 0.16 },
  ],
  deny: [
    { sample: "tick", gain: 0.9, rate: 0.667 },
    { sample: "tick", gain: 0.9, rate: 0.667, at: 0.09 },
  ],
};

const REPEAT_GAP_MS = 40;
const PRESS_MS = 250;
const PRESS_EASING = "cubic-bezier(0.34, 1.56, 0.64, 1)";

/**
 * Create the menu sounds of a page.
 * @param {() => object} getSettings
 */
export const createUiSound = (getSettings) => {
  let buffers = {};
  let loading = null;
  const playedAt = {};

  // Howler suspends the audio context after 30 seconds without a Web Audio sound.
  Howler.autoSuspend = false;

  /**
   * Load the samples of a hit sound.
   * @param {string} name
   */
  const load = async (name) => {
    if (!Howler.ctx || loading == name) return;
    loading = name;
    try {
      const entries = await Promise.all(
        Object.entries(SAMPLES).map(async ([sample, src]) => {
          const res = await fetch(src(name));
          if (!res.ok) throw new Error(`${res.status} ${res.url}`);
          return [sample, await Howler.ctx.decodeAudioData(await res.arrayBuffer())];
        }),
      );
      if (loading == name) buffers = Object.fromEntries(entries);
    } catch (error) {
      if (loading == name) loading = null;
      console.error(`Failed to load the menu sounds.\n${error}`);
    }
  };

  const schedule = (cue) => {
    const { master, effect } = getSettings().sound.volume;
    const { ctx } = Howler;
    for (const { sample, gain, rate = 1, at = 0 } of CUES[cue]) {
      if (!buffers[sample]) return;
      const source = ctx.createBufferSource();
      const volume = ctx.createGain();
      source.buffer = buffers[sample];
      source.playbackRate.value = rate;
      volume.gain.value = gain * master * effect;
      source.connect(volume).connect(ctx.destination);
      source.start(ctx.currentTime + at);
    }
  };

  /**
   * Play a menu sound.
   * @param {keyof typeof CUES} cue
   */
  const play = (cue) => {
    const now = performance.now();
    if (!buffers.hit || now - (playedAt[cue] ?? -Infinity) < REPEAT_GAP_MS) return;
    playedAt[cue] = now;
    if (Howler.ctx.state == "running") schedule(cue);
    else if (navigator.userActivation?.hasBeenActive) {
      Howler.ctx
        .resume()
        .then(() => schedule(cue))
        .catch(() => {});
    }
  };

  /**
   * Play the hover sound when the pointer moves onto another matching element.
   * @param {(target: Element) => Element | null} find
   */
  const watchHover = (find) => {
    let x, y;
    document.addEventListener("pointerover", (event) => {
      // Scrolling under a resting pointer also fires pointerover.
      const isMoved = event.screenX != x || event.screenY != y;
      x = event.screenX;
      y = event.screenY;
      if (!isMoved || event.pointerType == "touch") return;
      const element = find(event.target);
      if (element && !element.contains(event.relatedTarget)) play("hover");
    });
  };

  return { load, play, watchHover };
};

/**
 * Show an element being pressed, for input that :active does not cover.
 * @param {Element} element
 */
export const pressElement = (element) =>
  element?.animate({ scale: [0.95, 1] }, { duration: PRESS_MS, easing: PRESS_EASING });
