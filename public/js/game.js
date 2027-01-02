/* global Howler, Howl, Pace, iziToast, url, cdn, api, lang, confirmExit, pressAnywhere, notAvailable, tutorialSkipText, cancelText, medalDesc, alias, nothingHere, rating, aliasSelect, pictureMessage, imageError, toastTitles */
const langDetailSelector = document.getElementById("langDetailSelector");
const canvasResSelector = document.getElementById("canvasResSelector");
const albumResSelector = document.getElementById("albumResSelector");
const soundResSelector = document.getElementById("soundResSelector");
const comboSelector = document.getElementById("comboSelector");
const skinSelector = document.getElementById("skinSelector");
const hitSoundSelector = document.getElementById("hitSoundSelector");
const volumeSongValue = document.getElementById("volumeSongValue");
const volumeHitValue = document.getElementById("volumeHitValue");
const volumeEftValue = document.getElementById("volumeEftValue");
const offsetButton = document.getElementById("offsetButton");
const sensitiveValue = document.getElementById("sensitiveValue");
const sensitivityScaleWarning = document.getElementById("sensitivityScaleWarning");
const rawInputCheck = document.getElementById("rawInputCheck");
const rawInputSupported = ["Windows", "macOS", "Chrome OS", "ChromeOS"].includes(navigator.userAgentData?.platform);
const inputSizeValue = document.getElementById("inputSizeValue");
const offsetButtonText = document.getElementById("offsetButtonText");
const warningContainer = document.getElementById("warningContainer");
const warningInner = document.getElementById("warningInner");
const intro1video = document.getElementById("intro1video");
const intro1container = document.getElementById("intro1container");
const intro2video = document.getElementById("intro2video");
const intro2container = document.getElementById("intro2container");
const langSelector = document.getElementById("langSelector");
const selectSongContainer = document.getElementById("selectSongContainer");
const trackModsText = document.getElementById("trackModsText");
const trackModsAuto = document.getElementById("trackModsAuto");
const selectTitle = document.getElementById("selectTitle");
const overlayLoadingContainer = document.getElementById("overlayLoadingContainer");
const loadingCircle = document.getElementById("loadingCircle");
const loadingOverlayCircle = document.getElementById("loadingOverlayCircle");
const goldMedal = document.getElementById("goldMedal");
const silverMedal = document.getElementById("silverMedal");
const checkMedal = document.getElementById("checkMedal");
const offsetCanvas = document.getElementById("offsetCanvas");
const offsetSpeedText = document.getElementById("offsetSpeedText");
const visualSyncSpeedText = document.getElementById("visualSyncSpeedText");
const profileContentsContainer = document.getElementsByClassName("profileContentsContainer")[0];
const profileImageContainer = document.getElementById("profileImageContainer");
const profileDescription = document.getElementById("profileDescription");
const profileNameContainer = document.getElementById("profileNameContainer");

const slowRate = 110 / 174;
const fastRate = 174 / 110;

import "../modules/toast.js";
import { createBackdrop } from "../modules/backdrop.js";
import { createMenuScene, morphPlayCard, paintCardBackdrop } from "../modules/menuScene.js";
import { registerScreen, isPreparing, screenReady, prepareScreen, openScreen, leaveTo } from "../modules/screens.js";
import { saveSettings, createVolumeControl } from "../modules/settings.js";
import { ask, tell, tellError, setDialogSound } from "../modules/dialog.js";
import { createKeyNav } from "../modules/keyNav.js";
import { createUiSound, pressElement } from "../modules/uiSound.js";
import { escapeHtml, safeUrl, HIT_SOUNDS, hitSoundSrc, holdTickSoundSrc } from "../modules/utils.js";

let settings = [];
let loadedVsync = true;
let offsetCtx;
let profileSong;
let display = -1;
let screenBehind = 0;
const fadeOutTimers = new Map();
let profileid;
let username = "";
let picture;
let analyser, dataArray;
let visualizerFrame = null;
let visualizerLevels = new Float32Array(0);
let visualizerBins = new Float32Array(0);
let visualizerLastTime = 0;
const canvas = document.getElementById("renderer");
const backdrop = createBackdrop(canvas);
const ctx = backdrop.ctx;
let loaded = 0;
const LOAD_STEPS = 3;
let paceLoaded = 0;
let songSelection = -1;
let menuTrack = null;
let difficultySelection = 0;
let difficulties = [1, 5, 10];
let bulletDensities = [10, 50, 100];
let noteDensities = [10, 50, 100];
let speeds = [1, 2, 3];
let bpm = 130;
let isRankOpened = false;
let skins = [];
let loading = false;
let tutorial = false;
let aliasNum;
let ownedAlias;
let banners;

let rate = 1;
let disableText = false;
let autoPlay = false;

let intro1skipped = 0;
let intro2skipped = 0;

let shiftDown = false;

let offsetRate = 1;
let offset = 0;
let offsetInput = false;
let offsetPrevInput = false;
let offsetAverage = [];

let visualSyncOffset = 0;
let visualSyncAnimId = null;

let iniMode = -1;

let tracks;
let trackRecords = [];

let themeSong;
const SONG_CACHE_MAX = 5;
const songs = new Map();
const getSong = (n) => {
  if (n < 0 || !tracks[n]) return null;
  const { fileName } = tracks[n];
  if (songs.has(fileName)) {
    const s = songs.get(fileName);
    songs.delete(fileName);
    songs.set(fileName, s);
    return s;
  }
  const howl = new Howl({
    src: [`${cdn}/tracks/preview/${fileName}.ogg`],
    format: ["ogg"],
    autoplay: false,
    loop: true,
  });
  songs.set(fileName, howl);
  if (songs.size > SONG_CACHE_MAX) {
    const oldest = songs.keys().next().value;
    songs.get(oldest).unload();
    songs.delete(oldest);
  }
  return howl;
};
let offsetSong = new Howl({
  src: [`${cdn}/tracks/offset.ogg`],
  format: ["ogg"],
  autoplay: false,
  loop: true,
});

const uiSound = createUiSound(() => settings);
setDialogSound(uiSound.play);

let songPlayTimeout;
let playTimeout;
let isHidden = isPreparing();
document.documentElement.classList.toggle("prepared", isHidden);

const SELECT_SETTLE_MS = 200;
const trackInfos = new Map();
let lastSelectTime = -Infinity;
let selectRequestTimeout;

let chartVar;
let chartLib = null;

/**
 * Load Chart.js on demand, for the profile screen's rank graph.
 *
 * Resolves with the Chart constructor; the promise is cached so repeated opens
 * reuse the one load.
 */
const loadChart = () => {
  if (chartLib) return chartLib;
  chartLib = new Promise((resolve, reject) => {
    const script = document.createElement("script");
    script.src = "/lib/chart.min.js";
    script.onload = () => resolve(window.Chart);
    script.onerror = () => {
      chartLib = null;
      reject(new Error("Failed to load chart.min.js"));
    };
    document.head.appendChild(script);
  });
  return chartLib;
};

const initialize = () => {
  const canvasRes = settings.display ? settings.display.canvasRes / 100 : 1;
  backdrop.resize(window.innerWidth * canvasRes, window.innerHeight * canvasRes);
};

const sliderFill = (slider) => {
  const ratio = (slider.value - slider.min) / (slider.max - slider.min);
  slider.style.setProperty("--fill", `${ratio * 100}%`);
};

const sliderFillAll = () => {
  document.querySelectorAll(".optionSlider").forEach(sliderFill);
};

const updateScaleWarning = () => {
  const scale = Math.round(window.devicePixelRatio * 100);
  sensitivityScaleWarning.hidden = scale == 100;
  sensitivityScaleWarning.textContent = sensitivityScaleWarning.dataset.template.replace("{scale}", scale);
};

window.addEventListener("resize", updateScaleWarning);

const updateProfilePic = (src, isExplicit) => {
  document.querySelectorAll(".profilePic").forEach((e) => {
    e.src = src;
    e.classList.toggle("blur", isExplicit);
  });
};

const settingApply = () => {
  uiSound.load();
  langDetailSelector.value = settings.general.detailLang;
  canvasResSelector.value = settings.display.canvasRes;
  albumResSelector.value = settings.display.albumRes;
  soundResSelector.value = settings.sound.res;
  hitSoundSelector.value = HIT_SOUNDS.includes(settings.sound.hitSound) ? settings.sound.hitSound : HIT_SOUNDS[0];
  comboSelector.value = settings.game.comboCount + "x";
  skinSelector.value = settings.game.skin;
  document.getElementById("wheelSelector").value = settings.input.wheelReverse;
  document.getElementById("inputSelector").value = settings.input.keys;
  renderMasterVolume();
  document.getElementById("volumeSong").value = settings.sound.volume.music * 100;
  document.getElementById("volumeHit").value = settings.sound.volume.hitSound * 100;
  document.getElementById("volumeEft").value = settings.sound.volume.effect * 100;
  document.getElementById("inputSensitive").value = settings.input.sens * 100;
  document.getElementById("inputSize").value = settings.game.size * 10;
  document.getElementById("mouseCheck").checked = settings.input.mouse;
  rawInputCheck.checked = rawInputSupported && (settings.input.rawInput ?? false);
  rawInputCheck.disabled = !rawInputSupported;
  document.getElementById("rawInputUnsupported").hidden = rawInputSupported;
  updateScaleWarning();
  document.getElementById("judgeSkin").checked = settings.game.judgeSkin;
  document.getElementById("judgePerfect").checked = settings.game.applyJudge.Perfect;
  document.getElementById("judgeGreat").checked = settings.game.applyJudge.Great;
  document.getElementById("judgeGood").checked = settings.game.applyJudge.Good;
  document.getElementById("judgeBad").checked = settings.game.applyJudge.Bad;
  document.getElementById("judgeMiss").checked = settings.game.applyJudge.Miss;
  document.getElementById("frameCheck").checked = settings.game.counter;
  document.getElementById("vsyncCheck").checked = settings.display.vsync ?? true;
  document.getElementById("ignoreCursorCheck").checked = settings.editor.denyCursor;
  document.getElementById("ignoreEditorCheck").checked = settings.editor.denySkin;
  document.getElementById("ignoreSyncCheck").checked = settings.editor.denySync ?? false;
  document.getElementById("comboAlertCheck").checked = settings.game.comboAlert;
  volumeSongValue.value = Math.round(settings.sound.volume.music * 100) + "%";
  volumeHitValue.value = Math.round(settings.sound.volume.hitSound * 100) + "%";
  volumeEftValue.value = Math.round(settings.sound.volume.effect * 100) + "%";
  offsetButton.textContent = settings.sound.offset + "ms";
  sensitiveValue.value = settings.input.sens + "x";
  inputSizeValue.value = settings.game.size + "x";
  offset = settings.sound.offset;
  if (offset != 0) {
    offsetButtonText.textContent = offset + "ms";
  }
  visualSyncOffset = settings.display.offset || 0;
  document.getElementById("syncButton").textContent = visualSyncOffset + "ms";
  sliderFillAll();
  initialize();
  profileSong = new Howl({
    src: [`${cdn}/tracks/128kbps/store.ogg`],
    format: ["ogg"],
    html5: true,
    autoplay: false,
    loop: true,
    volume: 0,
    preload: false,
  });
  themeSong = new Howl({
    src: [`${cdn}/tracks/${settings.sound.res}/urlate.ogg`],
    format: ["ogg"],
    html5: true,
    autoplay: false,
    loop: true,
    onload: () => {
      loaded++;
      if (loaded == LOAD_STEPS) {
        loaded = -1;
        gameLoaded();
      }
    },
  });
  themeSong._sounds.forEach((s) => {
    if (s._node) {
      s._node.preservesPitch = false;
    }
  });
};

const VISUALIZER_MIN_HZ = 20;
const VISUALIZER_MAX_HZ = 4186;
const VISUALIZER_FLOOR_DB = -75;
const VISUALIZER_CEIL_DB = -30;
const VISUALIZER_GAMMA = 2;
const VISUALIZER_RELEASE_MS = 120;
const VISUALIZER_HEIGHT_RATIO = 1 / 4;
const VISUALIZER_BAR_COUNT = 178;
const VISUALIZER_BAR_OPACITY = 0.1236;
const VISUALIZER_WINDOW_SEC = 2048 / 48000;
const VISUALIZER_FRAME_MS = 1000 / 30;
// requestAnimationFrame timestamps jitter around the refresh interval.
const VISUALIZER_FRAME_TOLERANCE_MS = 2;

// The analyser taps Howler.masterGain, so its input is already scaled by the volume.
const syncVisualizerRange = (volume) => {
  const offset = 20 * Math.log10(volume);
  const min = VISUALIZER_FLOOR_DB + offset;
  const max = VISUALIZER_CEIL_DB + offset;
  if (min == analyser.minDecibels) return;
  if (min < analyser.minDecibels) {
    analyser.minDecibels = min;
    analyser.maxDecibels = max;
  } else {
    analyser.maxDecibels = max;
    analyser.minDecibels = min;
  }
};

const animationLooper = (time) => {
  if (isHidden || (display != 1 && display != 6 && !backdrop.leaving)) {
    visualizerFrame = null;
    return;
  }
  if (!backdrop.animating && time - visualizerLastTime < VISUALIZER_FRAME_MS - VISUALIZER_FRAME_TOLERANCE_MS) {
    visualizerFrame = requestAnimationFrame(animationLooper);
    return;
  }
  const wWidth = canvas.width;
  const wHeight = canvas.height;
  const barCount = VISUALIZER_BAR_COUNT;
  const barMaxHeight = wHeight * VISUALIZER_HEIGHT_RATIO;
  const barWidth = wWidth / barCount;
  const barOpacity = backdrop.draw(time, barMaxHeight + barWidth);
  const decay = Math.exp(-(time - visualizerLastTime) / VISUALIZER_RELEASE_MS);
  visualizerLastTime = time;
  const volume = Howler.volume();
  if (volume > 0) {
    syncVisualizerRange(volume);
    analyser.getByteFrequencyData(dataArray);

    ctx.strokeStyle = `rgba(255, 255, 255, ${VISUALIZER_BAR_OPACITY * barOpacity})`;
    ctx.lineWidth = barWidth / 2;
    ctx.lineCap = "round";

    ctx.beginPath();
    for (let i = 0; i < barCount; i++) {
      const bin = visualizerBins[i];
      const low = Math.floor(bin);
      const value = dataArray[low] + (dataArray[low + 1] - dataArray[low]) * (bin - low);
      const level = Math.max((value / 255) ** VISUALIZER_GAMMA, visualizerLevels[i] * decay);
      visualizerLevels[i] = level;
      const barHeight = level * barMaxHeight;
      let x = barWidth * (i + 0.5);
      ctx.moveTo(x, 0);
      ctx.lineTo(x, barHeight);
      x = wWidth - x;
      ctx.moveTo(x, wHeight);
      ctx.lineTo(x, wHeight - barHeight);
    }
    ctx.stroke();
  }
  visualizerFrame = requestAnimationFrame(animationLooper);
};

const startVisualizer = () => {
  if (analyser && visualizerFrame == null) visualizerFrame = requestAnimationFrame(animationLooper);
};

const sortAsName = (a, b) => {
  if (a.name.toLowerCase() == b.name.toLowerCase()) return 0;
  return a.name.toLowerCase() > b.name.toLowerCase() ? 1 : -1;
};

const sortAsProducer = (a, b) => {
  if (a.producer.toLowerCase() == b.producer.toLowerCase()) return 0;
  return a.producer.toLowerCase() > b.producer.toLowerCase() ? 1 : -1;
};

const difficultyCache = new Map();
const sortAsDifficulty = (a, b) => {
  if (!difficultyCache.has(a.fileName)) difficultyCache.set(a.fileName, JSON.parse(a.difficulty));
  if (!difficultyCache.has(b.fileName)) difficultyCache.set(b.fileName, JSON.parse(b.difficulty));
  const da = difficultyCache.get(a.fileName)[difficultySelection];
  const db = difficultyCache.get(b.fileName)[difficultySelection];
  if (da == db) return 0;
  return da > db ? 1 : -1;
};

const trackTitle = (track) => (settings.general.detailLang == "original" ? track.originalName : track.name);

const sortAsBPM = (a, b) => {
  if (a.bpm == b.bpm) return 0;
  return a.bpm > b.bpm ? 1 : -1;
};

const tutorialSkip = async () => {
  const { button } = await ask({ title: confirmExit, buttons: [tutorialSkipText, cancelText] });
  if (button == 0) {
    document.getElementById("tutorialInformation").classList.remove("fadeInAnim");
    document.getElementById("tutorialInformation").classList.add("fadeOutAnim");
    setTimeout(() => {
      document.getElementById("tutorialInformation").classList.remove("fadeOutAnim");
      document.getElementById("tutorialInformation").style.display = "none";
    }, 500);
    fetch(`${api}/tutorial`, {
      method: "PUT",
      credentials: "include",
    })
      .then((res) => res.json())
      .then((data) => {
        if (data.result != "success") {
          tellError(data.error);
        }
      })
      .catch((error) => {
        console.error(`Error occurred.\n${error}`);
        location.reload();
      });
    tutorial -= 2;
  }
};

const warningSkip = () => {
  if (display == -1) {
    warningContainer.style.opacity = "0";
    setTimeout(() => {
      warningContainer.style.display = "none";
      intro1video.play();
    }, 500);
    display = 0;
  }
};

// Intro gate: enable "press anywhere" once both intro videos are loaded
// and the warning screen has been shown for at least 3 seconds.
const introReady = {
  video1: false,
  video2: false,
  minDelay: false,
  done: false,
};

const checkIntroReady = () => {
  if (introReady.done || !(introReady.video1 && introReady.video2 && introReady.minDelay)) return;
  introReady.done = true;
  document.getElementById("pressAnywhere").textContent = pressAnywhere;
  warningContainer.dataset.action = "warningSkip";
};

const watchIntroVideo = (video, key) => {
  // readyState >= HAVE_CURRENT_DATA means loadeddata already fired before this script ran.
  if (video.readyState >= 2) {
    introReady[key] = true;
    checkIntroReady();
  } else {
    video.addEventListener(
      "loadeddata",
      () => {
        introReady[key] = true;
        checkIntroReady();
      },
      { once: true },
    );
  }
};

watchIntroVideo(intro1video, "video1");
watchIntroVideo(intro2video, "video2");

const intro1skip = () => {
  intro1video.pause();
  if (!intro1skipped) {
    intro1skipped++;
    intro1container.style.opacity = "0";
    setTimeout(() => {
      intro1container.style.display = "none";
      intro2video.play();
    }, 500);
  }
};

intro1video.addEventListener("ended", () => {
  intro1skip();
});

const intro2skip = () => {
  intro2video.pause();
  if (!intro2skipped) {
    intro2skipped++;
    intro2container.style.opacity = "0";
    setTimeout(() => {
      intro2container.style.display = "none";
      loaded++;
      setTimeout(() => {
        if (loaded == LOAD_STEPS) {
          loaded = -1;
          gameLoaded();
        }
      }, 1000);
    }, 500);
  }
};

intro2video.addEventListener("ended", () => {
  intro2skip();
});

document.addEventListener("DOMContentLoaded", () => {
  let initialize = new URLSearchParams(window.location.search).get("initialize");
  iniMode = initialize == null ? -1 : Number(initialize);
  setTimeout(() => {
    warningInner.style.opacity = "1";
  }, 1000);
  setTimeout(() => {
    introReady.minDelay = true;
    checkIntroReady();
    document.getElementById("pressAnywhere").style.opacity = "1";
    warningInner.style.borderBottom = "0.1vh solid #555";
  }, 3000);
  if (iniMode != -1) {
    display = 0;
  } else {
    warningContainer.style.display = "flex";
    intro1container.style.display = "flex";
    intro2container.style.display = "flex";
  }

  fetch(`${api}/notices/${lang}?limit=1`)
    .then((res) => res.json())
    .then((body) => {
      const entry = Array.isArray(body.data) ? body.data[0] : null;
      if (body.result != "success" || !entry) return;
      const link = document.getElementById("noticeText");
      link.textContent = `${new Date(entry.date).toLocaleDateString()} | ${entry.title}`;
      link.href = entry.url;
      document.getElementById("noticeSlot").classList.remove("hide");
    })
    .catch((error) => {
      console.error(error);
    });

  const preferencesReady = hydrateSelectPreferences();
  const tracksRequest = fetch(`${api}/tracks`, {
    method: "GET",
    credentials: "include",
  }).then((res) => res.json());
  tracksRequest.catch(() => {});

  fetch(`${api}/user`, {
    method: "GET",
    credentials: "include",
  })
    .then((res) => res.json())
    .then(async (data) => {
      if (data.result == "success") {
        data = data.user;
        settings = JSON.parse(data.settings);
        loadedVsync = settings.display?.vsync ?? true;
        username = data.nickname;
        tutorial = data.tutorial;
        picture = data.picture;
        updateProfilePic(picture, data.explicit % 2 == 1);
        document.getElementById("name").textContent = username;
        document.getElementById("optionName").textContent = username;
        langSelector.value = lang;
        skins = JSON.parse(data.skins);
        for (let i = 0; i < skins.length; i++) {
          let option = document.createElement("option");
          option.appendChild(document.createTextNode(skins[i]));
          skinSelector.appendChild(option);
        }
        settingApply();
        await preferencesReady;
        restoreMods();
        tracksRequest
          .then((data) => {
            if (data.result == "success") {
              tracks = data.tracks;
              tracks.sort(sortAsName);
              if (!restoreSortSettings()) renderTracks();
              loadTrackRecords()
                .then(() => {
                  if (iniMode == -1) return;
                  loaded++;
                  if (loaded == LOAD_STEPS) {
                    loaded = -1;
                    gameLoaded();
                  }
                })
                .catch(async (error) => {
                  console.error(`Error occurred.\n${error}`);
                  await tellError(error);
                  location.reload();
                });
              Howler.volume(settings.sound.volume.master * settings.sound.volume.music);
              intro1video.volume = settings.sound.volume.master * settings.sound.volume.music;
              intro2video.volume = settings.sound.volume.master * settings.sound.volume.music;
            } else {
              tellError("Failed to load song list.");
              console.error("Failed to load song list.");
            }
          })
          .catch(async (error) => {
            console.error(`Error occurred.\n${error}`);
            await tellError(error);
            location.reload();
          });
      } else {
        leaveTo("/logout");
      }
    })
    .catch(async (error) => {
      console.error(`Error occurred.\n${error}`);
      await tellError(error);
      location.reload();
    });
});

const SELECT_PREFERENCE_KEYS = ["sort", "difficultySelection", "songName", "rate", "disableText", "autoPlay"];
const BOOLEAN_PREFERENCE_KEYS = ["disableText", "autoPlay"];

const preferenceValue = (key, value) => {
  if (key == "songName") return value;
  if (BOOLEAN_PREFERENCE_KEYS.includes(key)) return value == "true";
  return Number(value);
};

const hydrateSelectPreferences = async () => {
  if (SELECT_PREFERENCE_KEYS.every((key) => localStorage[key] !== undefined)) {
    return;
  }
  try {
    const res = await fetch(`${api}/selectPreferences`, {
      method: "GET",
      credentials: "include",
    });
    const data = await res.json();
    if (data.result != "success") return;
    SELECT_PREFERENCE_KEYS.forEach((key) => {
      const value = data.preferences[key];
      if (localStorage[key] === undefined && value !== undefined) {
        localStorage[key] = value;
      }
    });
  } catch (error) {
    console.error(`Failed to load select preferences.\n${error}`);
  }
};

let selectPreferenceSaveTimeout;

const sendSelectPreferences = () => {
  const preferences = {};
  SELECT_PREFERENCE_KEYS.forEach((key) => {
    if (localStorage[key] === undefined) return;
    preferences[key] = preferenceValue(key, localStorage[key]);
  });
  if (!Object.keys(preferences).length) return;
  fetch(`${api}/selectPreferences`, {
    method: "PUT",
    credentials: "include",
    keepalive: true,
    body: JSON.stringify({ preferences }),
    headers: {
      "Content-Type": "application/json",
    },
  }).catch((error) => {
    console.error(`Failed to save select preferences.\n${error}`);
  });
};

const saveSelectPreferences = (immediate) => {
  clearTimeout(selectPreferenceSaveTimeout);
  if (immediate) {
    sendSelectPreferences();
    return;
  }
  selectPreferenceSaveTimeout = setTimeout(sendSelectPreferences, 500);
};

const renderMods = () => {
  document.getElementById("trackModsRate").value = rate.toFixed(1);
  trackModsText.textContent = disableText ? "Yes" : "No";
  trackModsText.classList.toggle("enabled", disableText);
  trackModsAuto.textContent = autoPlay ? "Yes" : "No";
  trackModsAuto.classList.toggle("enabled", autoPlay);
};

const restoreMods = () => {
  const savedRate = Number(localStorage.rate);
  rate = savedRate >= 0.5 && savedRate <= 2 ? Math.round(savedRate * 10) / 10 : 1;
  disableText = localStorage.disableText == "true";
  autoPlay = localStorage.autoPlay == "true";
  renderMods();
};

const saveMods = () => {
  localStorage.rate = rate;
  localStorage.disableText = disableText;
  localStorage.autoPlay = autoPlay;
  renderMods();
  saveSelectPreferences();
};

const restoreSortSettings = () => {
  const savedDifficulty = Number(localStorage.difficultySelection ?? 0);
  if (savedDifficulty > 0 && savedDifficulty <= 2) {
    difficultySelection = savedDifficulty;
    document.getElementsByClassName("difficultySelected")[0].classList.remove("difficultySelected");
    document.getElementsByClassName("difficulty")[savedDifficulty].classList.add("difficultySelected");
  }
  const savedSort = Number(localStorage.sort ?? 0);
  if (savedSort > 0 && savedSort <= 3) {
    sortSelected(savedSort, true);
    return true;
  }
  return false;
};

const hasPattern = (track) => JSON.parse(track.difficulty)[difficultySelection] != 0;

const updateTrackItem = (n) => {
  const rank = trackRecords[n]?.[difficultySelection].rank ?? "rankQ";
  document.getElementsByClassName("ranks")[n].className = `ranks ${rank}`;
  document.getElementsByClassName("songSelectionContainer")[n].classList.toggle("noPattern", !hasPattern(tracks[n]));
};

const renderTracks = () => {
  let songList = "";

  for (let i = 0; i < tracks.length; i++) {
    songList += `<div class="songSelectionContainer" data-action="songSelected" data-arg="${i}">
              <div class="songSelectionInfo">
                <div class="songSelectionTitle">
                  ${escapeHtml(trackTitle(tracks[i]))}
                </div>
                <span class="songSelectionArtist">${escapeHtml(tracks[i].producer)}</span>
              </div>
              <div class="songSelectionRank">
                <span class="ranks rankQ"></span>
              </div>
          </div>`;
  }

  selectSongContainer.innerHTML = songList;
  tracks.forEach((_, i) => updateTrackItem(i));
};

const loadTrackRecords = () => {
  const defaultRecord = () => ({
    rank: "rankQ",
    record: 0,
    medal: 0,
    maxcombo: 0,
  });

  return fetch(`${api}/trackRecords/${encodeURIComponent(username)}`, {
    method: "GET",
    credentials: "include",
  })
    .then((res) => res.json())
    .then((data) => {
      const records = data.result == "success" ? data.records : {};
      tracks.forEach((_, i) => {
        trackRecords[i] = [defaultRecord(), defaultRecord(), defaultRecord()];
        const results = records[tracks[i].fileName];
        if (results && results.length) {
          for (let j = 0; j < 3; j++) {
            if (results[j] != undefined) {
              const value = results[j];
              trackRecords[i][value.difficulty - 1] = {
                rank: `rank${value.rank}`,
                record: value.record,
                medal: value.medal,
                maxcombo: value.maxcombo,
              };
            }
          }
        }
        updateTrackItem(i);
      });
    });
};

const sortSelected = (n, isInitializing) => {
  localStorage.sort = n;
  if (!isInitializing) saveSelectPreferences();
  Array.prototype.forEach.call(document.getElementsByClassName("sortText"), (e) => {
    if (e.classList.contains("selected")) e.classList.remove("selected");
  });
  document.getElementsByClassName("sortText")[n].classList.add("selected");
  const sortArray = [sortAsName, sortAsProducer, sortAsDifficulty, sortAsBPM];
  const selectedTrack = tracks[songSelection];
  const prevRecords = new Map(tracks.map((track, i) => [track.fileName, trackRecords[i]]));
  tracks.sort(sortAsName);
  tracks.sort(sortArray[n]);
  trackRecords = tracks.map((track) => prevRecords.get(track.fileName));
  renderTracks();
  if (!selectedTrack) return;
  songSelection = tracks.indexOf(selectedTrack);
  const selectedElement = document.getElementsByClassName("songSelectionContainer")[songSelection];
  selectedElement.classList.add("songSelected");
  selectedElement.scrollIntoView({ behavior: "smooth", block: "nearest" });
};

const applyTrackInfo = (track) => {
  const info = trackInfos.get(track.fileName);
  difficulties = JSON.parse(track.difficulty);
  bulletDensities = JSON.parse(info.bullet_density);
  noteDensities = JSON.parse(info.note_density);
  speeds = JSON.parse(info.speed);
  bpm = info.bpm;
  updateDetails(songSelection);
};

const loadSelectedTrack = () => {
  const track = tracks[songSelection];
  updateRanks();
  if (trackInfos.has(track.fileName)) return;
  fetch(`${api}/trackInfo/${track.fileName}`, {
    method: "GET",
    credentials: "include",
  })
    .then((res) => res.json())
    .then((data) => {
      trackInfos.set(track.fileName, data.info[0]);
      if (tracks[songSelection] == track) applyTrackInfo(track);
    })
    .catch((error) => {
      console.error(`Failed to load track info.\n${error}`);
    });
};

// 7: offset, 13: visual sync, 15: own profile
const isSongCovered = () => [7, 13, 15].includes(display);

const songSelected = (n) => {
  loadingShow();
  if (songSelection == n) {
    //play
    if (!hasPattern(tracks[songSelection])) {
      uiSound.play("deny");
      tell({ title: trackTitle(tracks[songSelection]), message: notAvailable });
    } else {
      uiSound.play("start");
      display = 0;
      document.getElementById("selectInnerContainer").classList.add("fadeOut");
      backdrop.leave();
      startVisualizer();
      clearTimeout(songPlayTimeout);
      getSong(songSelection)?.fade(1, 0, 2000);
      localStorage.rate = rate;
      localStorage.disableText = disableText;
      localStorage.autoPlay = autoPlay;
      localStorage.difficultySelection = difficultySelection;
      localStorage.difficulty = JSON.parse(tracks[songSelection].difficulty)[difficultySelection];
      localStorage.songName = tracks[songSelection].fileName;
      saveSelectPreferences(true);
      localStorage.record = trackRecords[songSelection][difficultySelection].record;
      prepareScreen("play", { settings });
      playTimeout = setTimeout(() => openScreen("play", { settings }), 2000);
    }
    loadingHide();
    return;
  }
  if (songSelection != -1) uiSound.play("move");
  const track = tracks[n];
  const now = performance.now();
  const settled = now - lastSelectTime > SELECT_SETTLE_MS;
  lastSelectTime = now;
  if (!(songSelection == -1 && tracks[n].name == "URLATE Theme")) {
    document.getElementById("songNameText").textContent = trackTitle(tracks[n]);
    if (themeSong.playing()) {
      themeSong.fade(1, 0, 500);
      setTimeout(() => {
        themeSong.stop();
      }, 500);
    }
    songs.forEach((s) => s.stop());
    if (settled) getSong(n);
    clearTimeout(songPlayTimeout);
    songPlayTimeout = setTimeout(() => {
      const targetSong = getSong(tracks.indexOf(track));
      if (!targetSong || isHidden) return;
      if (targetSong.state() === "loaded") {
        targetSong.play();
      } else {
        targetSong.once("load", () => {
          if (tracks[songSelection] == track && !isSongCovered() && !targetSong.playing()) targetSong.play();
        });
      }
    }, SELECT_SETTLE_MS);
  }
  if (document.getElementsByClassName("songSelected")[0]) {
    document.getElementsByClassName("songSelected")[0].classList.remove("songSelected");
  }
  document.getElementsByClassName("songSelectionContainer")[n].classList.add("songSelected");
  selectTitle.textContent = trackTitle(tracks[n]);
  let fontSize = 5;
  selectTitle.style.fontSize = `5vh`;
  while (selectTitle.offsetWidth > window.innerWidth / 4) {
    selectTitle.style.fontSize = `${fontSize}vh`;
    fontSize -= 0.5;
  }
  document.getElementById("selectArtist").textContent = tracks[n].producer;
  document.getElementById("selectAlbum").src = `${cdn}/albums/${settings.display.albumRes}/${tracks[n].fileName}.webp`;
  for (let i = 0; i <= 2; i++) {
    document.getElementsByClassName("difficultyNumber")[i].textContent = JSON.parse(tracks[n].difficulty)[i];
  }
  backdrop.show(`${cdn}/albums/${settings.display.albumRes}/${tracks[n].fileName}.webp`);
  setTimeout(
    () => {
      const selectedElement = document.getElementsByClassName("songSelectionContainer")[n];
      if (selectedElement) {
        selectedElement.scrollIntoView({
          behavior: "smooth",
          block: "nearest",
        });
      }
    },
    songSelection != -1 ? 0 : 200,
  );
  songSelection = n;
  ranksRequest++;
  clearTimeout(selectRequestTimeout);
  if (trackInfos.has(track.fileName)) applyTrackInfo(track);
  if (settled) loadSelectedTrack();
  else selectRequestTimeout = setTimeout(loadSelectedTrack, SELECT_SETTLE_MS);
};

const textDisabled = () => {
  disableText = !disableText;
  uiSound.play(disableText ? "on" : "off");
  saveMods();
};

const autoPlayToggled = () => {
  autoPlay = !autoPlay;
  uiSound.play(autoPlay ? "on" : "off");
  saveMods();
};

const rateChanged = (e) => {
  const value = Number(e.value);
  rate = Number.isFinite(value) ? Math.min(2, Math.max(0.5, Math.round(value * 10) / 10)) : 1;
  saveMods();
};

let ranksRequest = 0;

const updateRanks = () => {
  const request = ++ranksRequest;
  fetch(`${api}/records/${tracks[songSelection].fileName}/${difficultySelection + 1}/record/DESC/${username}`, {
    method: "GET",
    credentials: "include",
  })
    .then((res) => res.json())
    .then((data) => {
      if (request != ranksRequest) return;
      if (data.rank != 0) {
        document.getElementById("selectRank").textContent = `#${data.rank}`;
      } else {
        document.getElementById("selectRank").textContent = "-";
      }
      data = data.results;
      let innerContent = "";
      let prevScore = -1;
      let rankMinus = 0;
      for (let i = 0; i < data.length; i++) {
        if (data[i].record == prevScore) {
          rankMinus++;
        } else {
          rankMinus = 0;
        }
        innerContent += `<br>
                        <div class="selectRank">
                          <div class="selectRankNumber">${i + 1 - rankMinus}</div>
                          <div class="selectRankName">${escapeHtml(data[i].nickname)}</div>
                          <div class="selectRankScore">${numberWithCommas(Number(data[i].record))}</div>
                      </div>`;
        prevScore = data[i].record;
      }
      loadingHide();
      document.getElementById("selectRankScoreContainer").innerHTML = innerContent;
    })
    .catch((error) => {
      if (request != ranksRequest) return;
      loadingHide();
      console.error(`Failed to load ranks.\n${error}`);
    });
};

const medalDescription = () => {
  uiSound.play("select");
  tell({ title: "MEDAL", message: medalDesc });
};

const numberWithCommas = (x) => {
  return x.toString().replace(/\B(?=(\d{3})+(?!\d))/g, ",");
};

const menuScene = createMenuScene(document.getElementById("menuContainer"), () => display == 0 && !isHidden);

document.getElementById("playCardAlbum").addEventListener("load", (e) => {
  paintCardBackdrop(document.getElementById("playCardBackdrop"), e.target);
});

const updatePlayCard = () => {
  menuTrack =
    tracks[songSelection] ??
    tracks.find((e) => e.fileName == localStorage.songName) ??
    tracks[Math.floor(Math.random() * tracks.length)];
  if (!menuTrack) return;
  const album = `${cdn}/albums/${settings.display.albumRes}/${menuTrack.fileName}.webp`;
  document.getElementById("playCardAlbum").src = album;
  document.getElementById("playCardTitle").textContent = trackTitle(menuTrack);
  document.getElementById("playCardArtist").textContent = menuTrack.producer;
};

const gameLoaded = () => {
  if (iniMode == 1) {
    menuSelected(0);
  } else {
    updatePlayCard();
    if (display == 0 && songSelection == -1) themeSong.play();
  }
  loadProfileSong();
  document.getElementById("menuContainer").style.display = "flex";
  document.getElementById("loadingContainer").classList.add("fadeOutAnim");
  setTimeout(() => {
    if (tutorial >= 3) {
      document.getElementById("tutorialInformation").style.display = "flex";
      document.getElementById("tutorialInformation").classList.add("fadeInAnim");
    }
  }, 300);
  setTimeout(() => {
    document.getElementById("loadingContainer").style.display = "none";
    document.getElementById("menuContainer").classList.add("loaded");
    menuScene.start();
    document.getElementById("urlateText").style.fontSize = "1.5vh";
    document.getElementById("urlateText").style.marginBottom = "0";
    document.getElementById("songName").style.fontSize = "3vh";
    document.getElementById("header").classList.add("fadeInAnim");
    setTimeout(() => {
      document.getElementById("songName").classList.add("fadeInAnim");
    });
    document.getElementById("footerLeft").classList.add("fadeInAnim");
  }, 500);
  analyser = Howler.ctx.createAnalyser();
  const sampleRate = Howler.ctx.sampleRate;
  analyser.fftSize = Math.min(Math.max(2 ** Math.round(Math.log2(sampleRate * VISUALIZER_WINDOW_SEC)), 32), 32768);
  analyser.smoothingTimeConstant = 0;
  analyser.minDecibels = VISUALIZER_FLOOR_DB;
  analyser.maxDecibels = VISUALIZER_CEIL_DB;
  Howler.masterGain.connect(analyser);
  dataArray = new Uint8Array(analyser.frequencyBinCount);
  const binHz = sampleRate / analyser.fftSize;
  const barHz = (VISUALIZER_MAX_HZ - VISUALIZER_MIN_HZ) / VISUALIZER_BAR_COUNT;
  visualizerBins = new Float32Array(VISUALIZER_BAR_COUNT);
  visualizerLevels = new Float32Array(VISUALIZER_BAR_COUNT);
  for (let i = 0; i < VISUALIZER_BAR_COUNT; i++) {
    visualizerBins[i] = Math.min((VISUALIZER_MIN_HZ + barHz * (i + 0.5)) / binHz, dataArray.length - 2);
  }
  startVisualizer();
  const preloadAlbums = () => {
    tracks.forEach((e) => {
      const img = new Image();
      img.src = `${cdn}/albums/${settings.display.albumRes}/${e.fileName}.webp`;
    });
  };
  if (window.requestIdleCallback) requestIdleCallback(preloadAlbums);
  else setTimeout(preloadAlbums, 1000);
  screenReady();
};

Pace.on("done", () => {
  const nameStyle = window.getComputedStyle(document.getElementById("name"), null);
  const nameWidth = parseFloat(nameStyle.getPropertyValue("width"));
  if (nameWidth > 265) {
    document.getElementById("name").style.fontSize = "2.2vh";
    document.getElementById("name").style.paddingLeft = "2.5vw";
  } else if (nameWidth > 200) {
    document.getElementById("name").style.fontSize = "2.3vh";
    document.getElementById("name").style.paddingLeft = "4vw";
  } else if (nameWidth > 180) {
    document.getElementById("name").style.fontSize = "2.5vh";
  }
  if (!paceLoaded) {
    loaded++;
    paceLoaded++;
  }
  if (loaded == LOAD_STEPS) {
    loaded = -1;
    gameLoaded();
  }
});

const loadProfileSong = () => {
  profileSong.once("load", () => {
    if (display == 15 || display == 16) startProfileSong();
    else if (!isHidden) profileSong.play();
  });
  profileSong.load();
  profileSong._sounds.forEach((s) => {
    if (s._node) {
      s._node.preservesPitch = false;
    }
  });
};

const fadeInProfileSong = () => {
  if (themeSong.playing()) profileSong.seek(Math.max(0, themeSong.seek() - 1.4) * fastRate);
  profileSong.fade(0, 1, 300);
  fadeRate(profileSong, fastRate, 1, 300, Date.now());
};

const startProfileSong = () => {
  if (profileSong.playing()) {
    fadeInProfileSong();
    return;
  }
  profileSong.once("play", () => {
    if (display == 15 || display == 16) fadeInProfileSong();
  });
  profileSong.play();
};

const playProfileSong = () => {
  if (!themeSong.playing()) {
    const selSong = getSong(songSelection);
    if (selSong) {
      selSong.fade(1, 0, 300);
      fadeRate(selSong, 1, slowRate, 300, Date.now());
    }
  } else {
    themeSong.fade(1, 0, 300);
    fadeRate(themeSong, 1, slowRate, 300, Date.now());
  }
  if (profileSong.state() == "loaded") startProfileSong();
};

const stopProfileSong = () => {
  if (songSelection != -1) {
    const selSong = getSong(songSelection);
    if (selSong) {
      if (!selSong.playing()) selSong.play();
      selSong.fade(0, 1, 300);
      fadeRate(selSong, slowRate, 1, 300, Date.now());
    }
  } else {
    themeSong.fade(0, 1, 300);
    fadeRate(themeSong, slowRate, 1, 300, Date.now());
  }
  if (profileSong.state() != "loaded") return;
  profileSong.fade(1, 0, 300);
  fadeRate(profileSong, 1, fastRate, 300, Date.now());
};

const infoScreen = () => {
  display = 4;
  document.getElementById("infoContainer").style.display = "block";
  document.getElementById("infoContainer").classList.add("fadeInAnim");
};

const optionScreen = () => {
  screenBehind = display;
  display = 2;
  fadeInContainer("optionContainer");
};

const profileScreen = (nickname) => {
  screenBehind = display;
  if (nickname) display = 16;
  else display = 15;
  clearTimeout(songPlayTimeout);
  playProfileSong();
  fadeInContainer("profileContainer");
  loadingOverlayShow();
  profileUpdate(nickname ? nickname : username, nickname == undefined);
};

const fadeInContainer = (id, displayType = "block") => {
  const el = document.getElementById(id);
  clearTimeout(fadeOutTimers.get(id));
  el.classList.remove("fadeOutAnim");
  el.classList.add("fadeInAnim");
  el.style.display = displayType;
};

const fadeOutContainer = (id) => {
  const el = document.getElementById(id);
  el.classList.remove("fadeInAnim");
  el.classList.add("fadeOutAnim");
  fadeOutTimers.set(
    id,
    setTimeout(() => {
      el.classList.remove("fadeOutAnim");
      el.style.display = "none";
    }, 500),
  );
};

const displayClose = () => {
  if (!loading && display > 0) {
    if (display == 1) {
      //PLAY
      clearTimeout(songPlayTimeout);
      updatePlayCard();
      morphPlayCard(document.getElementById("selectContainer"), false);
      fadeOutContainer("selectContainer");
      document.documentElement.classList.remove("prepared");
    } else if (display == 2) {
      //OPTION
      loadingShow();
      settings.sound.offset = offset;
      settings.display.offset = visualSyncOffset;
      saveSettings(settings).then((isReached) => {
        if (isReached) loadingHide();
        else location.reload();
      });
      fadeOutContainer("optionContainer");
    } else if (display == 3) {
      //ADVANCED
      fadeOutContainer("advancedContainer");
    } else if (display == 4) {
      //Info
      fadeOutContainer("infoContainer");
    } else if (display == 5) {
      //Info Profile
      fadeOutContainer("infoProfileContainer");
      display = 4;
      return;
    } else if (display == 6) {
      //PLAY Rank
      document.getElementById("selectRankContainer").style.opacity = "0";
      document.getElementById("selectRankContainer").style.pointerEvents = "none";
      document.getElementById("selectRankInnerContainer").classList.remove("visible");
      display = 1;
      isRankOpened = false;
      return;
    } else if (display == 7) {
      //OPTION Offset
      offsetButton.textContent = offset + "ms";
      document.getElementById("offsetContainer").classList.remove("fadeInAnim");
      document.getElementById("offsetContainer").classList.add("fadeOutAnim");
      if (songSelection != -1) {
        const selSong = getSong(songSelection);
        if (selSong) {
          if (!selSong.playing()) selSong.play();
          selSong.fade(0, 1, 500);
        }
      } else {
        if (!themeSong.playing()) themeSong.play();
        themeSong.fade(0, 1, 500);
      }
      offsetSong.fade(1, 0, 500);
      setTimeout(() => {
        document.getElementById("offsetContainer").classList.remove("fadeOutAnim");
        document.getElementById("offsetContainer").style.display = "none";
        offsetSong.stop();
      }, 500);
      display = 2;
      return;
    } else if (display == 8) {
      //ABOUT
      fadeOutContainer("aboutContainer");
    } else if (display == 13) {
      //OPTION VisualSync
      if (visualSyncAnimId) {
        cancelAnimationFrame(visualSyncAnimId);
        visualSyncAnimId = null;
      }
      if (songSelection != -1) {
        const selSong = getSong(songSelection);
        if (selSong) {
          if (!selSong.playing()) selSong.play();
          selSong.fade(0, 1, 500);
        }
      } else {
        if (!themeSong.playing()) themeSong.play();
        themeSong.fade(0, 1, 500);
      }
      offsetSong.fade(1, 0, 500);
      document.getElementById("visualSyncContainer").classList.remove("fadeInAnim");
      document.getElementById("visualSyncContainer").classList.add("fadeOutAnim");
      setTimeout(() => {
        document.getElementById("visualSyncContainer").classList.remove("fadeOutAnim");
        document.getElementById("visualSyncContainer").style.display = "none";
        offsetSong.stop();
      }, 500);
      display = 2;
      return;
    } else if (display == 15 || display == 16) {
      //PROFILE
      stopProfileSong();
      profileContentsContainer.classList.remove("showBackground");
      profileImageContainer.classList.remove("showBackground");
      profileDescription.classList.remove("showBackground");
      profileNameContainer.classList.remove("showBackground");
      fadeOutContainer("profileContainer");
    }
    display = [2, 15, 16].includes(display) ? screenBehind : 0;
    if (display == 0) menuScene.start();
    else if (display == 1) startVisualizer();
  }
};

const loadingOverlayShow = () => {
  loading = true;
  overlayLoadingContainer.style.pointerEvents = "all";
  overlayLoadingContainer.style.opacity = "1";
  loadingOverlayCircle.classList.add("anim");
};

const loadingOverlayHide = () => {
  loading = false;
  overlayLoadingContainer.style.pointerEvents = "none";
  overlayLoadingContainer.style.opacity = "0";
  loadingOverlayCircle.classList.remove("anim");
};

const loadingShow = () => {
  loadingCircle.classList.add("anim");
};

const loadingHide = () => {
  loadingCircle.classList.remove("anim");
};

const menuSelected = (n) => {
  if (n == 0) {
    //play
    display = 1;
    startVisualizer();
    if (songSelection == -1) {
      if (!menuTrack) updatePlayCard();
      if (menuTrack) songSelected(tracks.indexOf(menuTrack));
    }
    fadeInContainer("selectContainer", "flex");
    morphPlayCard(document.getElementById("selectContainer"), true);
    document.getElementsByClassName("tracksSelection")[1].classList.remove("selected");
    document.getElementsByClassName("tracksSelection")[0].classList.add("selected");
  } else if (n == 1) {
    //editor
    leaveTo(`${url}/editor`);
  } else if (n == 2) {
    //advanced
    display = 3;
    document.getElementById("advancedContainer").style.display = "block";
    document.getElementById("advancedContainer").classList.add("fadeInAnim");
    rankUpdate();
  } else if (n == 3) {
    //about
    document.getElementById("aboutContainer").style.display = "flex";
    document.getElementById("aboutContainer").classList.add("fadeInAnim");
    display = 8;
  }
};

const rankUpdate = async () => {
  const res = await fetch(`${api}/ranking/DESC/50`, {
    method: "GET",
    credentials: "include",
  });
  const data = await res.json();
  if (data.result == "success") {
    document.getElementById("rankTableBody").innerHTML = data.results
      .map(
        (e, i) => `<tr>
      <td>${i + 1}</td>
      <td>
        <div class="rankProfileContainer" data-action="profileScreen" data-arg="${encodeURIComponent(e.nickname)}">
          <img src="${escapeHtml(safeUrl(e.picture))}" class="rankProfile ${e.explicit % 2 == 1 ? "blur" : ""}" />
          ${escapeHtml(e.nickname)}
        </div>
      </td>
      <td>${Number(e.accuracy).toFixed(2)}%</td>
      <td>${numberWithCommas(Number(e.scoreSum))}</td>
      <td>${Number(e.rating / 100).toFixed(2)}</td>
      </tr>`,
      )
      .join("");
  }
};

// Profiles are looked up by nickname: the ranking payload carries no userid,
// and nothing on this screen needs the internal identifier.
const profileUpdate = async (nickname, isMe) => {
  profileid = nickname;
  const res = await fetch(`${api}/profile/nickname/${encodeURIComponent(nickname)}`, {
    method: "GET",
    credentials: "include",
  });
  let profile = await res.json();
  if (profile.result == "success") {
    let rank = Number(profile.rank);
    profile = profile.user;
    const editable = document.getElementsByClassName("editable");
    if (isMe) {
      aliasNum = profile.alias;
      ownedAlias = new Set(JSON.parse(profile.ownedAlias));
      for (let i = 0; i < editable.length; i++) {
        editable[i].classList.add("clickable");
      }
      document.getElementById("profileDescription").style.opacity = "1";
    } else {
      for (let i = 0; i < editable.length; i++) {
        editable[i].classList.remove("clickable");
      }
      document.getElementById("profileDescription").style.opacity = "0";
    }
    profileImageContainer.classList.toggle("blur", profile.explicit >= 2);
    document.getElementById("profileImage").classList.toggle("blur", profile.explicit % 2 == 1);
    document.getElementById("profileImageContainer").style.backgroundImage = `url("${safeUrl(profile.background)}")`;
    document.getElementById("profileImage").src = safeUrl(profile.picture);
    document.getElementById("profileName").textContent = profile.nickname;
    document.getElementById("profileBio").textContent = `| ${alias[profile.alias]}`;
    document.getElementById("profileRank").textContent = `#${numberWithCommas(rank)}`;
    document.getElementById("profileChart").style.height = document.getElementById("profileStat").clientHeight + "px";
    document.getElementsByClassName("profileStatValue")[0].textContent = (Number(profile.rating) / 100).toFixed(2);
    document.getElementsByClassName("profileStatValue")[1].textContent = numberWithCommas(Number(profile.scoreSum));
    document.getElementsByClassName("profileStatValue")[2].textContent = `${Number(profile.accuracy).toFixed(2)}%`;
    document.getElementsByClassName("profileStatValue")[3].textContent = profile.playtime;
    document.getElementsByClassName("profileStatValue")[4].textContent = profile["1stNum"];
    banners = JSON.parse(profile.banner);
    document.getElementById("profileBanner").innerHTML = `<div id="profileBannerContainer"></div>`;
    let count = 0;
    for (let i = 0; i < banners.length; i++) {
      if (banners[i].indexOf("(-)") != -1 && !isMe) continue;
      count++;
      document.getElementById("profileBannerContainer").innerHTML += `
        <div class="bannerImage${isMe ? " clickable" : ""}${banners[i].indexOf("(-)") != -1 ? " hidden" : ""}" style="background-image: url('${cdn}/banners/${encodeURIComponent(banners[i].replace("(-)", ""))}.webp')" ${
          isMe ? `data-action="bannerToggle" data-arg="${i}"` : ""
        }>
          <div class="bannerHover">
            <img src="/images/icons/${banners[i].indexOf("(-)") != -1 ? "eye-closed" : "eye"}.svg" class="bannerIcon">
          </div>
        </div>`;
    }
    if (count == 0)
      document.getElementById("profileBanner").innerHTML = `<span class="nothingHere">${nothingHere}</span>`;
    let recentPlay = JSON.parse(profile.recentPlay);
    if (recentPlay.length == 0) {
      document.getElementsByClassName("profileStatValue")[5].textContent = "-";
      document.getElementById("profileRecentPlay").innerHTML = `<span class="nothingHere">${nothingHere}</span>`;
    } else {
      const recentRes = await fetch(`${api}/recentPlays/nickname/${encodeURIComponent(nickname)}`, {
        method: "GET",
        credentials: "include",
      }).then((res) => res.json());
      const recentResults = recentRes.result == "success" ? recentRes.results : [];
      let recentHTML = "";
      for (let i = 0; i < recentResults.length; i++) {
        const data = recentResults[i];
        if (data) {
          if (i == 0) {
            const recentDate = new Date(data.date);
            document.getElementsByClassName("profileStatValue")[5].textContent = `${recentDate.toLocaleDateString()}`;
          }
          recentHTML += playRecordHTML(data, `+${Number(data.rating / 100).toFixed(2)}`);
        }
      }
      document.getElementById("profileRecentPlay").innerHTML = recentHTML;
    }
    const bestRes = await fetch(`${api}/bestRecords/${encodeURIComponent(profile.nickname)}`, {
      method: "GET",
      credentials: "include",
    }).then((res) => res.json());
    if (bestRes.result == "success") {
      const bestHTML = bestRes.results
        .map((data) => playRecordHTML(data, data.rating == 0 ? "-" : `+${Number(data.rating / 100).toFixed(2)}`))
        .join("");
      document.getElementById("profileBestPlay").innerHTML =
        bestHTML || `<span class="nothingHere">${nothingHere}</span>`;
    }
    document.getElementsByClassName("profileMedalText")[0].textContent = profile.ap;
    document.getElementsByClassName("profileMedalText")[1].textContent = profile.fc;
    document.getElementsByClassName("profileMedalText")[2].textContent = profile.clear;
    let labels = [];
    let date = Date.now();
    let rankHistory = JSON.parse(profile.rankHistory);
    for (let i = 0; i <= rankHistory.length; i++) {
      let day = new Date(date - 86400000 * i);
      if (rankHistory.length == 0)
        labels.push(`${`${day.getMonth() + 1}`.padStart(2, "0")}-${`${day.getDate()}`.padStart(2, "0")}`);
      labels.push(`${`${day.getMonth() + 1}`.padStart(2, "0")}-${`${day.getDate()}`.padStart(2, "0")}`);
    }
    labels.reverse();
    let data = [...rankHistory, rank];
    if (rankHistory.length == 0) data.push(rank);
    const chart = document.getElementById("rankChart");
    const chartCtx = chart.getContext("2d");
    let gradientFill = chartCtx.createLinearGradient(0, 0, 0, document.getElementById("profileChart").clientHeight);
    gradientFill.addColorStop(0, "rgba(255, 255, 255, 0.5)");
    gradientFill.addColorStop(1, "rgba(255, 255, 255, 0)");
    try {
      const Chart = await loadChart();
      if (chartVar) chartVar.destroy();
      chartVar = new Chart(chart, {
        type: "line",
        data: {
          labels: labels,
          datasets: [
            {
              data: data,
              borderColor: "#ffffff",
              pointRadius: 0,
              borderWidth: 2,
              tension: 0,
              fill: "start",
              backgroundColor: gradientFill,
            },
          ],
        },
        options: {
          maintainAspectRatio: false,
          interaction: {
            intersect: false,
            axis: "x",
            mode: "nearest",
          },
          plugins: {
            legend: {
              display: false,
            },
          },
          scales: {
            x: {
              display: false,
            },
            y: {
              display: false,
              reverse: true,
            },
          },
        },
      });
    } catch (e) {
      console.error(e);
    }
  } else {
    tellError(profile.error);
    console.error(`Error occurred.\n${profile.error}`);
  }
  loadingOverlayHide();
};

const playRecordHTML = (data, ratingText) => {
  const song = tracks.find((e) => e.fileName == data.filename);
  if (!song) return "";
  const difficulty = JSON.parse(song.difficulty)[data.difficulty - 1];
  return `<div class="playContainer">
      <div class="playContainerLeft">
        <span class="playDifficulty">${["EZ", "MID", "HARD"][data.difficulty - 1]} ${escapeHtml(difficulty)}</span>
        <img src="${cdn}/albums/50/${song.fileName}.webp" class="playAlbum" />
        <div class="playTitleContainer">
          <span class="playTitle">${escapeHtml(trackTitle(song))}</span>
          <span class="playProducer">${escapeHtml(song.producer)}</span>
        </div>
      </div>
      <div class="playContainerRight">
        <span class="playDetail">${escapeHtml(data.judge)}</span>
        <span class="playDetail">${numberWithCommas(Number(data.record))}</span>
        <span class="playDetail">${Number(data.accuracy).toFixed(2)}%</span>
        <span class="playRate">${rating} ${ratingText}</span>
      </div>
    </div>`;
};

const showProfileBackground = (event) => {
  if (event.target.id === "profileContainer") {
    profileContentsContainer.classList.toggle("showBackground");
    profileImageContainer.classList.toggle("showBackground");
    profileDescription.classList.toggle("showBackground");
    profileNameContainer.classList.toggle("showBackground");
  }
};

const fadeRate = (track, start, end, duration, time) => {
  let p = (Date.now() - time) / duration;
  if (p >= 1) {
    track.rate(end);
    return;
  }
  track.rate(start + (end - start) * p);
  requestAnimationFrame(() => {
    fadeRate(track, start, end, duration, time);
  });
};

const langChanged = (e) => {
  if (e.value == lang) return;
  leaveTo(`${url}/${encodeURIComponent(e.value)}`);
};

const logout = () => {
  leaveTo("/logout");
};

const bannerToggle = (n) => {
  if (banners[n].indexOf("(-)") == -1) {
    banners[n] = banners[n] + "(-)";
    document.getElementsByClassName("bannerImage")[n].classList.add("hidden");
    document.getElementsByClassName("bannerIcon")[n].src = "/images/icons/eye-closed.svg";
  } else {
    banners[n] = banners[n].replace("(-)", "");
    document.getElementsByClassName("bannerImage")[n].classList.remove("hidden");
    document.getElementsByClassName("bannerIcon")[n].src = "/images/icons/eye.svg";
  }
  fetch(`${api}/profile/banner`, {
    method: "PUT",
    credentials: "include",
    body: JSON.stringify({
      value: JSON.stringify(banners),
    }),
    headers: {
      "Content-Type": "application/json",
    },
  })
    .then((res) => res.json())
    .then((data) => {
      if (data.result != "success") {
        tellError(data.error);
      }
    })
    .catch(async (error) => {
      console.error(`Error occurred.\n${error}`);
      await tellError(error);
      location.reload();
    });
};

const hitSoundPreviews = new Map();

let holdTickPreviewTimers = [];

const loadHitSoundPreview = (src) => {
  if (!hitSoundPreviews.has(src)) hitSoundPreviews.set(src, new Howl({ src: [src] }));
  const preview = hitSoundPreviews.get(src);
  preview.volume(settings.sound.volume.hitSound);
  return preview;
};

const hitSoundPreview = () => {
  holdTickPreviewTimers.forEach(clearTimeout);
  loadHitSoundPreview(hitSoundSrc(hitSoundSelector.value)).play();
  const holdTick = loadHitSoundPreview(holdTickSoundSrc(hitSoundSelector.value));
  holdTickPreviewTimers = [300, 600, 900].map((ms) => setTimeout(() => holdTick.play(), ms));
};

const settingChanged = (e, v) => {
  if (v == "detailLang") {
    settings.general.detailLang = e.value;
  } else if (v == "canvasRes") {
    settings.display.canvasRes = Number(e.value);
  } else if (v == "albumRes") {
    settings.display.albumRes = Number(e.value);
  } else if (v == "vsync") {
    settings.display.vsync = e.checked;
  } else if (v == "volumeMaster") {
    volumeControl.set(e.value / 100);
  } else if (v == "volumeSong") {
    settings.sound.volume.music = e.value / 100;
    volumeSongValue.value = Math.round(e.value) + "%";
    Howler.volume(settings.sound.volume.master * settings.sound.volume.music);
  } else if (v == "volumeHitsound") {
    settings.sound.volume.hitSound = e.value / 100;
    volumeHitValue.value = Math.round(e.value) + "%";
  } else if (v == "volumeEffect") {
    settings.sound.volume.effect = e.value / 100;
    volumeEftValue.value = Math.round(e.value) + "%";
  } else if (v == "soundRes") {
    settings.sound.res = e.value;
  } else if (v == "hitSound") {
    settings.sound.hitSound = e.value;
    hitSoundPreview();
  } else if (v == "sensitive") {
    settings.input.sens = e.value / 100;
    sensitiveValue.value = e.value / 100 + "x";
  } else if (v == "wheel") {
    settings.input.wheelReverse = Number(e.value);
  } else if (v == "inputKey") {
    settings.input.keys = Number(e.value);
  } else if (v == "inputMouse") {
    settings.input.mouse = e.checked;
  } else if (v == "rawInput") {
    settings.input.rawInput = e.checked;
  } else if (v == "skin") {
    settings.game.skin = e.value;
  } else if (v == "judgeSkin") {
    settings.game.judgeSkin = e.checked;
  } else if (v == "inputSize") {
    settings.game.size = e.value / 10;
    inputSizeValue.value = e.value / 10 + "x";
  } else if (v == "Perfect" || v == "Great" || v == "Good" || v == "Bad" || v == "Miss" || v == "Bullet") {
    settings.game.applyJudge[v] = e.checked;
  } else if (v == "frameCounter") {
    settings.game.counter = e.checked;
  } else if (v == "comboAlert") {
    settings.game.comboAlert = e.checked;
  } else if (v == "comboCount") {
    settings.game.comboCount = parseInt(e.value);
  } else if (v == "ignoreCursor") {
    settings.editor.denyCursor = e.checked;
  } else if (v == "ignoreEditor") {
    settings.editor.denySkin = e.checked;
  } else if (v == "ignoreSync") {
    settings.editor.denySync = e.checked;
  }
};

const showProfile = (name) => {
  loadingShow();
  document.getElementById("infoProfileContainer").style.display = "flex";
  document.getElementById("infoProfileContainer").classList.add("fadeInAnim");
  fetch(`${api}/teamProfile/${encodeURIComponent(name)}`, {
    method: "GET",
    credentials: "include",
  })
    .then((res) => res.json())
    .then((data) => {
      let info = JSON.parse(data.data);
      document.getElementById("infoProfileName").textContent = info[0].name;
      document.getElementById("infoProfilePosition").textContent = info[0].position;
      document.getElementById("infoProfileImg").src = `/images/credits/${encodeURIComponent(info[0].profile)}`;
      let innerHTML = `<div class="infoProfilePart">
                          <img src="/images/icons/quote.svg" class="infoIcon">
                          <span id="quote">${escapeHtml(info[0].quote)}</span>
                     </div>`;
      for (let i = 1; i < info.length; i++) {
        let link = "";
        if (info[i].icon == "soundcloud") {
          link = `https://soundcloud.com/${info[i].content}`;
        } else if (info[i].icon == "youtube") {
          link = `https://youtube.com/@${info[i].content}`;
        } else if (info[i].icon == "safari") {
          link = `https://${info[i].content}`;
        } else if (info[i].icon == "github") {
          link = `https://github.com/${info[i].content}`;
        } else if (info[i].icon == "x") {
          link = `https://x.com/${info[i].content}`;
        } else if (info[i].icon == "telegram-circle") {
          link = `https://t.me/${info[i].content}`;
        } else if (info[i].icon == "instagram") {
          link = `https://www.instagram.com/${info[i].content}`;
        } else if (info[i].icon == "at-sign") {
          link = `mailto:${info[i].content}`;
        }
        innerHTML += `
                    <div class="infoProfilePart">
                        <img src="/images/icons/${encodeURIComponent(info[i].icon)}.svg" class="infoIcon">
                        ${link == "" ? `<span>` : `<a class="blackLink" href="${escapeHtml(link)}" target="_blank" rel="noopener noreferrer">`}${escapeHtml(info[i].content)}${link == "" ? `</span>` : `</a>`}
                    </div>`;
      }
      document.getElementById("infoProfileBottom").innerHTML = innerHTML;
      loadingHide();
      display = 5;
    })
    .catch(async (error) => {
      console.error(`Error occurred.\n${error}`);
      await tellError(error);
      location.reload();
    });
};

const optionSelect = (n) => {
  document.getElementsByClassName("optionSelected")[0].classList.remove("optionSelected");
  document.getElementsByClassName("optionSelectors")[n].classList.add("optionSelected");
  document.getElementsByClassName("optionShow")[0].classList.remove("optionShow");
  document.getElementsByClassName("optionContentsContainer")[n].classList.add("optionShow");
};

const updateDetails = (n) => {
  document.getElementById("bulletDensity").textContent = bulletDensities[difficultySelection];
  document.getElementById("bulletDensityValue").style.width = `${bulletDensities[difficultySelection]}%`;
  document.getElementById("noteDensity").textContent = noteDensities[difficultySelection];
  document.getElementById("noteDensityValue").style.width = `${noteDensities[difficultySelection]}%`;
  document.getElementById("bpmText").textContent = bpm;
  document.getElementById("bpmValue").style.width = `${bpm / 3}%`;
  document.getElementById("speed").textContent = speeds[difficultySelection];
  document.getElementById("speedValue").style.width = `${(speeds[difficultySelection] / 5) * 100}%`;
  let starText = "";
  for (let i = 0; i < difficulties[difficultySelection]; i++) {
    starText += "★";
  }
  for (let i = difficulties[difficultySelection]; i < 10; i++) {
    starText += "☆";
  }
  document.getElementById("selectStars").textContent = starText;
  document.getElementById("selectScoreValue").textContent = numberWithCommas(
    `${trackRecords[n][difficultySelection].record}`.padStart(9, "0"),
  );
  let recordMedal = trackRecords[n][difficultySelection].medal;
  goldMedal.style.opacity = "0.1";
  silverMedal.style.opacity = "0.1";
  checkMedal.style.opacity = "0.1";
  if (recordMedal >= 4) {
    goldMedal.style.opacity = "1";
    recordMedal -= 4;
  }
  if (recordMedal >= 2) {
    silverMedal.style.opacity = "1";
    recordMedal -= 2;
  }
  if (recordMedal >= 1) {
    checkMedal.style.opacity = "1";
  }
};

const difficultySelected = (n, isInitializing) => {
  uiSound.play("move");
  difficultySelection = n;
  localStorage.difficultySelection = n;
  saveSelectPreferences();
  document.getElementsByClassName("difficultySelected")[0].classList.remove("difficultySelected");
  document.getElementsByClassName("difficulty")[n].classList.add("difficultySelected");
  tracks.forEach((_, i) => updateTrackItem(i));
  updateDetails(songSelection);
  updateRanks();
  if (localStorage.sort == "2" && !isInitializing) {
    sortSelected(2);
  }
};

const showRank = () => {
  uiSound.play("select");
  isRankOpened = true;
  display = 6;
  document.getElementById("selectRankContainer").style.opacity = "1";
  document.getElementById("selectRankContainer").style.pointerEvents = "visible";
  document.getElementById("selectRankInnerContainer").classList.add("visible");
};

const offsetSetting = () => {
  offsetDrawnState = "";
  display = 7;
  document.getElementById("offsetContainer").style.display = "flex";
  document.getElementById("offsetContainer").classList.add("fadeInAnim");
  if (!themeSong.playing()) {
    const selSong = getSong(songSelection);
    if (selSong) selSong.fade(1, 0, 500);
  } else {
    themeSong.fade(1, 0, 500);
  }
  offsetSong.play();
  offsetSong.fade(0, 1, 500);
  offsetUpdate();
};

const syncCanvasFit = (canvas) => {
  const frame = canvas.parentElement;
  const frameStyle = getComputedStyle(frame);
  const cssW = Math.floor(
    frame.getBoundingClientRect().width - parseFloat(frameStyle.paddingLeft) - parseFloat(frameStyle.paddingRight),
  );
  const cssH = Math.floor(cssW / 3);
  const W = Math.round(cssW * window.devicePixelRatio);
  const H = Math.round(cssH * window.devicePixelRatio);
  if (canvas.width !== W || canvas.height !== H) {
    canvas.style.width = `${cssW}px`;
    canvas.style.height = `${cssH}px`;
    canvas.width = W;
    canvas.height = H;
  }
};

const offsetCircle = (x, y, r, filled, label) => {
  const H = offsetCanvas.height;
  offsetCtx.beginPath();
  offsetCtx.arc(x, y, r, 0, 2 * Math.PI);
  offsetCtx.fillStyle = filled ? "#373737" : "#fff";
  offsetCtx.fill();
  offsetCtx.lineWidth = Math.max(2, H * 0.01);
  offsetCtx.strokeStyle = "#373737";
  offsetCtx.stroke();
  offsetCtx.fillStyle = "#606060";
  offsetCtx.fillText(label, x, y + r + H * 0.1);
};

let offsetDrawnState = "";

const offsetDraw = (remain) => {
  const offsetFilled = offset - 25 <= remain && remain <= offset + 25;
  const timing = [
    [-50, -75 <= remain && remain < -25],
    [0, -25 <= remain && remain <= 25],
    [50, 25 < remain && remain <= 75],
  ];
  const state = [offsetInput, offsetFilled, ...timing.map(([, filled]) => filled)].join();
  if (state === offsetDrawnState) return;
  offsetDrawnState = state;

  offsetCtx ??= offsetCanvas.getContext("2d", { desynchronized: !loadedVsync });
  syncCanvasFit(offsetCanvas);
  const W = offsetCanvas.width;
  const H = offsetCanvas.height;
  offsetCtx.fillStyle = "#f5f5f5";
  offsetCtx.fillRect(0, 0, W, H);
  offsetCtx.font = `600 ${Math.round(H * 0.06)}px Montserrat, "Pretendard Variable", sans-serif`;
  offsetCtx.textAlign = "center";
  offsetCtx.textBaseline = "middle";

  const bigR = H * 0.26;
  const bigY = H * 0.42;
  offsetCircle(W * 0.28 - bigR * 1.2, bigY, bigR, offsetInput, offsetCanvas.dataset.input);
  offsetCircle(W * 0.28 + bigR * 1.2, bigY, bigR, offsetFilled, offsetCanvas.dataset.offset);

  const smallR = H * 0.09;
  timing.forEach(([ms, filled], i) => {
    offsetCircle(W * 0.72 + (i - 1) * smallR * 3.6, bigY, smallR, filled, `${ms}ms`);
  });
};

window.addEventListener("resize", () => {
  offsetDrawnState = "";
});

const offsetUpdate = () => {
  const beat = 60 / 110;
  const seek = offsetSong.seek();
  const beatPosition = seek % beat;
  const beatOffset = beatPosition <= beat / 1.5 ? beatPosition : beatPosition - beat;
  const remain = (beatOffset * 1000) / offsetRate;

  if (offsetInput) {
    if (!offsetPrevInput) {
      if (
        offsetAverage[offsetAverage.length - 1] - remain >= 50 ||
        offsetAverage[offsetAverage.length - 1] + remain <= -50
      ) {
        offsetAverage = [];
      }
      offsetAverage.push(parseInt(remain));
      let avr = 0;
      for (
        let i = offsetAverage.length - 1;
        i >= (offsetAverage.length - 10 < 0 ? 0 : offsetAverage.length - 10);
        i--
      ) {
        avr += offsetAverage[i];
      }
      avr = avr / (offsetAverage.length >= 10 ? 10 : offsetAverage.length);
      offset = parseInt(avr);
      offsetButtonText.textContent = offset + "ms";
    }
  }
  offsetDraw(remain);

  offsetPrevInput = offsetInput;

  if (display == 7) {
    window.requestAnimationFrame(offsetUpdate);
  } else {
    offsetAverage = [];
    offsetPrevInput = false;
    offsetInput = false;
  }
};

const offsetRateApply = () => {
  offsetSong.rate(offsetRate);
  offsetSpeedText.textContent = offsetRate + "x";
  visualSyncSpeedText.textContent = offsetRate + "x";
};

const offsetSpeedUp = () => {
  offsetRate = Number((offsetRate + 0.1).toFixed(1));
  if (offsetRate > 2) offsetRate = 2;
  offsetRateApply();
};

const offsetSpeedDown = () => {
  offsetRate = Number((offsetRate - 0.1).toFixed(1));
  if (offsetRate <= 0) offsetRate = 0.1;
  offsetRateApply();
};

const offsetUp = () => {
  offset += 5;
  if (!offset) {
    offsetButtonText.textContent = "TAP";
  } else {
    offsetButtonText.textContent = offset + "ms";
  }
};

const offsetDown = () => {
  offset -= 5;
  if (!offset) {
    offsetButtonText.textContent = "TAP";
  } else {
    offsetButtonText.textContent = offset + "ms";
  }
};

const offsetReset = () => {
  offset = 0;
  offsetButtonText.textContent = "TAP";
  offsetAverage = [];
};

const offsetButtonDown = () => {
  offsetInput = true;
};

const offsetButtonUp = () => {
  offsetInput = false;
};

const visualSyncSetting = () => {
  display = 13;
  document.getElementById("visualSyncContainer").style.display = "flex";
  document.getElementById("visualSyncContainer").classList.add("fadeInAnim");
  document.getElementById("visualSyncValueText").textContent = visualSyncOffset + "ms";

  if (songSelection != -1) {
    const selSong = getSong(songSelection);
    if (selSong) selSong.fade(1, 0, 500);
  } else {
    themeSong.fade(1, 0, 500);
  }
  offsetSong.play();
  offsetSong.fade(0, 1, 500);

  const vsCanvas = document.getElementById("visualSyncCanvas");
  const vsCtx = vsCanvas.getContext("2d", { desynchronized: !loadedVsync });
  const beat = 60 / 110; // offsetSong BPM

  const drawFrame = () => {
    if (display !== 13) return;

    // Compute the audio based seek the same way offsetUpdate does.
    const seek = offsetSong.seek();

    const cycle = beat * 2; // one note every two beats

    // Compute the note progress from a visual seek pulled ahead by visualSyncOffset.
    const visualSeek = seek + (visualSyncOffset / 1000) * offsetRate;
    const visualCyclePos = ((visualSeek % cycle) + cycle) % cycle;
    const visualCycleOffset = visualCyclePos - cycle; // -cycle ~ 0

    const progress = (1 + visualCycleOffset / beat / 2) * 100;
    const safeP = Math.max(Math.min(progress, 100), 0);

    syncCanvasFit(vsCanvas);
    const W = vsCanvas.width;
    const H = vsCanvas.height;

    vsCtx.clearRect(0, 0, W, H);
    vsCtx.fillStyle = "#f5f5f5";
    vsCtx.fillRect(0, 0, W, H);

    const cx = W / 2;
    const cy = H / 2;
    const noteR = H * 0.2;
    const lineW = Math.max(2, noteR * 0.12);

    vsCtx.save();
    vsCtx.translate(cx, cy);

    vsCtx.strokeStyle = "#373737";
    vsCtx.lineWidth = lineW;
    vsCtx.beginPath();
    vsCtx.arc(0, 0, noteR, 1.5 * Math.PI, 1.5 * Math.PI + (safeP / 50) * Math.PI);
    vsCtx.stroke();

    vsCtx.fillStyle = "#373737";
    vsCtx.beginPath();
    vsCtx.arc(0, 0, (noteR / 100) * safeP, 0, 2 * Math.PI);
    vsCtx.fill();

    vsCtx.globalAlpha = (0.2 * Math.min(safeP * 2, 100)) / 100;
    vsCtx.beginPath();
    vsCtx.arc(0, 0, noteR, 0, 2 * Math.PI);
    vsCtx.fill();

    vsCtx.restore();

    visualSyncAnimId = requestAnimationFrame(drawFrame);
  };

  visualSyncAnimId = requestAnimationFrame(drawFrame);
};

const visualSyncUp = () => {
  visualSyncOffset += 10;
  document.getElementById("visualSyncValueText").textContent = visualSyncOffset + "ms";
  document.getElementById("syncButton").textContent = visualSyncOffset + "ms";
};

const visualSyncDown = () => {
  visualSyncOffset -= 10;
  document.getElementById("visualSyncValueText").textContent = visualSyncOffset + "ms";
  document.getElementById("syncButton").textContent = visualSyncOffset + "ms";
};

const visualSyncReset = () => {
  visualSyncOffset = 0;
  document.getElementById("visualSyncValueText").textContent = "0ms";
  document.getElementById("syncButton").textContent = "0ms";
};

const renderMasterVolume = () => {
  const percent = Math.round(settings.sound.volume.master * 100);
  for (let i = 0; i <= 1; i++) {
    document.getElementsByClassName("volumeMaster")[i].value = percent;
    document.getElementsByClassName("volumeMasterValue")[i].value = `${percent}%`;
  }
};

const renderVolumes = () => {
  renderMasterVolume();
  sliderFillAll();
  Howler.volume(settings.sound.volume.master * settings.sound.volume.music);
  intro1video.volume = settings.sound.volume.master * settings.sound.volume.music;
  intro2video.volume = settings.sound.volume.master * settings.sound.volume.music;
};

const volumeControl = createVolumeControl({
  getSettings: () => settings,
  render: renderVolumes,
  keepOpen: ":hover, :focus-within",
  onSaveFailed: () => location.reload(),
});

const rankToggle = () => {
  if (isRankOpened) {
    uiSound.play("back");
    displayClose();
  } else {
    showRank();
  }
};

const changeAlias = async () => {
  const owned = alias.map((_, i) => i).filter((i) => ownedAlias.has(i));
  const { button, choice } = await ask({
    title: aliasSelect,
    buttons: ["OK", cancelText],
    choices: owned.map((i) => alias[i]),
    chosen: owned.indexOf(aliasNum),
  });
  if (button != 0 || choice == -1 || owned[choice] == aliasNum) return;
  loadingOverlayShow();
  try {
    const res = await fetch(`${api}/profile/alias`, {
      method: "PUT",
      credentials: "include",
      body: JSON.stringify({
        value: String(owned[choice]),
      }),
      headers: {
        "Content-Type": "application/json",
      },
    });
    const data = await res.json();
    if (data.result == "success") {
      aliasNum = owned[choice];
      document.getElementById("profileBio").textContent = `| ${alias[aliasNum]}`;
    } else {
      tellError(data.error);
    }
  } catch (error) {
    console.error(`Error occurred.\n${error}`);
    await tellError(error);
    location.reload();
  }
  loadingOverlayHide();
};

const changePicture = async () => {
  const { button } = await ask({ title: pictureMessage, buttons: ["Profile", "Background"] });
  if (button == null) return;
  const input = document.createElement("input");
  input.type = "file";
  input.accept = "image/*";
  input.addEventListener("change", (event) => picLoaded(event, ["picture", "background"][button]));
  input.click();
};

const changeProfile = (e) => {
  if (profileid != username) return;
  if (e == "alias") changeAlias();
  else if (e == "picture") changePicture();
};

const picLoaded = async (e, type) => {
  loadingOverlayShow();
  const file = e.target.files[0];
  if (file.type.indexOf("image") == -1) {
    loadingOverlayHide();
    return iziToast.error({
      title: toastTitles.error,
      message: imageError,
    });
  }
  let payload = new FormData();
  payload.append("img", file);
  fetch(`${api}/profile/${type}`, {
    credentials: "include",
    method: "POST",
    body: payload,
  })
    .then((res) => res.json())
    .then((data) => {
      loadingOverlayHide();
      if (data.result == "failed") {
        iziToast.error({
          title: toastTitles.error,
          message: imageError,
        });
      } else {
        iziToast.success({
          title: toastTitles.success,
        });
        if (type == "background") {
          document.getElementById("profileImageContainer").style.backgroundImage = `url("${data.url}")`;
          if (data.explicit) {
            document.getElementById("profileImageContainer").classList.add("blur");
          } else {
            document.getElementById("profileImageContainer").classList.remove("blur");
          }
        } else {
          document.getElementById("profileImage").src = data.url;
          document.getElementById("profileImage").classList.toggle("blur", Boolean(data.explicit));
          updateProfilePic(data.url, Boolean(data.explicit));
        }
      }
    })
    .catch(() => {
      loadingOverlayHide();
      iziToast.error({
        title: toastTitles.error,
        message: imageError,
      });
    });
};

let scrollTimer = 0;

const scrollEvent = (e) => {
  if (scrollTimer == 0) {
    scrollTimer = 1;
    setTimeout(() => {
      scrollTimer = 0;
    }, 50);
    let delta;
    if (e.deltaY != 0) delta = Math.max(-1, Math.min(1, e.deltaY));
    else delta = Math.max(-1, Math.min(1, e.deltaX));
    if (!settings.input.wheelReverse) delta *= -1;
    if (shiftDown) {
      volumeControl.step(delta == 1);
      uiSound.play("move");
    }
  }
};

const pressShortcut = (action) => {
  const button = document.querySelector(`#selectShortcuts [data-action=${action}]`);
  pressElement(button);
  button.click();
};

document.addEventListener("keydown", (e) => {
  let key = e.key.toLowerCase();
  if (key == "escape") {
    e.preventDefault();
    displayClose();
    return;
  }
  if (key == "shift") {
    shiftDown = true;
  }
  if (display == 1 || display == 6) {
    if (key == "arrowup") {
      e.preventDefault();
      if (songSelection > 0) songSelected(songSelection - 1);
    } else if (key == "arrowdown") {
      e.preventDefault();
      if (songSelection < tracks.length - 1) songSelected(songSelection + 1);
    } else if (key == "tab") {
      e.preventDefault();
      difficultySelected(difficultySelection + 1 == 3 ? 0 : difficultySelection + 1);
      pressElement(document.getElementsByClassName("difficultySelected")[0]);
    } else if (key == "enter") {
      e.preventDefault();
      pressElement(document.getElementsByClassName("songSelected")[0]);
      songSelected(songSelection);
    } else if (key == "f2") {
      e.preventDefault();
      rankToggle();
    } else if (key == "f3") {
      e.preventDefault();
      if (display == 1) pressShortcut("profileScreen");
    } else if (key == "f4" && !e.altKey) {
      e.preventDefault();
      if (display == 1) pressShortcut("optionScreen");
    } else if (key == "/" || key == "?") {
      e.preventDefault();
      medalDescription();
    }
  } else if (display == 2) {
    optionKeydown(e);
  } else if (display == 7) {
    offsetInput = true;
  } else if (display == 13) {
    if (key == "arrowup") {
      e.preventDefault();
      visualSyncOffset++;
    } else if (key == "arrowdown") {
      e.preventDefault();
      visualSyncOffset--;
    }
    document.getElementById("visualSyncValueText").textContent = visualSyncOffset + "ms";
    document.getElementById("syncButton").textContent = visualSyncOffset + "ms";
  } else {
    menuKeydown(e);
  }
});

document.addEventListener("keyup", (e) => {
  let key = e.key.toLowerCase();
  if (display == 7) {
    offsetInput = false;
  }
  if (key == "shift") {
    shiftDown = false;
  }
});

window.addEventListener("resize", initialize);
window.addEventListener("wheel", scrollEvent);

window.addEventListener("blur", () => {
  shiftDown = false;
});

/* ---- Keyboard ----------------------------------------------------------- */

const NAV_ITEMS = {
  0: ["#playCard", "#menuSide .menuSelector, #profilePic, #headerRight [data-action]"],
  3: ["#rankTable [data-action]"],
  4: ["#infoContainer .profileHover"],
  15: ["#profileContainer .editable, #profileBannerContainer [data-action]"],
};
const OPTION_CONTROLS = ".optionSelect, .optionSlider, .optionToggle input, .optionChip input, .optionButton";

const navItems = () => {
  if (loading || document.getElementById("selectInnerContainer").classList.contains("fadeOut")) return [];
  const intro = [...document.querySelectorAll(".introContainer")].find((element) => element.checkVisibility());
  if (intro) return [intro];
  if (!document.getElementById("menuContainer").classList.contains("loaded")) return [];
  const tutorialInformation = document.getElementById("tutorialInformation");
  if (tutorialInformation.checkVisibility()) return [...tutorialInformation.querySelectorAll("[data-action]")];
  return (NAV_ITEMS[display] ?? []).flatMap((selector) => [...document.querySelectorAll(selector)]);
};

const keyNav = createKeyNav({ getItems: navItems, onMove: () => uiSound.play("move") });

const menuKeydown = (e) => {
  if (keyNav.move(e.key)) e.preventDefault();
  else if (e.key == "Enter") {
    e.preventDefault();
    if (!e.repeat) keyNav.press(display == 0);
  }
};

const optionRows = createKeyNav({
  getItems: () =>
    [...document.querySelectorAll(".optionShow .optionRow")].map(
      (row) => row.querySelector(`:is(${OPTION_CONTROLS}):focus`) ?? row.querySelector(OPTION_CONTROLS),
    ),
  onMove: () => uiSound.play("move"),
});

const optionColumns = createKeyNav({
  getItems: () => [
    ...(document.activeElement.closest(".optionShow .optionRow")?.querySelectorAll(OPTION_CONTROLS) ?? []),
  ],
  onMove: () => uiSound.play("move"),
});

const optionKeydown = (e) => {
  const { activeElement } = document;
  const direction = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[e.key];
  if (e.key == "ArrowUp" || e.key == "ArrowDown") {
    e.preventDefault();
    optionRows.step(direction);
  } else if (direction) {
    e.preventDefault();
    if (activeElement.matches(".optionSelect, .optionSlider")) stepSetting(activeElement, direction);
    else optionColumns.step(direction);
  } else if (e.key == "Tab") {
    e.preventDefault();
    const tabs = [...document.getElementsByClassName("optionSelectors")];
    const selected = tabs.findIndex((tab) => tab.matches(".optionSelected"));
    tabs[(selected + (e.shiftKey ? -1 : 1) + tabs.length) % tabs.length].click();
  } else if (e.key == "Enter" && activeElement.matches(".optionButton, input")) {
    e.preventDefault();
    if (!e.repeat) activeElement.click();
  }
};

/* ---- Switching to and from the play screen ------------------------------ */

const playSelectedSong = () => {
  const song = getSong(songSelection);
  if (!song) return;
  const start = () => {
    if (isHidden || getSong(songSelection) != song) return;
    song.play();
    song.fade(0, 1, 500);
  };
  song.stop();
  if (song.state() == "loaded") start();
  else song.once("load", start);
};

const refreshRecords = async () => {
  if (!tracks) return;
  try {
    await loadTrackRecords();
  } catch (error) {
    console.error(`Failed to refresh the records.\n${error}`);
    return;
  }
  updateDetails(songSelection);
  updateRanks();
};

registerScreen({
  show: (state, settled) => {
    isHidden = false;
    clearTimeout(playTimeout);
    clearTimeout(songPlayTimeout);
    if (state) {
      settings = state.settings;
      renderVolumes();
    }
    display = 1;
    document.getElementById("selectInnerContainer").classList.remove("fadeOut");
    backdrop.stay();
    startVisualizer();
    playSelectedSong();
    settled.then(refreshRecords);
  },
  hide: () => {
    isHidden = true;
    songs.forEach((song) => song.stop());
    themeSong.stop();
    profileSong.pause();
    return { state: { settings }, requests: [volumeControl.flush()] };
  },
  back: () => {
    if (display == 0) return false;
    displayClose();
    return true;
  },
});

// Delegated click handlers, keyed by each element's data-action attribute.

const clickActions = {
  changeProfile: (arg) => changeProfile(arg),
  bannerToggle: (arg) => bannerToggle(Number(arg)),
  difficultySelected: (arg) => difficultySelected(Number(arg)),
  displayClose,
  goTutorial: () => leaveTo(`${url}/tutorial`),
  hitSoundPreview,
  infoScreen,
  intro1skip,
  intro2skip,
  logout,
  medalDescription,
  menuSelected: (arg) => menuSelected(Number(arg)),
  noop: () => {},
  offsetDown,
  offsetReset,
  offsetSetting,
  offsetSpeedDown,
  offsetSpeedUp,
  offsetUp,
  optionScreen,
  optionSelect: (arg) => optionSelect(Number(arg)),
  profileScreen,
  rankToggle,
  showProfile: (arg) => showProfile(arg),
  showProfileBackground: (arg, event) => showProfileBackground(event),
  songSelected: (arg) => songSelected(Number(arg)),
  sortSelected: (arg) => sortSelected(Number(arg)),
  textDisabled,
  autoPlayToggled,
  tutorialSkip,
  visualSyncDown,
  visualSyncReset,
  visualSyncSetting,
  visualSyncUp,
  warningSkip,
};

const SELECT_ACTIONS = [
  "changeProfile",
  "bannerToggle",
  "goTutorial",
  "logout",
  "menuSelected",
  "offsetSetting",
  "optionSelect",
  "profileScreen",
  "showProfile",
  "tutorialSkip",
  "visualSyncSetting",
];
const SELF_SOUNDING_ACTIONS = [
  "autoPlayToggled",
  "difficultySelected",
  "hitSoundPreview",
  "medalDescription",
  "rankToggle",
  "songSelected",
  "textDisabled",
];
const HOVER_ACTIONS = new Set([...SELECT_ACTIONS, ...SELF_SOUNDING_ACTIONS, "sortSelected"]);
const SILENT =
  "#header [data-action], .iconKey, .optionSelected, .sortText.selected, .difficultySelected, .editable:not(.clickable)";

// The offset and sync screens play a metronome to tap along to.
const isCalibrating = () => display == 7 || display == 13;

const playClickSound = (target) => {
  const { action } = target.dataset;
  if (isCalibrating() || target.matches(SILENT)) return;
  if (SELECT_ACTIONS.includes(action)) uiSound.play("select");
  else if (action == "sortSelected") uiSound.play("move");
};

uiSound.watchHover((target) => {
  const element = target.closest("[data-action]");
  if (!element || isCalibrating() || element.matches(SILENT)) return null;
  return HOVER_ACTIONS.has(element.dataset.action) ? element : null;
});

const playSettingSound = ({ type }, target) => {
  if (target.dataset.setting == "hitSound") return;
  if (target.type == "range") {
    if (type == "input") uiSound.play("move");
  } else if (type == "change") {
    if (target.type == "checkbox") uiSound.play(target.checked ? "on" : "off");
    else uiSound.play("move");
  }
};

// data-arg is always a string, so numeric actions convert it with Number();
// otherwise e.g. sortSelected would receive "0" instead of 0.
document.addEventListener("click", (event) => {
  const target = event.target.closest("[data-action]");
  if (!target) return;
  const action = clickActions[target.dataset.action];
  if (!action) return;
  playClickSound(target);
  action(target.dataset.arg, event);
});

// range inputs fire "input", selects and checkboxes fire "change" -- listen for both.
const handleSettingChange = (event) => {
  const target = event.target.closest("[data-setting]");
  if (!target) return;
  settingChanged(target, target.dataset.setting);
  playSettingSound(event, target);
  if (target.type == "range") sliderFill(target);
};
document.addEventListener("input", handleSettingChange);
document.addEventListener("change", handleSettingChange);

const wheelSteps = new WeakMap();
const selectChangeTimers = new WeakMap();
let wheelGestureReverse;
let wheelGestureTimer;

const wheelReversed = () => {
  wheelGestureReverse ??= Boolean(settings.input?.wheelReverse);
  clearTimeout(wheelGestureTimer);
  wheelGestureTimer = setTimeout(() => {
    wheelGestureReverse = undefined;
  }, 300);
  return wheelGestureReverse;
};

const wheelStepCount = (target, e) => {
  let delta = e.deltaY || e.deltaX;
  if (e.deltaMode == 1) delta *= 40;
  else if (e.deltaMode == 2) delta *= 800;
  if (Math.abs(delta) >= 50) {
    wheelSteps.set(target, 0);
    return Math.sign(delta);
  }
  const total = (wheelSteps.get(target) || 0) + delta;
  const steps = Math.trunc(total / 50);
  wheelSteps.set(target, total - steps * 50);
  return steps;
};

const stepSetting = (target, count) => {
  if (target.type == "range") {
    const step = Number(target.dataset.wheelStep || target.step || 1);
    const before = target.value;
    target.value = Number(target.value) + count * step;
    if (target.value == before) return;
    target.dispatchEvent(new Event("input", { bubbles: true }));
    target.dispatchEvent(new Event("change", { bubbles: true }));
    return;
  }
  const options = [...target.options].filter((option) => !option.disabled);
  const index = options.indexOf(target.selectedOptions[0]);
  const next = options[Math.max(0, Math.min(options.length - 1, index + count))];
  if (!next || next.selected) return;
  next.selected = true;
  if (target.dataset.change) {
    clearTimeout(selectChangeTimers.get(target));
    selectChangeTimers.set(
      target,
      setTimeout(() => target.dispatchEvent(new Event("change", { bubbles: true })), 600),
    );
  } else {
    target.dispatchEvent(new Event("change", { bubbles: true }));
  }
};

const optionWheel = (e) => {
  const target = e.target.closest(".optionSlider, .optionSelect, #trackModsRate");
  if (!target || target.disabled || e.ctrlKey) return;
  e.preventDefault();
  e.stopPropagation();
  const reversed = wheelReversed();
  let steps = wheelStepCount(target, e);
  if (steps == 0) return;
  if (reversed) steps *= -1;
  if (target.type == "range") {
    stepSetting(target, -steps);
    return;
  }
  if (target.type == "number") {
    const step = Number(target.step || 1);
    const value = Math.round((Number(target.value) - steps * step) * 10) / 10;
    const next = Math.min(Number(target.max), Math.max(Number(target.min), value));
    if (next == Number(target.value)) return;
    target.value = next;
    target.dispatchEvent(new Event("change", { bubbles: true }));
    return;
  }
  stepSetting(target, steps);
};
document.addEventListener("wheel", optionWheel, { passive: false });

const optionValueCommit = (input) => {
  const slider = input.previousElementSibling;
  const value = parseFloat(input.value);
  if (!isNaN(value)) slider.value = Math.round(value * Number(input.dataset.scale || 1));
  slider.dispatchEvent(new Event("input", { bubbles: true }));
  slider.dispatchEvent(new Event("change", { bubbles: true }));
};

document.querySelectorAll(".optionSlider + .optionValue").forEach((input) => {
  input.addEventListener("focus", () => {
    input.dataset.before = input.value;
    const value = parseFloat(input.value);
    if (!isNaN(value)) input.value = value;
    input.select();
  });
  input.addEventListener("blur", () => optionValueCommit(input));
  input.addEventListener("keydown", (e) => {
    e.stopPropagation();
    if (e.key == "Enter") {
      input.blur();
    } else if (e.key == "Escape") {
      input.value = input.dataset.before;
      input.blur();
    }
  });
});

// Selects whose handler needs the element itself, not just its value.
const changeActions = { langChanged, rateChanged };
document.addEventListener("change", (event) => {
  const target = event.target.closest("[data-change]");
  if (!target) return;
  const action = changeActions[target.dataset.change];
  if (action) action(target);
});

document.getElementById("offsetTapButton").addEventListener("mousedown", offsetButtonDown);
document.getElementById("offsetTapButton").addEventListener("mouseup", offsetButtonUp);

/**
 * Fetch the images of the panels that have not been opened yet.
 *
 * Serial and in document order: the menu icons come first in the markup, and a
 * one-at-a-time queue keeps this off the track and album requests.
 */
const warmDeferredImages = () => {
  const urls = [];
  const seen = new Set();
  for (const img of document.querySelectorAll('img[loading="lazy"]')) {
    const src = img.getAttribute("src");
    if (src && !seen.has(src)) {
      seen.add(src);
      urls.push(src);
    }
  }

  let i = 0;
  const next = () => {
    if (i >= urls.length) return;
    const img = new Image();
    img.onload = next;
    img.onerror = next;
    img.src = urls[i++];
  };
  next();
};

// load can be held up indefinitely by one slow CDN resource, so cap the wait.
let warmScheduled = false;
const scheduleWarm = () => {
  if (warmScheduled) return;
  warmScheduled = true;
  if (window.requestIdleCallback) {
    requestIdleCallback(warmDeferredImages, { timeout: 5000 });
  } else {
    setTimeout(warmDeferredImages, 1000);
  }
};
window.addEventListener("load", scheduleWarm);
setTimeout(scheduleWarm, 10000);

document.addEventListener("contextmenu", (event) => event.preventDefault());
document.addEventListener("dragstart", (event) => event.preventDefault());
document.addEventListener("selectstart", (event) => {
  if (event.target.closest?.("input")) return;
  event.preventDefault();
});
