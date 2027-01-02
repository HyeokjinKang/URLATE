/**
 * shell.js
 * Holds the song select, play, editor and test play screens in frames and switches between them without a page load.
 */
/* global iziToast, resolveShell */
import { isDialogOpen } from "../modules/dialog.js";

const FRAME_PATH = "/frame";
const ADDRESSES = { game: "/game?initialize=1", play: "/play", editor: "/editor", test: "/test" };
const READY_TIMEOUT_MS = 5000;
const IMAGE_INITIATORS = ["img", "css"];
const IMAGE_URL = /\.(webp|png|jpe?g|svg)(\?|$)/;
const FADE_MS = 400; // Must match the .screen transition in shell.css.

let active = null;
let next = null;
let transition = 0;
const screens = new Set();
const images = new Map();
const keptStates = new Map();

const hooksOf = (screen) => screen.frame.contentWindow?.screenHooks ?? {};

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const copy = (state) => (state ? JSON.parse(JSON.stringify(state)) : null);

/* ---- Frames ------------------------------------------------------------- */

const frameLocation = ({ address, frame }) => {
  try {
    return frame.contentWindow.location.href;
  } catch {
    return new URL(address, window.location.href).href;
  }
};

const frameLoaded = (screen) => {
  const href = frameLocation(screen);
  if (!new URL(href).pathname.startsWith(`${FRAME_PATH}/`)) {
    window.location.href = href;
    return;
  }
  if (screen == active) document.title = screen.frame.contentDocument.title;
  if (!screen.frame.contentWindow.screenHooks) screen.markReady();
};

const track = (name, address, frame, state) => {
  const screen = { name, address, frame, state: copy(state) };
  screen.ready = new Promise((resolve) => {
    screen.markReady = resolve;
  });
  screens.add(screen);
  return screen;
};

const create = (name, address, state) => {
  const frame = document.createElement("iframe");
  frame.className = "screen preparing";
  frame.src = FRAME_PATH + address;
  const screen = track(name, address, frame, state);
  frame.addEventListener("load", () => frameLoaded(screen));
  document.getElementById("screens").append(frame);
  return screen;
};

const loadedImages = (frame) => {
  try {
    return frame.contentWindow.performance
      .getEntriesByType("resource")
      .filter(({ name, initiatorType }) => IMAGE_INITIATORS.includes(initiatorType) && IMAGE_URL.test(name))
      .map(({ name }) => name);
  } catch {
    return [];
  }
};

/** Chrome decodes an image again for each new frame unless a live page still holds it. */
const holdImages = (frame) => {
  for (const url of loadedImages(frame)) {
    if (images.has(url)) continue;
    const image = new Image();
    image.src = url;
    images.set(url, image);
  }
};

/** Image that frames can draw without decoding it again. */
const sharedImage = async (url) => {
  if (!images.has(url)) {
    const image = new Image();
    image.src = url;
    images.set(url, image);
  }
  const image = images.get(url);
  await image.decode();
  return image;
};

const remove = (screen) => {
  screens.delete(screen);
  holdImages(screen.frame);
  screen.frame.remove();
};

/* ---- Transitions -------------------------------------------------------- */

const close = (screen) => {
  screen.frame.inert = true;
  const { state = null, requests = [] } = hooksOf(screen).hide?.() ?? {};
  const settled = Promise.allSettled(requests);
  const faded = wait(FADE_MS).then(() => screen.frame.classList.add("closing"));
  Promise.all([settled, faded]).then(() => remove(screen));
  return { state: copy(state), settled };
};

const reveal = (screen) => {
  const { state, settled } = close(active);
  active = screen;
  document.title = screen.frame.contentDocument.title;
  history.replaceState(null, "", screen.address);
  screen.frame.classList.remove("preparing");
  if (!isDialogOpen()) screen.frame.contentWindow.focus();
  hooksOf(screen).show?.(state, settled);
};

const cancelNext = () => {
  if (next) remove(next);
  next = null;
};

const prepare = (name, state, query = "") => {
  const address = ADDRESSES[name] + query;
  if (next?.address == address) return;
  cancelNext();
  next = create(name, address, state);
};

const open = async (name, state, query) => {
  const id = ++transition;
  if (name == "game" && active.name == "game") {
    cancelNext();
    hooksOf(active).show?.(null, Promise.resolve());
    return;
  }
  prepare(name, state, query);
  const screen = next;
  await Promise.race([screen.ready, wait(READY_TIMEOUT_MS)]);
  if (id != transition || next != screen) return;
  next = null;
  reveal(screen);
};

/* ---- Window ------------------------------------------------------------- */

const screenOf = (frameWindow) => [...screens].find(({ frame }) => frame.contentWindow == frameWindow);

const first = track(
  document.body.dataset.screen,
  window.location.pathname + window.location.search,
  document.querySelector(".screen"),
  null,
);
active = first;
first.frame.addEventListener("load", () => {
  frameLoaded(first);
  if (active == first && !isDialogOpen()) first.frame.contentWindow.focus();
});

window.addEventListener("focus", () => {
  if (!isDialogOpen()) active.frame.contentWindow.focus();
});

history.pushState(null, "");
window.addEventListener("popstate", () => {
  if (hooksOf(active).back?.()) history.pushState(null, "", active.address);
  else history.back();
});

resolveShell({
  iziToast,
  socket: import("../modules/socket.js").then(({ socket }) => socket).catch(() => null),
  ready: (frameWindow) => screenOf(frameWindow)?.markReady(),
  state: (frameWindow) => screenOf(frameWindow)?.state ?? null,
  keep: (frameWindow, state) => keptStates.set(screenOf(frameWindow)?.name, JSON.stringify(state)),
  kept: (frameWindow) => keptStates.get(screenOf(frameWindow)?.name) ?? null,
  image: sharedImage,
  prepare,
  cancel: cancelNext,
  open,
});
