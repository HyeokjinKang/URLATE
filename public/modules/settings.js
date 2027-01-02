/**
 * settings.js
 * Settings saving and the master volume control shared by the game, player and editor pages.
 */
/* global api */
import { tellError } from "./dialog.js";

const OVERLAY_TIMEOUT_MS = 1500;
const SAVE_DELAY_MS = 1000;
const VOLUME_STEP = 0.05;

/**
 * Save the settings, alerting the user when it fails.
 * @param {object} settings
 * @returns {Promise<boolean>} false when the server could not be reached
 */
export const saveSettings = (settings) =>
  fetch(`${api}/settings`, {
    method: "PUT",
    credentials: "include",
    body: JSON.stringify({ settings }),
    headers: {
      "Content-Type": "application/json",
    },
  })
    .then((res) => res.json())
    .then((data) => {
      if (data.result != "success") tellError(data.error);
      return true;
    })
    .catch(async (error) => {
      console.error(`Error occurred.\n${error}`);
      await tellError(error);
      return false;
    });

/**
 * Show a volume on a slider and its label.
 * @param {HTMLInputElement} slider
 * @param {HTMLElement} label
 * @param {number} volume - from 0 to 1
 */
export const renderVolume = (slider, label, volume) => {
  slider.value = Math.round(volume * 100);
  label.textContent = `${slider.value}%`;
  slider.style.setProperty("--fill", `${slider.value}%`);
};

/**
 * Control the master volume and the overlay that shows it.
 * @param {object} options
 * @param {() => object} options.getSettings
 * @param {() => void} options.render - called after the volume changes
 * @param {string} [options.keepOpen] - selector the overlay stays open for
 * @param {() => void} [options.onSaveFailed]
 */
export const createVolumeControl = ({ getSettings, render, keepOpen = ":hover", onSaveFailed }) => {
  const overlay = document.getElementById("volumeOverlay");
  let isHeld = false;
  let closeTimeout;
  let saveTimeout;

  const closeLater = () => {
    clearTimeout(closeTimeout);
    closeTimeout = setTimeout(() => {
      if (!isHeld && !overlay.matches(keepOpen)) overlay.classList.remove("overlayOpen");
    }, OVERLAY_TIMEOUT_MS);
  };

  const set = (volume) => {
    getSettings().sound.volume.master = volume;
    render();
    closeLater();
  };

  const saveNow = async () => {
    saveTimeout = null;
    if (!(await saveSettings(getSettings()))) onSaveFailed?.();
  };

  const save = () => {
    clearTimeout(saveTimeout);
    saveTimeout = setTimeout(saveNow, SAVE_DELAY_MS);
  };

  const flush = async () => {
    if (!saveTimeout) return;
    clearTimeout(saveTimeout);
    await saveNow();
  };

  const step = (isUp) => {
    const volume = getSettings().sound.volume.master + (isUp ? VOLUME_STEP : -VOLUME_STEP);
    set(Math.min(1, Math.max(0, Math.round(volume * 100) / 100)));
    overlay.classList.add("overlayOpen");
    save();
  };

  overlay.addEventListener("pointerdown", () => {
    isHeld = true;
  });
  overlay.addEventListener("mouseleave", closeLater);
  window.addEventListener("pointerup", () => {
    if (!isHeld) return;
    isHeld = false;
    closeLater();
  });

  return { set, step, save, flush };
};
