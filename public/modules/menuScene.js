/**
 * menuScene.js
 * Moving parts of the main menu: bullets in the background, the play card and its opening.
 */

const COLORS = ["#09b8f5", "#fed705", "#30d99b"];
const BULLET_OPACITY = 0.3;
const BULLET_INTERVAL_MS = 400;
const BULLET_RATIO = 1 / 90;
const CROSS_MS = [5000, 9000];
const MAX_ANGLE = Math.PI / 10;
const BURST_COUNT = 8;
const BURST_MS = 500;
const TILT_DEG = 5;
const TILT_FOLLOW_MS = 90;
const MAX_STEP_MS = 50;
const BACKDROP_WIDTH = 160;
const OPEN_MS = 550;
const CLOSE_MS = 400;
const EASING = "cubic-bezier(0.22, 1, 0.36, 1)";

const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
const random = (min, max) => min + Math.random() * (max - min);

const distanceToSegment = (px, py, a, b) => {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const length = dx * dx + dy * dy;
  const t = length ? Math.min(1, Math.max(0, ((px - a.x) * dx + (py - a.y) * dy) / length)) : 0;
  return Math.hypot(px - a.x - dx * t, py - a.y - dy * t);
};

/**
 * Animate the main menu.
 * @param {HTMLElement} menu
 * @param {() => boolean} isActive - whether the menu is the screen being shown
 */
export const createMenuScene = (menu, isActive) => {
  const canvas = menu.querySelector("#menuBullets");
  const ctx = canvas.getContext("2d");
  const card = menu.querySelector("#playCardInner");
  const tilt = { x: 0, y: 0 };
  const target = { x: 0, y: 0 };
  let bullets = [];
  let bursts = [];
  let pointer = null;
  let lastPointer = null;
  let frame = null;
  let lastTime = 0;
  let nextBullet = 0;

  const resize = () => {
    const ratio = Math.min(window.devicePixelRatio, 2);
    canvas.width = Math.round(window.innerWidth * ratio);
    canvas.height = Math.round(window.innerHeight * ratio);
  };

  const addBullet = (progress = 0) => {
    const { innerWidth: width, innerHeight: height } = window;
    const radius = width * BULLET_RATIO * random(0.5, 1);
    const isLeft = Math.random() < 0.5;
    const angle = random(-MAX_ANGLE, MAX_ANGLE) + (isLeft ? 0 : Math.PI);
    const speed = (width / random(...CROSS_MS)) * (radius / (width * BULLET_RATIO) + 0.3);
    const vx = Math.cos(angle) * speed;
    const vy = Math.sin(angle) * speed;
    const time = (progress * width) / speed;
    bullets.push({
      x: (isLeft ? -radius * 2 : width + radius * 2) + vx * time,
      y: random(0, height) + vy * time,
      vx,
      vy,
      angle,
      radius,
      color: COLORS[Math.floor(Math.random() * COLORS.length)],
    });
  };

  const burst = ({ x, y, radius, color }, time) => {
    for (let i = 0; i < BURST_COUNT; i++) {
      const angle = Math.random() * Math.PI * 2;
      const distance = radius * random(2, 5);
      bursts.push({
        x,
        y,
        dx: Math.cos(angle) * distance,
        dy: Math.sin(angle) * distance,
        radius: radius * random(0.2, 0.5),
        color,
        start: time,
      });
    }
  };

  const drawBullets = (time, elapsed) => {
    const { innerWidth: width, innerHeight: height } = window;
    const ratio = canvas.width / width;
    if (time >= nextBullet) {
      addBullet();
      nextBullet = time + BULLET_INTERVAL_MS;
    }

    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.globalAlpha = BULLET_OPACITY;
    bullets = bullets.filter((bullet) => {
      bullet.x += bullet.vx * elapsed;
      bullet.y += bullet.vy * elapsed;
      const { x, y, angle, radius } = bullet;
      if (pointer && distanceToSegment(x, y, lastPointer ?? pointer, pointer) < radius * 1.5) {
        burst(bullet, time);
        return false;
      }
      const cos = Math.cos(angle) * ratio;
      const sin = Math.sin(angle) * ratio;
      ctx.setTransform(cos, sin, -sin, cos, x * ratio, y * ratio);
      ctx.fillStyle = bullet.color;
      ctx.beginPath();
      ctx.arc(0, 0, radius, 0.5 * Math.PI, 1.5 * Math.PI);
      ctx.lineTo(radius * 2, 0);
      ctx.fill();
      const margin = radius * 3;
      return x > -margin && x < width + margin && y > -margin && y < height + margin;
    });
    lastPointer = pointer;

    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    bursts = bursts.filter(({ x, y, dx, dy, radius, color, start }) => {
      const p = (time - start) / BURST_MS;
      if (p >= 1) return false;
      const eased = 1 - (1 - p) ** 3;
      ctx.globalAlpha = 1 - p;
      ctx.fillStyle = color;
      ctx.beginPath();
      ctx.arc(x + dx * eased, y + dy * eased, radius, 0, Math.PI * 2);
      ctx.fill();
      return true;
    });
    ctx.globalAlpha = 1;
  };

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
    drawBullets(time, elapsed);
    tiltCard(elapsed);
    frame = requestAnimationFrame(loop);
  };

  window.addEventListener("resize", resize);
  document.addEventListener("pointermove", ({ clientX, clientY, pointerType }) => {
    if (frame == null || pointerType == "touch") return;
    pointer = { x: clientX, y: clientY };
    const rect = card.parentElement.getBoundingClientRect();
    const clamp = (value) => Math.min(1, Math.max(-1, value));
    target.x = clamp(((clientX - rect.left) / rect.width) * 2 - 1);
    target.y = clamp(((clientY - rect.top) / rect.height) * 2 - 1);
  });
  document.documentElement.addEventListener("pointerleave", () => {
    pointer = null;
    target.x = 0;
    target.y = 0;
  });
  resize();

  return {
    start() {
      if (frame != null || reducedMotion.matches) return;
      pointer = null;
      lastPointer = null;
      if (!bullets.length) for (let i = 0; i < 12; i++) addBullet(Math.random());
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
