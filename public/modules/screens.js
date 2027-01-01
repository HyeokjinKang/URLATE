/**
 * screens.js
 * Frame side of the shell (js/shell.js) that switches between screens.
 */

const FRAME_PATH = "/frame";

/** The shell holding this page in a frame, or null for a page that stands alone. */
export const shellPage = window.parent == window ? null : window.parent.shellPage;

const { pathname, search } = window.location;
if (!shellPage && pathname.startsWith(`${FRAME_PATH}/`)) {
  window.location.replace(pathname.slice(FRAME_PATH.length) + search);
}

/**
 * Register what the shell calls on this screen.
 * @param {object} hooks
 * @param {(state: object | null, settled: Promise<unknown>) => void} [hooks.show] - `state` comes
 *   from the screen that closed; `settled` resolves once that screen has finished its requests
 * @param {() => { state?: object, requests?: Promise<unknown>[] } | void} [hooks.hide]
 * @param {() => boolean} [hooks.back] - returns false to let the browser go back
 */
export const registerScreen = (hooks) => {
  window.screenHooks = hooks;
};

/** Whether the shell is loading this screen out of sight. */
export const isPreparing = () => Boolean(window.frameElement?.classList.contains("preparing"));

/** Tell the shell this screen can be shown. */
export const screenReady = () => shellPage?.then((shell) => shell.ready(window));

/** State the previous screen handed over, or null. */
export const screenState = async () => (await shellPage)?.state(window) ?? null;

/** Leave state with the shell for the next time this screen is loaded. */
export const keepState = (state) => shellPage?.then((shell) => shell.keep(window, state));

/** State this screen left with the shell, or null. */
export const keptState = async () => JSON.parse((await shellPage)?.kept(window) ?? null);

/** Image to draw on a canvas, decoded once however often this screen is loaded. */
export const sharedImage = async (url) => (await shellPage).image(url);

/** Load a screen out of sight. */
export const prepareScreen = (name, state, query) => shellPage?.then((shell) => shell.prepare(name, state, query));

/** Drop the screen loaded out of sight. */
export const cancelScreen = () => shellPage?.then((shell) => shell.cancel());

/** Show a screen, loading it first if needed. */
export const openScreen = (name, state, query) => shellPage?.then((shell) => shell.open(name, state, query));

/** Leave for a page outside the shell. */
export const leaveTo = (href) => {
  window.top.location.href = href;
};
