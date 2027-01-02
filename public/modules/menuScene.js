/**
 * menuScene.js
 * Moving parts of the play card: its tilt, its backdrop and its growth into the select screen.
 */

const TILT_DEG = 5;
const TILT_FOLLOW_MS = 90;
const MAX_STEP_MS = 50;
const BACKDROP_WIDTH = 160;
const OPEN_MS = 550;
const CLOSE_MS = 400;
const EASING = "cubic-bezier(0.22, 1, 0.36, 1)";

const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

/**
 * Tilt the play card toward the pointer and drift its backdrop.
 * @param {HTMLElement} menu
 * @param {() => boolean} isActive - whether the menu is the screen being shown
 */
export const createMenuScene = (menu, isActive) => {
  const card = menu.querySelector("#playCardInner");
  const tilt = { x: 0, y: 0 };
  const target = { x: 0, y: 0 };
  let frame = null;
  let lastTime = 0;

  const tiltCard = (elapsed) => {
    const follow = 1 - Math.exp(-elapsed / TILT_FOLLOW_MS);
    const dx = (target.x - tilt.x) * follow;
    const dy = (target.y - tilt.y) * follow;
    if (Math.abs(dx) + Math.abs(dy) < 0.0005) return;
    tilt.x += dx;
    tilt.y += dy;
    card.style.transform = `rotateX(${-tilt.y * TILT_DEG}deg) rotateY(${tilt.x * TILT_DEG}deg)`;
    card.style.setProperty("--tilt-x", tilt.x);
    card.style.setProperty("--tilt-y", tilt.y);
    card.style.setProperty("--light-x", `${50 + tilt.x * 50}%`);
    card.style.setProperty("--light-y", `${50 + tilt.y * 50}%`);
  };

  const loop = (time) => {
    if (!isActive()) {
      frame = null;
      menu.classList.remove("active");
      return;
    }
    const elapsed = Math.min(time - lastTime, MAX_STEP_MS);
    lastTime = time;
    tiltCard(elapsed);
    frame = requestAnimationFrame(loop);
  };

  document.addEventListener("pointermove", ({ clientX, clientY, pointerType }) => {
    if (frame == null || pointerType == "touch") return;
    const rect = card.parentElement.getBoundingClientRect();
    const clamp = (value) => Math.min(1, Math.max(-1, value));
    target.x = clamp(((clientX - rect.left) / rect.width) * 2 - 1);
    target.y = clamp(((clientY - rect.top) / rect.height) * 2 - 1);
  });
  document.documentElement.addEventListener("pointerleave", () => {
    target.x = 0;
    target.y = 0;
  });

  return {
    start() {
      if (frame != null || reducedMotion.matches) return;
      menu.classList.add("active");
      lastTime = performance.now();
      frame = requestAnimationFrame(loop);
    },
  };
};

/**
 * Paint the blurred album behind the play card.
 * @param {HTMLCanvasElement} canvas
 * @param {HTMLImageElement} album
 */
export const paintCardBackdrop = (canvas, album) => {
  const { clientWidth, clientHeight } = canvas;
  canvas.width = BACKDROP_WIDTH;
  canvas.height = clientWidth ? Math.round((BACKDROP_WIDTH * clientHeight) / clientWidth) : BACKDROP_WIDTH / 2;
  const size = Math.max(canvas.width, canvas.height) * 1.2;
  const ctx = canvas.getContext("2d");
  ctx.filter = "blur(7px) saturate(110%)";
  ctx.drawImage(album, (canvas.width - size) / 2, (canvas.height - size) / 2, size, size);
};

/**
 * Grow the play card into the select screen, or shrink the select screen back into it.
 * @param {HTMLElement} select - the select screen, laid out
 * @param {boolean} isOpening
 */
export const morphPlayCard = (select, isOpening) => {
  select.getAnimations({ subtree: true }).forEach((animation) => {
    if (animation.id == "morph") animation.cancel();
  });
  const box = document.getElementById("playCard").getBoundingClientRect();
  if (!box.width || reducedMotion.matches) return;
  const options = {
    id: "morph",
    duration: isOpening ? OPEN_MS : CLOSE_MS,
    easing: EASING,
    fill: isOpening ? "none" : "forwards",
  };
  const play = (element, card, screen) => element.animate(isOpening ? [card, screen] : [screen, card], options);

  const { innerWidth: width, innerHeight: height } = window;
  const inset = [box.top, width - box.right, height - box.bottom, box.left].map((n) => `${n}px`).join(" ");
  play(select, { clipPath: `inset(${inset} round 2vh)` }, { clipPath: "inset(0 round 0)" });
  select.animate({ opacity: isOpening ? [1, 1] : [1, 1, 0] }, { ...options, easing: "linear" });

  const move = (id, cardId) => {
    const element = document.getElementById(id);
    const to = element.getBoundingClientRect();
    const from = document.getElementById(cardId).getBoundingClientRect();
    if (!to.width || !from.width) return;
    const scale = from.height / to.height;
    play(
      element,
      {
        transformOrigin: "0 0",
        transform: `translate(${from.left - to.left}px, ${from.top - to.top}px) scale(${scale})`,
      },
      { transformOrigin: "0 0", transform: "none" },
    );
  };
  move("selectAlbumContainer", "playCardAlbum");
  move("selectContainerTitleLeft", "playCardSong");

  select.querySelectorAll("[data-morph-fade]").forEach((e) => {
    e.animate({ opacity: isOpening ? [0, 0, 1] : [1, 0, 0] }, { ...options, easing: "linear" });
  });
};
