/**
 * dialog.js
 * In-game dialogs in place of the ones of the browser.
 */

const FADE_MS = 250; // Must match the .dialog transition in dialog.css.
const COLUMN_ROWS = 8;
const CHOICE_STEPS = { ArrowUp: -1, ArrowDown: 1, ArrowLeft: -COLUMN_ROWS, ArrowRight: COLUMN_ROWS };
const BUTTON_STEPS = { ArrowUp: -1, ArrowDown: 1, ArrowLeft: -1, ArrowRight: 1 };
const MOUSE_EVENTS = ["pointerdown", "mousedown", "click", "dblclick", "contextmenu"];

const waiting = [];
let playSound = () => {};

/**
 * Set how the dialogs of a page play menu sounds.
 * @param {(cue: string) => void} play
 */
export const setDialogSound = (play) => {
  playSound = play;
};

/** @returns {boolean} */
export const isDialogOpen = () => waiting.length > 0;

const createText = (className, text) => {
  const element = document.createElement("p");
  element.className = className;
  element.textContent = text;
  return element;
};

const createButton = (label) => {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "dialogButton";
  button.textContent = label;
  return button;
};

const createChoice = (label) => {
  const choice = document.createElement("div");
  choice.className = "dialogChoice";
  choice.setAttribute("role", "option");
  const text = document.createElement("span");
  text.textContent = label;
  choice.append(text);
  return choice;
};

const showNext = () => {
  if (!waiting.length) return;
  const { title, message, buttons, choices, chosen, isRequired, resolve } = waiting[0];
  let choice = chosen;

  const dialog = document.createElement("dialog");
  const buttonRow = document.createElement("div");
  const choiceList = document.createElement("div");
  const buttonElements = buttons.map(createButton);
  const choiceElements = choices.map(createChoice);
  dialog.className = "dialog";
  dialog.tabIndex = -1;
  if (title) dialog.append(createText("dialogTitle", title));
  if (message) dialog.append(createText("dialogMessage", message));
  dialog.setAttribute("aria-label", title || message);
  if (choices.length) {
    choiceList.className = "dialogChoices";
    choiceList.setAttribute("role", "listbox");
    choiceList.style.setProperty("--rows", Math.min(choices.length, COLUMN_ROWS));
    choiceList.append(...choiceElements);
    dialog.append(choiceList);
  }
  buttonRow.className = "dialogButtons";
  buttonRow.append(...buttonElements);
  dialog.append(buttonRow);

  const choose = (index) => {
    choice = index;
    choiceElements.forEach((element, i) => {
      element.setAttribute("aria-selected", i == index);
    });
    choiceElements[index]?.scrollIntoView({ block: "nearest", inline: "nearest" });
  };

  const finish = (button) => {
    window.removeEventListener("keydown", keyPressed, true);
    window.removeEventListener("wheel", stop, true);
    playSound(button == 0 ? "select" : "back");
    dialog.close();
    setTimeout(() => dialog.remove(), FADE_MS);
    waiting.shift();
    resolve({ button, choice });
    showNext();
  };

  const dismiss = () => {
    if (!isRequired) finish(null);
  };

  const step = (key) => {
    const elements = choices.length ? choiceElements : buttonElements;
    const current = choices.length ? choice : buttonElements.indexOf(document.activeElement);
    const target = current == -1 ? 0 : current + (choices.length ? CHOICE_STEPS : BUTTON_STEPS)[key];
    if (target == current || !elements[target]) return;
    playSound("move");
    if (choices.length) choose(target);
    else elements[target].focus();
  };

  const stop = (event) => event.stopImmediatePropagation();

  const keyPressed = (event) => {
    event.stopImmediatePropagation();
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    if (event.key in BUTTON_STEPS) {
      event.preventDefault();
      step(event.key);
    } else if (event.key == "Enter") {
      event.preventDefault();
      if (!event.repeat) finish(Math.max(0, buttonElements.indexOf(document.activeElement)));
    } else if (event.key == "Escape") {
      event.preventDefault();
      if (!event.repeat) dismiss();
    }
  };

  buttonElements.forEach((element, i) => {
    element.addEventListener("click", () => finish(i));
    element.addEventListener("pointerenter", () => playSound("hover"));
  });
  choiceElements.forEach((element, i) => {
    element.addEventListener("click", () => {
      if (i != choice) playSound("move");
      choose(i);
    });
  });
  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    dismiss();
  });
  dialog.addEventListener("click", (event) => {
    const { left, right, top, bottom } = dialog.getBoundingClientRect();
    const { clientX: x, clientY: y } = event;
    if (event.target == dialog && (x < left || x > right || y < top || y > bottom)) dismiss();
  });
  MOUSE_EVENTS.forEach((type) => dialog.addEventListener(type, (event) => event.stopPropagation()));
  window.addEventListener("keydown", keyPressed, true);
  window.addEventListener("wheel", stop, true);

  if (document.pointerLockElement) document.exitPointerLock();
  document.body.append(dialog);
  dialog.showModal();
  dialog.focus();
  choose(choice);
};

/**
 * Ask the user to press one of the buttons. Dialogs asked for while another is open follow it.
 * @param {object} options
 * @param {string} [options.title]
 * @param {string} [options.message]
 * @param {string[]} options.buttons Enter presses the first one.
 * @param {string[]} [options.choices] Rows to choose one from.
 * @param {number} [options.chosen] Index of the row chosen at first.
 * @param {boolean} [options.isRequired] Whether it stays open until a button is pressed.
 * @returns {Promise<{ button: number | null, choice: number }>} button is null when the dialog was closed.
 */
export const ask = ({ title = "", message = "", buttons, choices = [], chosen = -1, isRequired = false }) => {
  if (window.frameElement?.inert) return Promise.resolve({ button: null, choice: chosen });
  const same = waiting.find((entry) => entry.title == title && entry.message == message);
  if (same) return same.promise;
  const entry = { title, message: String(message), buttons, choices, chosen, isRequired };
  entry.promise = new Promise((resolve) => {
    entry.resolve = resolve;
  });
  waiting.push(entry);
  if (waiting.length == 1) showNext();
  return entry.promise;
};

/**
 * Tell the user something.
 * @param {{ title?: string, message?: string }} options
 * @returns {Promise<void>} Settled once the user has closed it.
 */
export const tell = (options) => ask({ ...options, buttons: ["OK"] }).then(() => {});

/**
 * Tell the user about an error.
 * @param {unknown} error
 * @returns {Promise<void>} Settled once the user has closed it.
 */
export const tellError = (error) => tell({ title: "Error occurred.", message: String(error) });
