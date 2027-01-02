/**
 * keyNav.js
 * Moves between the buttons of a screen with the arrow keys.
 */

const DISTANCES = {
  ArrowUp: (from, to) => from.top - to.bottom,
  ArrowDown: (from, to) => to.top - from.bottom,
  ArrowLeft: (from, to) => from.left - to.right,
  ArrowRight: (from, to) => to.left - from.right,
};
const OFF_AXIS_WEIGHT = 2;

const isShown = (element) => element.checkVisibility({ visibilityProperty: true });

const nearest = (items, from, key) => {
  const box = from.getBoundingClientRect();
  const isVertical = key == "ArrowUp" || key == "ArrowDown";
  let best = null;
  let bestDistance = Infinity;
  for (const item of items) {
    const other = item.getBoundingClientRect();
    const ahead = DISTANCES[key](box, other);
    const aside = isVertical
      ? Math.max(0, other.left - box.right, box.left - other.right)
      : Math.max(0, other.top - box.bottom, box.top - other.bottom);
    const distance = ahead + aside * OFF_AXIS_WEIGHT;
    const isReachable = ahead >= 0 && (isVertical || aside == 0);
    if (item == from || !isReachable || distance >= bestDistance) continue;
    best = item;
    bestDistance = distance;
  }
  return best;
};

/**
 * Create the arrow key movement of a page. The item it is on has the focus of the page.
 * @param {object} options
 * @param {() => Element[]} options.getItems Items of the current screen, the main one first.
 * @param {() => void} options.onMove
 */
export const createKeyNav = ({ getItems, onMove }) => {
  const shownItems = () => getItems().filter(isShown);

  const focus = (item) => {
    item.focus();
    if (document.activeElement != item) {
      item.tabIndex = -1;
      item.focus();
    }
    item.scrollIntoView({ block: "nearest" });
    onMove();
  };

  document.addEventListener("pointermove", ({ target, movementX, movementY }) => {
    const { activeElement } = document;
    if ((!movementX && !movementY) || !activeElement.matches(":focus-visible")) return;
    const item = getItems().find((element) => element.contains(target));
    if (item && item != activeElement && getItems().includes(activeElement)) activeElement.blur();
  });

  return {
    /**
     * Move with an arrow key.
     * @param {string} key
     * @returns {boolean} Whether the key was an arrow key.
     */
    move: (key) => {
      if (!(key in DISTANCES)) return false;
      const items = shownItems();
      const from = items.find((item) => item == document.activeElement);
      const target = from ? nearest(items, from, key) : items[0];
      if (target) focus(target);
      return true;
    },

    /**
     * Move by a number of items in their order.
     * @param {number} count
     */
    step: (count) => {
      const items = shownItems();
      const from = items.indexOf(document.activeElement);
      const target = items[from == -1 ? 0 : from + count];
      if (target) focus(target);
    },

    /**
     * Press the focused item.
     * @param {boolean} [hasDefault] Whether to press the first item when none has the focus.
     */
    press: (hasDefault = true) => {
      const items = shownItems();
      const focused = items.find((item) => item == document.activeElement);
      (focused ?? (hasDefault ? items[0] : null))?.click();
    },
  };
};
