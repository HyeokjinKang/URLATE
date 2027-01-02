/**
 * screenMotion.js
 * Moves the parts of a screen in from the screen edge they belong to, and back out by the same edge.
 */

const DISTANCE = 10; // vh
const LEAVE = { duration: 160, easing: "cubic-bezier(0.5, 0, 0.9, 0.4)", fill: "both" };
const ENTER = { duration: 420, easing: "cubic-bezier(0.22, 1, 0.36, 1)", fill: "backwards" };
const ENTER_DELAY = 140;
const STAGGER = 24;
const MAX_STAGGERED = 14;

const EDGES = {
  top: `0 ${-DISTANCE}vh`,
  bottom: `0 ${DISTANCE}vh`,
  left: `${-DISTANCE}vh 0`,
  right: `${DISTANCE}vh 0`,
  none: "0 0",
};

const CLOSE_BUTTON = { parts: ":scope > .closeButton", edge: "top" };
const SYNC_SCREEN = [
  CLOSE_BUTTON,
  { parts: ":scope > .overlayTitle", edge: "top" },
  { parts: ".syncLayout > *", edge: "bottom" },
];

const SCREENS = {
  menuContainer: [
    { parts: "#header", edge: "top", isOutside: true },
    { parts: "#playCard", edge: "left", isMorphed: true },
    { parts: "#menuSide > *", edge: "right" },
    { parts: "#footer", edge: "bottom", isOutside: true },
  ],
  selectContainer: [
    { parts: "#selectContainerTopLeft, #selectShortcuts", edge: "top" },
    { parts: "#selectContainerTitleLeft, #selectAlbumContainer", edge: "left", isMorphed: true },
    { parts: "#starContainer", edge: "none" },
    { parts: "#selectContainerTitleRight, #selectContainerAlbumRight, #selectContainerInfo", edge: "bottom" },
    { parts: "#selectContainerRightTitles, #selectSongContainer > *", edge: "right" },
  ],
  selectRankContainer: [{ parts: "#selectRankInnerContainer", edge: "left" }],
  optionContainer: [
    CLOSE_BUTTON,
    { parts: "#optionHeading", edge: "top" },
    { parts: "#optionSelectorContainer > *", edge: "left" },
    { parts: ".optionShow > *", edge: "bottom" },
  ],
  offsetContainer: SYNC_SCREEN,
  visualSyncContainer: SYNC_SCREEN,
  advancedContainer: [
    CLOSE_BUTTON,
    { parts: "#rankTitle", edge: "top" },
    { parts: "#rankTable thead tr", edge: "bottom" },
    { parts: "#rankTableBody tr", edge: "bottom", isLoaded: true },
  ],
  profileContainer: [
    CLOSE_BUTTON,
    { parts: "#profileDescription", edge: "top" },
    { parts: "#profileNameContainer", edge: "top", isLoaded: true },
    { parts: ".profileContents", edge: "bottom", isLoaded: true },
  ],
  infoContainer: [CLOSE_BUTTON, { parts: ":scope > :not(.closeButton, .containers, br)", edge: "bottom" }],
  infoProfileContainer: [
    CLOSE_BUTTON,
    { parts: "#infoProfileLeft", edge: "left", isLoaded: true },
    { parts: "#infoProfileTop, #infoProfileBottom", edge: "bottom", isLoaded: true },
  ],
  aboutContainer: [CLOSE_BUTTON, { parts: "#infoInnerContainer > *", edge: "bottom" }],
};

const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
const moves = new Map();
const visits = new Map();

const isOnScreen = (element) => {
  const { width, height, top, bottom } = element.getBoundingClientRect();
  return width > 0 && height > 0 && top < window.innerHeight && bottom > 0;
};

const partsOf = (screen, { parts, edge, isOutside }) =>
  [...(isOutside ? document : document.getElementById(screen)).querySelectorAll(parts)]
    .filter((element) => moves.has(element) || isOnScreen(element))
    .map((element, i) => ({ element, edge, order: Math.min(i, MAX_STAGGERED) }));

const readPose = (element) => {
  const { opacity, translate } = getComputedStyle(element);
  return { opacity, translate };
};

const hiddenPose = (edge) => ({ opacity: 0, translate: EDGES[edge] });

const play = (element, keyframes, options) => {
  moves.get(element)?.cancel();
  const animation = element.animate(keyframes, options);
  moves.set(element, animation);
  return animation;
};

const moveOut = (parts) => {
  const poses = parts.map(({ element }) => readPose(element));
  parts.forEach(({ element, edge }, i) => play(element, [poses[i], hiddenPose(edge)], LEAVE));
};

const moveIn = (parts, delay) => {
  const poses = parts.map(({ element, edge }) => (moves.has(element) ? readPose(element) : hiddenPose(edge)));
  parts.forEach(({ element, order }, i) => {
    const animation = play(element, [{ ...poses[i], offset: 0 }], { ...ENTER, delay: delay + STAGGER * order });
    animation.onfinish = () => moves.delete(element);
  });
};

const hold = (parts) => {
  parts.forEach(({ element, edge }) => {
    play(element, [hiddenPose(edge), hiddenPose(edge)], { duration: 0, fill: "both" });
  });
};

const visit = (screen) => {
  const count = (visits.get(screen) ?? 0) + 1;
  visits.set(screen, count);
  return () => visits.get(screen) == count;
};

const groupsOf = (screen, other) =>
  SCREENS[screen].filter(({ isMorphed }) => !(isMorphed && SCREENS[other]?.some((group) => group.isMorphed)));

/**
 * Move the parts of a screen out.
 * @param {string} screen - id of its container
 * @param {string} [next] - id of the screen that replaces it
 */
export const leaveScreen = (screen, next) => {
  if (reducedMotion.matches) return;
  visit(screen);
  moveOut(groupsOf(screen, next).flatMap((group) => partsOf(screen, group)));
};

/**
 * Move the parts of a screen in. Its container has to be displayed already.
 * @param {string} screen - id of its container
 * @param {string} [previous] - id of the screen it replaces
 * @param {Promise} [loaded] - settles once the parts marked `isLoaded` are filled
 */
export const enterScreen = async (screen, previous, loaded) => {
  if (reducedMotion.matches) return;
  const isCurrent = visit(screen);
  const groups = groupsOf(screen, previous);
  const late = loaded ? groups.filter(({ isLoaded }) => isLoaded) : [];
  const delay = previous ? ENTER_DELAY : 0;
  const startTime = performance.now();
  hold(late.flatMap((group) => partsOf(screen, group)));
  moveIn(
    groups.filter((group) => !late.includes(group)).flatMap((group) => partsOf(screen, group)),
    delay,
  );
  if (!late.length) return;
  await loaded;
  if (!isCurrent()) return;
  moveIn(
    late.flatMap((group) => partsOf(screen, group)),
    Math.max(0, startTime + delay - performance.now()),
  );
};

/** Move in only the parts of a screen that come from below. */
export const enterBody = (screen) => {
  if (reducedMotion.matches) return;
  const body = SCREENS[screen].filter(({ edge }) => edge == "bottom");
  moveIn(
    body.flatMap((group) => partsOf(screen, group)),
    0,
  );
};
