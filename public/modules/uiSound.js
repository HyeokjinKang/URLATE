/**
 * uiSound.js
 * Menu sounds and press feedback.
 */
/* global Howler */
const CUES = ["hover", "move", "select", "back", "on", "off", "start", "deny", "rank"];
const VARIED_CUES = ["hover", "move"];
const VARIATION = 0.025;
const REPEAT_GAP_MS = 40;
const PRESS_MS = 250;
const PRESS_EASING = "cubic-bezier(0.34, 1.56, 0.64, 1)";

/**
 * Create the menu sounds of a page.
 * @param {() => object} getSettings
 */
export const createUiSound = (getSettings) => {
  const buffers = {};
  const playedAt = {};

  // Howler suspends the audio context after 30 seconds without a Web Audio sound.
  Howler.autoSuspend = false;

  const load = async () => {
    if (!Howler.ctx) return;
    try {
      await Promise.all(
        CUES.map(async (cue) => {
          const res = await fetch(`/sounds/ui/${cue}.ogg`);
          if (!res.ok) throw new Error(`${res.status} ${res.url}`);
          buffers[cue] = await Howler.ctx.decodeAudioData(await res.arrayBuffer());
        }),
      );
    } catch (error) {
      console.error(`Failed to load the menu sounds.\n${error}`);
    }
  };

  const start = (cue) => {
    const { master, effect } = getSettings().sound.volume;
    const source = Howler.ctx.createBufferSource();
    const volume = Howler.ctx.createGain();
    source.buffer = buffers[cue];
    if (VARIED_CUES.includes(cue)) source.playbackRate.value = 1 + (Math.random() * 2 - 1) * VARIATION;
    volume.gain.value = master * effect;
    source.connect(volume).connect(Howler.ctx.destination);
    source.start();
  };

  /**
   * Play a menu sound.
   * @param {string} cue
   */
  const play = (cue) => {
    const now = performance.now();
    if (!buffers[cue] || now - (playedAt[cue] ?? -Infinity) < REPEAT_GAP_MS) return;
    playedAt[cue] = now;
    if (Howler.ctx.state == "running") start(cue);
    else if (navigator.userActivation?.hasBeenActive) {
      Howler.ctx
        .resume()
        .then(() => start(cue))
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
