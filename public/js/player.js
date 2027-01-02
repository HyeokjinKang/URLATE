/* global Pace, Howler, Howl, url, cdn, api, lang, confirmExit, tutorialSkipText, cancelText, clientVersion, recordi18n, toastTitles */
import { saveSettings, renderVolume, createVolumeControl } from "../modules/settings.js";
import { ask, tellError, setDialogSound } from "../modules/dialog.js";
import { createKeyNav } from "../modules/keyNav.js";
import { createUiSound } from "../modules/uiSound.js";
import { revealResult } from "../modules/resultReveal.js";
import { drawTimingGraph } from "../modules/timingGraph.js";
import { escapeHtml } from "../modules/utils.js";
import {
  shellPage,
  registerScreen,
  screenReady,
  screenState,
  prepareScreen,
  cancelScreen,
  openScreen,
  leaveTo,
} from "../modules/screens.js";

let upperBound,
  lowerBound,
  isOffscreen,
  numberWithCommas,
  easeOutQuad,
  judgeTiming,
  judgeReleaseTiming,
  judgeWheelTiming,
  holdTickCount,
  msToFrames,
  PRESS_WINDOW_FRAMES,
  RELEASE_LATE_FRAMES,
  hitSoundSrc,
  holdTickSoundSrc;
const mode = document.body.dataset.mode;
const query = new URLSearchParams(window.location.search);
const autoPlay = mode == "play" ? localStorage.autoPlay == "true" : mode == "test" && query.get("auto") == "1";
let Factory, Updater, Renderer, createGameAutoPlay;
let parsePattern, Timing;
let CursorSweep, firstHit;
const modulesReady = (async () => {
  try {
    const [utils, factory, updater, renderer, patternModule, sweepModule, autoplay] = await Promise.all([
      import("../modules/utils.js"),
      import("../modules/factory.js"),
      import("../modules/updater.js"),
      import("../modules/renderer.js"),
      import("../modules/pattern.js"),
      import("../modules/sweep.js"),
      autoPlay ? import(`../modules/autoplay.js${new URL(import.meta.url).search}`) : null,
    ]);

    ({
      upperBound,
      lowerBound,
      isOffscreen,
      numberWithCommas,
      easeOutQuad,
      judgeTiming,
      judgeReleaseTiming,
      judgeWheelTiming,
      holdTickCount,
      msToFrames,
      PRESS_WINDOW_FRAMES,
      RELEASE_LATE_FRAMES,
      hitSoundSrc,
      holdTickSoundSrc,
    } = utils);
    Factory = factory.default;
    Updater = updater.default;
    Renderer = renderer.default;
    createGameAutoPlay = autoplay?.createGameAutoPlay;
    ({ parsePattern, Timing } = patternModule);
    ({ CursorSweep, firstHit } = sweepModule);
    cursorSweep = new CursorSweep();
  } catch (err) {
    console.error("Error occurred while loading modules: ", err);
  }
})();

const menuContainer = document.getElementById("menuContainer");
const canvasContainer = document.getElementById("canvasContainer");
const floatingArrowContainer = document.getElementById("floatingArrowContainer");
const floatingResultContainer = document.getElementById("floatingResultContainer");
const scoreContainer = document.getElementById("scoreContainer");
const blackOverlayContainer = document.getElementById("blackOverlayContainer");
const colorOverlayContainer = document.getElementById("colorOverlayContainer");
const floatingResumeContainer = document.getElementById("floatingResumeContainer");
const volumeMasterValue = document.getElementById("volumeMasterValue");
const canvas = document.getElementById("componentCanvas");
let ctx;
const timingCanvas = document.getElementById("timingCanvas");
const timingCtx = timingCanvas.getContext("2d");
const volumeMasterInput = document.getElementsByClassName("volumeMaster")[0];
const medals = Array.from(document.getElementsByClassName("medal"));
let Draw;
let pattern = {};
let background = null;
let patternBackup = {};
let patternHash = null;
let patternLength = 0;
let difficultyNames = ["EZ", "MID", "HARD"];
let settings, sync, visualSync, song, tracks, pixelRatio, offset, speed;
let timing = null;
let clickParticles = [];
let destroyParticles = [];
let judgeParticles = [];
let createdBullets = new Set([]);
let destroyedBullets = new Set([]);
let explodingBullets = new Set([]);
let destroyedNotes = new Set([]);
let grabbedNotes = new Set([]);
let holdTicks = new Map();
let missedNotes = new Set();
let noteMaxDuration = 0;
let endBeat = null;
let mouseX = 0,
  mouseY = 0;
let score = 0,
  combo = 0,
  maxCombo = 0;
let perfect = 0;
let great = 0;
let good = 0;
let bad = 0;
let miss = 0;
let bullet = 0; // miss and bullet are tracked separately
let mouseClicked = false;
let menuAllowed = false;
let mouseClickedMs = -1;
let frameCounterMs = 0;
let isMenuOpened = false;
let isResultShowing = false;
let reveal;
let resultMs = 0;
const FPS_INTERVAL_MS = 500;
let frameCount = 0;
let fps = 0;
let missPoint = [];
let timingHits = [];
let sens = 1,
  skin,
  inputMode,
  judgeSkin;
let comboAlert = false,
  comboCount = 50;
let comboAlertMs = 0,
  comboAlertCount = 0;
let frameCounter;
let load = 0;
let fileName = mode == "tutorial" ? "tutorial" : "";
let paceLoaded = 0;
let shiftDown = false;
let currentTriggerIndex = 0;
let nowSpeed = 1;
let tick, holdTick;
const uiSound = createUiSound(() => settings);
setDialogSound(uiSound.play);
let resultEffect = new Howl({
  src: [`${cdn}/tracks/result.mp3`],
  autoplay: false,
  loop: false,
});
let isPaused = false;
let pauseCount = 0;
let isReadyToStart = false;
let isStarted = false;
let pointerUnlockedMs = 0;
let resumeX = 0,
  resumeY = 0;
const pointerLockSupported = "requestPointerLock" in canvas;
let rate = 1;
let record = [];
let recordStartMs = 0;
let playId = null;
let playStarting = Promise.resolve();
let keyInput = [];
let keyInputMemory = 0;
let keyInputTime = 0;
let keyPressing = {};
let pressingKeys = new Map();
let medal = 1;
let newRecordTime = 0;
let effectMs = 0;
let effectNum = -1;
let globalAlpha = 1;
let canvasW = 0,
  canvasH = 0,
  canvasOW = 0,
  canvasOH = 0;
const FONT_STACK = "Montserrat, Pretendard Variable, Pretendard";
let UIFontNormal = "",
  UIFontItalic = "";
const albumImg = new Image();
let auto = null;
let cursorSweep = null;

const loadSettings = async () => {
  const state = await screenState();
  if (state) return state.settings;
  const res = await fetch(`${api}/user`, {
    method: "GET",
    credentials: "include",
  });
  const data = await res.json();
  return data.result == "success" ? JSON.parse(data.user.settings) : null;
};

document.addEventListener("DOMContentLoaded", () => {
  loadSettings()
    .then(async (loadedSettings) => {
      await modulesReady;
      if (!loadedSettings) {
        leaveTo("/logout");
        return;
      }
      settings = loadedSettings;
      initialize(true);
      settingApply();
    })
    .catch((error) => {
      tellError(error);
      console.error(`Error occurred.\n${error}`);
    });
});

const tracksReady =
  mode == "tutorial"
    ? Promise.resolve([])
    : fetch(`${api}/tracks`, { method: "GET", credentials: "include" })
        .then((res) => res.json())
        .then((data) => {
          if (data.result == "success") return data.tracks;
          throw new Error("Failed to load song list.");
        });

const calcBeats = (seek = song.seek() * 1000) => Number(timing.beatAt(seek - (offset + sync)).toPrecision(10));

/** Older events have an unusable clock or outlived a stall, so they count as happening now. */
const MAX_INPUT_DELAY_MS = 100;

/** Time an input event was created, on the performance.now() clock. */
const inputTime = (event) => {
  const now = performance.now();
  const delay = now - event.timeStamp;
  return delay > 0 && delay <= MAX_INPUT_DELAY_MS ? event.timeStamp : now;
};

/** Song position in ms at a recent performance.now() time. */
const seekAt = (time) => {
  const seekMs = song.seek() * 1000;
  return song.playing() ? Math.max(0, seekMs - (performance.now() - time) * rate) : seekMs;
};

const framesFrom = (target, beats) => msToFrames((timing.msAt(beats) - timing.msAt(target)) / rate);

const initialize = (isFirstCalled) => {
  ctx ??= canvas.getContext("2d", { desynchronized: !(settings.display.vsync ?? true) });
  canvasW = (window.innerWidth * pixelRatio * settings.display.canvasRes) / 100;
  canvasH = (window.innerHeight * pixelRatio * settings.display.canvasRes) / 100;
  canvas.width = canvasW;
  canvas.height = canvasH;
  UIFontNormal = `500 ${canvasH / 30}px ${FONT_STACK}`;
  UIFontItalic = `italic 600 ${canvasH / 40}px ${FONT_STACK}`;

  if (Draw) Draw.setSize({ canvasW, canvasH });

  canvasOW = canvas.offsetWidth;
  canvasOH = canvas.offsetHeight;

  if (autoPlay) {
    auto ??= startAutoPlay();
    auto.setScale(autoScale());
  }

  timingCanvas.width = timingCanvas.offsetWidth * pixelRatio;
  timingCanvas.height = timingCanvas.offsetHeight * pixelRatio;
  if (isResultShowing) drawTiming();
  if (mode == "play") rate = Math.min(2, Math.max(0.5, Number(localStorage.rate) || 1));
  else if (mode == "test") rate = parseFloat(query.get("rate")) || 1;

  if (isFirstCalled) {
    Promise.all([loadPatternData(), tracksReady])
      .then(([data, trackList]) => {
        tracks = trackList;
        applyPattern(data);
      })
      .catch(async (error) => {
        screenReady();
        await tellError(error);
        if (mode == "play") openScreen("game");
      });
  }
};

const loadPatternData = () => {
  if (mode == "test") return Promise.resolve(localStorage.pattern);
  const path =
    mode == "tutorial"
      ? `tutorial/0_${lang}.json`
      : `${localStorage.songName}/${localStorage.difficultySelection}.json`;
  return fetch(`${cdn}/URLATE-patterns/${path}`)
    .then((res) => res.text())
    .then(async (text) => {
      patternHash = await sha256Hex(text);
      return text;
    });
};

const sha256Hex = async (text) => {
  if (!crypto.subtle) return null;
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, "0")).join("");
};

const setText = (id, text) => {
  document.getElementById(id).textContent = text;
};

const albumUrl = (name) => `url("${cdn}/albums/${settings.display.albumRes}/${name}.webp")`;

const applyPattern = (data) => {
  patternBackup = parsePattern(data);
  pattern = structuredClone(patternBackup);
  patternLength = pattern.patterns.length;

  noteMaxDuration = 0;
  for (const note of pattern.patterns) {
    if (note.duration && note.duration > noteMaxDuration) {
      noteMaxDuration = note.duration;
    }
  }
  noteMaxDuration += 4;

  const findEnd = pattern.triggers.find((t) => t.value == 6);
  endBeat = findEnd ? findEnd.beat : null;
  timing = new Timing(pattern);

  offset = pattern.information.offset;
  speed = pattern.information.speed;
  nowSpeed = pattern.information.speed;
  currentTriggerIndex = 0;

  setText("artist", pattern.information.producer);
  setText("scoreArtist", pattern.information.producer);
  setText("authorNamespace", pattern.information.author);

  if (mode == "play") {
    setText("scoreDifficultyNum", localStorage.difficulty);
    setText("scoreDifficultyName", difficultyNames[localStorage.difficultySelection]);
    setText("albumDifficulty", difficultyNames[localStorage.difficultySelection]);
    setText("albumDifficultyNum", localStorage.difficulty);
  } else if (mode == "tutorial") {
    setText("scoreDifficultyNum", "Tutorial");
    setText("scoreDifficultyName", "Mode");
    setText("albumDifficulty", "Tutorial");
    setText("albumDifficultyNum", "Mode");
    setText("scoreTitle", "Tutorial");
    setText("title", "Tutorial");
  }

  if (mode != "tutorial") {
    setText("authorComment", pattern.information.comment);
    fetch(`${api}/profilePic/${encodeURIComponent(pattern.information.author)}`)
      .then((res) => res.json())
      .then((data) => {
        if (data.picture) document.getElementById("authorIcon").src = data.picture;
      })
      .catch((error) => {
        console.error(`Failed to load the author picture.\n${error}`);
      });
    if (mode == "test") background = query.get("background");
    const track = tracks.find((t) => t.name == pattern.information.track);
    if (track) {
      const title = settings.general.detailLang == "original" ? track.originalName : track.name;
      setText("scoreTitle", title);
      setText("title", title);
      fileName = track.fileName;
    }
  }

  document.getElementById("albumContainer").style.backgroundImage = albumUrl(fileName);
  document.getElementById("canvasBackground").style.backgroundImage = albumUrl(
    background === "0" ? "urlate" : fileName,
  );
  document.getElementById("scoreBackground").style.backgroundImage = albumUrl(fileName);
  document.getElementById("scoreAlbum").style.backgroundImage = albumUrl(fileName);
  albumImg.src = `${cdn}/albums/${settings.display.albumRes}/${fileName}.webp`;
  albumImg
    .decode()
    .catch(() => {})
    .then(screenReady);

  fetch(`${cdn}/skins/${settings.game.skin}.json`)
    .then((res) => res.json())
    .then((data) => {
      skin = data;
      Draw = new Renderer(ctx, { canvasW, canvasH, cursorZoom: settings.game.size }, skin);
    })
    .catch((error) => {
      tellError(error);
      console.error(`Error occurred.\n${error}`);
    });
  song = new Howl({
    src: `${cdn}/tracks/${mode == "tutorial" ? "192kbps" : settings.sound.res}/${fileName}.ogg`,
    format: ["ogg"],
    autoplay: false,
    loop: false,
    onend: () => {
      calculateResult();
    },
    onloaderror: (_, error) => {
      tellError(error);
      console.error(`Error occurred.\n${error}`);
    },
    onload: () => {
      Howler.autoSuspend = false;
      Howler.volume(settings.sound.volume.master);
      song.volume(settings.sound.volume.music);
      song.rate(rate);
      if (load == 1) {
        doneLoading();
      }
      load++;
    },
  });
};

const settingApply = () => {
  uiSound.load();
  tick = new Howl({
    src: [hitSoundSrc(settings.sound.hitSound)],
    volume: settings.sound.volume.hitSound,
  });
  holdTick = new Howl({
    src: [holdTickSoundSrc(settings.sound.hitSound)],
    volume: settings.sound.volume.hitSound,
  });
  resultEffect.volume(settings.sound.volume.effect);
  sync = settings.sound.offset;
  visualSync = settings.display.offset ?? 0;
  document.getElementById("loadingContainer").style.opacity = 1;
  document.getElementById("canvasBackground").style.opacity = 1;
  sens = settings.input.sens;
  inputMode = settings.input.keys;
  comboAlert = settings.game.comboAlert;
  comboCount = settings.game.comboCount;
  judgeSkin = settings.game.judgeSkin;
  frameCounter = settings.game.counter;
  renderVolume(volumeMasterInput, volumeMasterValue, settings.sound.volume.master);
};

const playSong = () => {
  if (!recordStartMs) {
    recordStartMs = performance.now();
    resetCursorTrack();
    startPlaySession();
  }
  song.play();
};

/* ---- Play session ------------------------------------------------------- */

const PLAY_ACK_MS = 3000;

const gameSocket = mode == "play" && !autoPlay ? shellPage.then((shell) => shell.socket) : Promise.resolve(null);

const emitPlayWithAck = async (event, data) => {
  const socket = await gameSocket;
  if (!socket?.connected) return null;
  try {
    return await socket.timeout(PLAY_ACK_MS).emitWithAck(event, data);
  } catch {
    return null;
  }
};

const emitPlay = (event) => {
  const id = playId;
  if (!id) return;
  gameSocket.then((socket) => socket?.emit(event, { playId: id }));
};

const startPlaySession = () => {
  playId = null;
  if (mode != "play" || autoPlay) return;
  playStarting = emitPlayWithAck("play:start", {
    fileName,
    difficultySelection: Number(localStorage.difficultySelection) + 1,
    rate,
  }).then((response) => {
    playId = response?.ok ? response.playId : null;
  });
};

const endPlaySession = async () => {
  await playStarting;
  const id = playId;
  if (id) await emitPlayWithAck("play:end", { playId: id });
  return id;
};

/** Must match MAX_PAUSES in URLATE-v3l-backend src/replay-check.ts. */
const MAX_PAUSES = 5;

const pauseLimited = mode == "play" && !autoPlay;

const isResumeBlocked = () => pauseLimited && pauseCount > MAX_PAUSES;

const updatePauseLimit = () => {
  if (!pauseLimited) return;
  const resumeButton = document.getElementById("resume");
  resumeButton.classList.toggle("disabled", isResumeBlocked());
  resumeButton.querySelector(".resumeCount").textContent =
    ` (${Math.max(MAX_PAUSES - pauseCount + 1, 0)}/${MAX_PAUSES})`;
  document.getElementById("menuPauseLimit").style.display = "block";
};

const markPaused = () => {
  if (!song.playing()) return;
  pauseCount++;
  updatePauseLimit();
  logEvent("pause");
  emitPlay("play:pause");
};

/* ---- Replay log --------------------------------------------------------- */

const REPLAY_VERSION = 2;

const roundTo = (value, digits) => Number(value.toFixed(digits));

/** Event row: [seekMs, wallMs, kind, index, mouseX, mouseY, judge, key]. index is -1 when no note or bullet applies. */
const logEvent = (
  kind,
  index = -1,
  judge = "",
  key = "",
  seekMs = song.seek() * 1000,
  cursor = { x: mouseX, y: mouseY },
) => {
  record.push([
    roundTo(seekMs, 2),
    roundTo(performance.now() - recordStartMs, 1),
    kind,
    index,
    roundTo(cursor.x, 2),
    roundTo(cursor.y, 2),
    judge,
    key == null ? "" : String(key),
  ]);
};

const replayLog = () => ({
  v: REPLAY_VERSION,
  client: clientVersion,
  settings: {
    soundOffset: sync,
    displayOffset: visualSync,
    sens,
    inputKeys: inputMode,
    mouse: settings.input.mouse,
    rawInput: settings.input.rawInput ?? false,
    canvasWidth: canvasOW,
    canvasHeight: canvasOH,
    pixelRatio,
    canvasRes: settings.display.canvasRes,
    songMs: roundTo(song.duration() * 1000, 0),
    patternHash,
  },
  events: record,
  cursor: encodeCursorTrack(),
});

/* ---- Cursor track ------------------------------------------------------- */

const CURSOR_HZ = 30;
const CURSOR_INTERVAL_MS = 1000 / CURSOR_HZ;
const CURSOR_SCALE = 10;
const CURSOR_STRIDE = 4;

let cursorTrack = new Int32Array(0);
let cursorSamples = 0;
let nextCursorSampleMs = 0;

const resetCursorTrack = () => {
  const playMs = (song.duration() * 1000) / rate;
  const capacity = (Math.ceil(playMs / CURSOR_INTERVAL_MS) + CURSOR_HZ * 10) * CURSOR_STRIDE;
  if (cursorTrack.length < capacity) cursorTrack = new Int32Array(capacity);
  cursorSamples = 0;
  nextCursorSampleMs = 0;
};

const sampleCursor = (songMs) => {
  const wallMs = performance.now() - recordStartMs;
  if (wallMs < nextCursorSampleMs) return;
  nextCursorSampleMs = (Math.floor(wallMs / CURSOR_INTERVAL_MS) + 1) * CURSOR_INTERVAL_MS;
  let offset = cursorSamples * CURSOR_STRIDE;
  if (offset + CURSOR_STRIDE > cursorTrack.length) {
    const grown = new Int32Array(cursorTrack.length * 2 + CURSOR_STRIDE * CURSOR_HZ * 10);
    grown.set(cursorTrack);
    cursorTrack = grown;
  }
  cursorTrack[offset++] = Math.round(wallMs);
  cursorTrack[offset++] = Math.round(songMs);
  cursorTrack[offset++] = Math.round(mouseX * CURSOR_SCALE);
  cursorTrack[offset] = Math.round(mouseY * CURSOR_SCALE);
  cursorSamples++;
};

/**
 * Cursor positions sampled at most once per 1/hz second of wall time while the song plays.
 * data is flat [wallMs, seekMs, x, y, ...] per sample, each value stored as the difference from the previous sample
 * (the first from 0). x and y are mouseX and mouseY multiplied by scale.
 */
const encodeCursorTrack = () => {
  const length = cursorSamples * CURSOR_STRIDE;
  const data = new Array(length);
  for (let i = 0; i < length; i++) {
    data[i] = i < CURSOR_STRIDE ? cursorTrack[i] : cursorTrack[i] - cursorTrack[i - CURSOR_STRIDE];
  }
  return { hz: CURSOR_HZ, scale: CURSOR_SCALE, data };
};

const eraseCnt = () => {
  ctx.clearRect(0, 0, canvasW, canvasH);
};

const destroyAll = (beat) => {
  const end = upperBound(pattern.bullets, beat);
  for (let j = 0; j < end; j++) {
    if (!destroyedBullets.has(j)) {
      explodingBullets.add(j);
      destroyedBullets.add(j);
    }
  }
};

const cntRender = () => {
  requestAnimationFrame(cntRender);
  try {
    if (!Draw) return;
    const now = Date.now();
    const songMs = song.seek() * 1000;
    const seekMs = songMs + visualSync;
    const beats = calcBeats(seekMs);

    if (window.devicePixelRatio != pixelRatio) {
      pixelRatio = window.devicePixelRatio;
      initialize(false);
    }

    eraseCnt();
    explodingBullets.clear();
    ctx.globalAlpha = 1;

    if (isResultShowing) {
      if (resultMs == 0) {
        resultMs = now;
      }
    }

    if (resultMs != 0 && resultMs + 500 <= now) return;

    if (auto && song.playing()) auto.step(beats, { x: mouseX, y: mouseY });
    if (recordStartMs && !isPaused && song.playing()) sampleCursor(songMs);
    sweepBullets(performance.now(), songMs);

    if (comboAlert) Draw.comboAlert(comboAlertCount, comboAlertMs);

    ctx.lineWidth = 5;

    const renderTexts = [];

    while (currentTriggerIndex < pattern.triggers.length && pattern.triggers[currentTriggerIndex].beat <= beats) {
      const trigger = pattern.triggers[currentTriggerIndex];
      if (trigger.value == 0) {
        if (!destroyedBullets.has(trigger.num)) {
          explodingBullets.add(trigger.num);
          destroyedBullets.add(trigger.num);
        }
      } else if (trigger.value == 1) {
        destroyAll(trigger.beat);
      } else if (trigger.value == 6) {
        calculateResult();
      }
      currentTriggerIndex++;
    }

    globalAlpha = timing.opacityAt(beats);
    nowSpeed = timing.speedAt(beats);

    // Text triggers have a duration, so search around the current beat
    let textEnd = upperBound(pattern.triggers, beats);
    let textStart = lowerBound(pattern.triggers, beats - 32);
    for (let i = textStart; i < textEnd; i++) {
      if (pattern.triggers[i].value == 5) {
        if (pattern.triggers[i].beat <= beats && beats <= pattern.triggers[i].beat + pattern.triggers[i].duration) {
          renderTexts.push(pattern.triggers[i]);
        }
      }
    }

    ctx.globalAlpha = globalAlpha;

    for (let textObj of renderTexts) Draw.triggerText(textObj);

    let renderDuration = 5 / speed;

    let start = lowerBound(pattern.patterns, beats - noteMaxDuration);
    let end = upperBound(pattern.patterns, beats + renderDuration);
    const _noteState = {
      progress: 0,
      tailProgress: 0,
      endProgress: 0,
      globalAlpha,
      isGrabbed: false,
    };
    for (let i = end - 1; i >= start; i--) {
      Updater.noteProgress(pattern.patterns[i], beats, speed, _noteState);
      if ((!destroyedNotes.has(i) || missedNotes.has(i)) && _noteState.progress > 100) {
        _noteState.progress = 100 + (framesFrom(pattern.patterns[i].beat, beats) / PRESS_WINDOW_FRAMES) * 30;
      }
      if (grabbedNotes.has(i) && _noteState.endProgress > 100) {
        const note = pattern.patterns[i];
        _noteState.endProgress = 100 + (framesFrom(note.beat + note.duration, beats) / RELEASE_LATE_FRAMES) * 30;
      }
      _noteState.globalAlpha = globalAlpha;
      _noteState.isGrabbed = grabbedNotes.has(i);

      Draw.note(pattern.patterns[i], _noteState);

      if (
        framesFrom(pattern.patterns[i].beat, beats) > PRESS_WINDOW_FRAMES &&
        !destroyedNotes.has(i) &&
        (pattern.patterns[i].value == 2 ? !(grabbedNotes.has(i) || grabbedNotes.has(`${i}!`)) : true)
      ) {
        missedNotes.add(i);
        calculateScore("miss", i, true);
        judgeParticles.push(Factory.createJudge(pattern.patterns[i].x, pattern.patterns[i].y, judgeSkin, "Miss"));
        miss += pattern.patterns[i].value == 2 ? 2 : 1;
        showOverlay();
        missPoint.push({ ms: seekMs, isBullet: false });
        logEvent("miss", i, "Miss");
        keyInput.push({ judge: "Miss", key: "-", time: now });
      }
    }
    for (const i of holdTicks.keys()) {
      const note = pattern.patterns[i];
      if (framesFrom(note.beat + note.duration, beats) > RELEASE_LATE_FRAMES) releaseHoldNote(i, "Bad", beats);
      else advanceHoldTicks(i, beats);
    }
    start = lowerBound(pattern.bullets, beats - 32);
    end = upperBound(pattern.bullets, beats);
    for (let i = start; i < end; i++) {
      if (!destroyedBullets.has(i) || explodingBullets.has(i)) {
        const bullet = pattern.bullets[i];

        const pos = Updater.bulletPos(bullet, beats, timing);

        if (!createdBullets.has(i) || explodingBullets.has(i)) {
          destroyParticles.push(...Factory.createExplosions(pos.x, pos.y));
          if (explodingBullets.has(i)) continue;
        }
        createdBullets.add(i);
        if (isOffscreen(pos.x, pos.y)) continue;

        Draw.bullet(pos);
      }
    }

    if (frameCounter) {
      const frameMs = performance.now();
      if (frameCounterMs == 0) frameCounterMs = frameMs;
      else frameCount++;
      const elapsed = frameMs - frameCounterMs;
      if (elapsed >= FPS_INTERVAL_MS) {
        if (elapsed < FPS_INTERVAL_MS * 4) fps = Math.round((frameCount * 1000) / elapsed);
        frameCount = 0;
        frameCounterMs = frameMs;
      }
    }

    if (keyInput.length > 0 && keyInputMemory != keyInput.length) {
      if (keyInput.length > 12) {
        keyInput.splice(0, keyInput.length - 12);
      }
      keyInputMemory = keyInput.length;
      keyInputTime = now;
    }

    let percentage = 0;
    if (endBeat !== null) percentage = Math.min(1, beats / endBeat);
    else percentage = seekMs / (song.duration() * 1000);

    Updater.particles(destroyParticles);
    Updater.particles(clickParticles);
    Updater.particles(judgeParticles, settings.game.applyJudge);

    Draw.explosions(destroyParticles);
    for (const [i, hold] of holdTicks) {
      const note = pattern.patterns[i];
      Updater.holdMotes(hold);
      hold.x = note.x;
      hold.y = note.y;
      hold.judgeSkin = judgeSkin;
      hold.heldBeats = beats - note.beat;
      Draw.holdEffect(hold);
    }
    Draw.clickEffects(clickParticles);
    Draw.judges(judgeParticles);

    Draw.keyInputUI(keyInput, keyInputTime);
    Draw.scorePanelUI(
      { score, combo, difficulty: mode == "play" ? Number(localStorage.difficultySelection) : 3 },
      albumImg,
    );
    Draw.systemInfoUI({
      speed: Number(nowSpeed.toFixed(2)),
      bpm: Number(timing.bpmAt(beats).toFixed(2)),
      beats,
      fps: frameCounter ? fps : undefined,
      auto: autoPlay,
    });
    Draw.progressBarUI(percentage, beats);

    if (isPaused && !isMenuOpened && !isResultShowing) Draw.resumePoint({ x: resumeX, y: resumeY });

    Draw.cursor({ x: mouseX, y: mouseY }, { isClicked: mouseClicked != false, clickedMs: mouseClickedMs });

    if (effectMs != 0 && effectNum != -1) {
      Draw.finalEffect(effectNum, effectMs);

      if (now - effectMs >= 2000) effectMs = 0;
    }

    //new record
    if (newRecordTime != 0) {
      let p1 = easeOutQuad(Math.min(1, (now - newRecordTime) / 500));
      let p2 = easeOutQuad(Math.min(1, Math.max(0, (now - newRecordTime - 300) / 500)));
      if (newRecordTime + 5000 < now) {
        if (newRecordTime + 10000 < now) newRecordTime = 0;
        else ctx.globalAlpha = 1 - (now - newRecordTime - 5000) / 5000;
      }
      ctx.beginPath();
      ctx.fillStyle = "#ffffff";
      ctx.rect(canvasW * 0.85, canvasH * 0.2, canvasW * 0.15, canvasH * 0.06);
      ctx.fill();
      ctx.beginPath();
      ctx.fillStyle = "#000000";
      ctx.font = UIFontItalic;
      ctx.textAlign = "left";
      ctx.textBaseline = "middle";
      ctx.fillText("NEW RECORD!", canvasW * 0.87, canvasH * 0.23);
      ctx.beginPath();
      ctx.clearRect(
        canvasW * 0.85 - 1,
        canvasH * 0.2 - 1,
        canvasW * 0.15 - canvasW * 0.145 * p2 + 1,
        canvasH * 0.06 + 2,
      );
      ctx.fillStyle = "#35C692";
      ctx.rect(
        canvasW - canvasW * 0.15 * p1,
        canvasH * 0.2,
        canvasW * 0.15 * p1 - canvasW * 0.145 * p2,
        canvasH * 0.06,
      );
      ctx.fill();
      ctx.globalAlpha = globalAlpha;
    }
  } catch (e) {
    if (e) {
      ctx.font = UIFontNormal;
      ctx.fillStyle = "#F55";
      ctx.textAlign = "left";
      ctx.textBaseline = "top";
      ctx.fillText(e, canvasW / 100, canvasH / 100);
      console.error(e);
    }
  }
};

const clampCursor = (v) => Math.max(-100, Math.min(100, v));

const trackMousePos = (e) => {
  if (auto && song.playing()) return;
  if (isPointerLocked()) {
    mouseX = clampCursor(mouseX + (e.movementX / canvasOW) * 200 * sens);
    mouseY = clampCursor(mouseY + (e.movementY / canvasOH) * 200 * sens);
  } else if (!pointerLockSupported) {
    mouseX = clampCursor(((e.clientX / canvasOW) * 200 - 100) * sens);
    mouseY = clampCursor(((e.clientY / canvasOH) * 200 - 100) * sens);
  }
  cursorSweep?.move(inputTime(e), mouseX, mouseY);
};

const isPointerLocked = () => document.pointerLockElement === canvas;

const needsPointerLock = () => pointerLockSupported && !isPointerLocked();

const lockPointer = () => {
  if (!needsPointerLock()) return;
  const rawInput = settings.input.rawInput ?? false;
  Promise.resolve(canvas.requestPointerLock(rawInput ? { unadjustedMovement: true } : undefined))
    .catch((error) => {
      if (rawInput && error?.name == "NotSupportedError") return canvas.requestPointerLock();
      throw error;
    })
    .catch((error) => {
      console.warn(`Pointer lock failed.\n${error}`);
    });
};

const unlockPointer = () => {
  if (isPointerLocked()) document.exitPointerLock();
};

const RESULT_TRACK_CLOCK = { lead: 25, step: 125 };

const resultClock = () => {
  if (!song.playing()) return RESULT_TRACK_CLOCK;
  const beats = calcBeats();
  const beatMs = 60000 / (timing.bpmAt(beats) * rate);
  if (!(beatMs > 0 && beatMs < Infinity)) return RESULT_TRACK_CLOCK;
  const octave = Math.round(Math.log2(RESULT_TRACK_CLOCK.step / (beatMs / 4)));
  return { lead: (Math.ceil(beats - 0.1) - beats) * beatMs, step: (beatMs / 4) * 2 ** octave };
};

const drawTiming = () =>
  drawTimingGraph(timingCtx, { hits: timingHits, misses: missPoint, songMs: song.duration() * 1000 });

const calculateResult = () => {
  if (isResultShowing) return;
  isResultShowing = true;
  menuAllowed = false;
  unlockPointer();
  const isSongOver = !song.playing();
  const clock = resultClock();
  if (isSongOver) resultEffect.play();
  let accuracy = (
    ((perfect + (great / 10) * 8 + (good / 10) * 4 + bad / 10) / (perfect + great + good + bad + miss + bullet)) *
    100
  ).toFixed(1);
  let rank;
  if (accuracy >= 98 && bad == 0 && miss == 0 && bullet == 0) {
    rank = "SS";
  } else if (accuracy >= 95) {
    rank = "S";
  } else if (accuracy >= 90) {
    rank = "A";
  } else if (accuracy >= 80) {
    rank = "B";
  } else if (accuracy >= 70) {
    rank = "C";
  } else {
    rank = "F";
  }
  document.getElementById("scoreInfoRank").dataset.rank = rank;
  const count = (value) => ({ value, format: (n) => `${Math.floor(n)}` });
  canvasContainer.style.opacity = "0";
  floatingArrowContainer.style.display = "flex";
  floatingArrowContainer.classList.add("arrowFade");
  floatingResultContainer.style.display = "flex";
  floatingResultContainer.classList.add("resultFade");
  reveal = revealResult({
    ...clock,
    container: scoreContainer,
    counters: {
      scoreText: { value: score, format: numberWithCommas },
      comboText: { value: maxCombo, format: (n) => `${Math.floor(n)}x` },
      accuracyText: { value: Number(accuracy), format: (n) => `${n.toFixed(1)}%` },
      perfectResult: count(perfect),
      greatResult: count(great),
      goodResult: count(good),
      badResult: count(bad),
      missResult: count(miss),
      bulletResult: count(bullet),
    },
    onShow: () => {
      scoreContainer.style.pointerEvents = "all";
    },
    onRank: () => {
      if (!isSongOver) uiSound.play("rank");
      if (mode != "tutorial") prepareExit(RESULT_SETTLE_MS);
    },
  });
  drawTiming();
  if (mode == "tutorial") {
    completeTutorial().catch(tellError);
    return;
  }
  if (autoPlay) {
    document.getElementById("scoreDifficulty").append(" · AUTO");
    return;
  }
  if (mode != "play") return;
  submission = submitRecord(rank, accuracy);
};

/* ---- Record submit ------------------------------------------------------ */

const SUBMIT_TIMEOUT_MS = 20000;
const SUBMIT_RETRY_DELAYS_MS = [2000, 5000, 10000, 20000];

let submission = null;
let iziToast;
shellPage?.then((shell) => {
  iziToast = shell.iziToast;
});

class SubmitError extends Error {
  constructor(message, retryable) {
    super(message);
    this.retryable = retryable;
  }
}

const sendRecord = async (payload) => {
  let res;
  try {
    res = await fetch(`${api}/playRecord`, {
      method: "PUT",
      credentials: "include",
      body: payload,
      headers: {
        "Content-Type": "application/json",
      },
      signal: AbortSignal.timeout(SUBMIT_TIMEOUT_MS),
    });
  } catch {
    throw new SubmitError(recordi18n.network, true);
  }
  const retryable = res.status >= 500 || res.status == 429;
  const data = await res.json().catch(() => null);
  if (data?.result == "success") return;
  throw new SubmitError(data?.description ?? data?.error ?? `HTTP ${res.status}`, retryable);
};

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const showUploadToast = () => {
  iziToast.destroy();
  iziToast.info({
    title: toastTitles.uploading,
    timeout: false,
    close: false,
    drag: false,
  });
};

const showRetryToast = (error, attempt, delay) => {
  iziToast.destroy();
  iziToast.warning({
    title: toastTitles.retrying,
    message: `${escapeHtml(error.message)}<br>${recordi18n.retrying
      .replace("{sec}", Math.round(delay / 1000))
      .replace("{try}", attempt)
      .replace("{max}", SUBMIT_RETRY_DELAYS_MS.length)}`,
    timeout: delay,
  });
};

const submitRecord = async (rank, accuracy) => {
  showUploadToast();
  const submittedPlayId = await endPlaySession();
  const payload = JSON.stringify({
    playId: submittedPlayId,
    difficultySelection: Number(localStorage.difficultySelection) + 1,
    fileName,
    rank,
    score,
    maxCombo,
    rate,
    perfect,
    great,
    good,
    bad,
    miss,
    bullet,
    accuracy,
    record: replayLog(),
  });
  for (let attempt = 0; ; attempt++) {
    try {
      await sendRecord(payload);
      iziToast.destroy();
      iziToast.success({
        title: toastTitles.saved,
        timeout: 3000,
      });
      return;
    } catch (error) {
      if (!error.retryable || attempt >= SUBMIT_RETRY_DELAYS_MS.length) {
        iziToast.destroy();
        iziToast.error({
          title: toastTitles.notSaved,
          message: `${recordi18n.failed}<br>${escapeHtml(error.message)}`,
          timeout: false,
        });
        return;
      }
      const delay = SUBMIT_RETRY_DELAYS_MS[attempt];
      showRetryToast(error, attempt + 1, delay);
      await wait(delay);
      showUploadToast();
    }
  }
};

/** Hit radii, in canvas widths. */
const NOTE_RADIUS_RATIO = 1 / 40;
const BULLET_RADIUS_RATIO = 1 / 80;

const isCursorOnNote = (x, y) => {
  const dx = ((mouseX - x) * canvasOW) / 200;
  const dy = ((mouseY - y) * canvasOH) / 200;
  const radius = canvasOW * NOTE_RADIUS_RATIO;
  return dx * dx + dy * dy <= radius * radius;
};

/** Index of the note under the cursor that a press at this beat hits, or -1. */
const noteUnderCursor = (beats, isWheel) => {
  const { patterns } = pattern;
  const end = upperBound(patterns, beats + 2.5 / speed);
  for (let i = lowerBound(patterns, beats - noteMaxDuration); i < end; i++) {
    const note = patterns[i];
    if (destroyedNotes.has(i) || (note.value == 1) != isWheel) continue;
    if (Math.abs(framesFrom(note.beat, beats)) > PRESS_WINDOW_FRAMES) continue;
    if (isCursorOnNote(note.x, note.y)) return i;
  }
  return -1;
};

/** Faster bullets are teleporting, in screen percent per second of song time, and hit nothing on the way. */
const TELEPORT_SPEED = 1000;

/** Beat at which each trigger the render loop has not run yet removes a bullet. */
const pendingRemovals = (beats) => {
  const removals = [];
  for (let i = currentTriggerIndex; i < pattern.triggers.length && pattern.triggers[i].beat <= beats; i++) {
    const { value, num, beat } = pattern.triggers[i];
    if (value == 0 || value == 1) removals.push({ num: value == 0 ? num : null, beat });
  }
  return removals;
};

/** Judge the bullets the cursor touched since the last call, up to a performance.now() time and its song position. */
const sweepBullets = (time, songMs) => {
  if (!song.playing()) {
    cursorSweep.reset();
    return;
  }
  const path = cursorSweep.advance(time, songMs, { x: mouseX, y: mouseY });
  if (!path) return;

  const { fromMs, points } = path;
  const fromBeats = calcBeats(fromMs + visualSync);
  const toBeats = calcBeats(songMs + visualSync);
  const span = toBeats - fromBeats;
  const cuts = [fromBeats, ...timing.speedChanges(fromBeats, toBeats), toBeats];
  const removals = pendingRemovals(toBeats);
  const radius = 200 * BULLET_RADIUS_RATIO;
  const aspect = canvasOH / canvasOW;
  const xs = points.map((p) => p.x);
  const ys = points.map((p) => p.y);
  const minX = Math.min(...xs) - radius;
  const maxX = Math.max(...xs) + radius;
  const minY = Math.min(...ys) - radius / aspect;
  const maxY = Math.max(...ys) + radius / aspect;

  const hits = [];
  const end = upperBound(pattern.bullets, toBeats);
  for (let i = lowerBound(pattern.bullets, toBeats - 32); i < end; i++) {
    if (destroyedBullets.has(i)) continue;
    const target = pattern.bullets[i];
    let removedBeat = Infinity;
    for (const { num, beat } of removals) {
      if (num == null ? target.beat <= beat : num == i) removedBeat = Math.min(removedBeat, beat);
    }

    for (let j = 1; j < cuts.length; j++) {
      const startBeat = Math.max(cuts[j - 1], target.beat);
      const endBeat = Math.min(cuts[j], removedBeat);
      if (span > 0 && startBeat > endBeat) continue;

      const from = Updater.bulletPos(target, startBeat, timing);
      const to = Updater.bulletPos(target, endBeat, timing);
      if (Math.max(from.x, to.x) < minX || Math.min(from.x, to.x) > maxX) continue;
      if (Math.max(from.y, to.y) < minY || Math.min(from.y, to.y) > maxY) continue;

      const u0 = span > 0 ? (startBeat - fromBeats) / span : 0;
      const u1 = span > 0 ? (endBeat - fromBeats) / span : 1;
      const seconds = Math.abs((songMs - fromMs) * (u1 - u0)) / 1000;
      if (Math.hypot(to.x - from.x, to.y - from.y) > TELEPORT_SPEED * seconds) continue;

      const hit = firstHit(points, { u0, u1, from, to }, radius, aspect);
      if (!hit) continue;
      hits.push({ i, ...hit });
      break;
    }
  }
  hits.sort((a, b) => a.u - b.u);
  for (const hit of hits) hitBullet(hit.i, hit.bullet, hit.cursor, fromMs + (songMs - fromMs) * hit.u);
};

const hitBullet = (i, pos, cursor, songMs) => {
  bullet++;
  missPoint.push({ ms: songMs + visualSync, isBullet: true });
  combo = 0;
  medalCheck(medal);
  destroyParticles.push(...Factory.createExplosions(pos.x, pos.y));
  destroyedBullets.add(i);
  showOverlay();
  logEvent("bullet", i, "", "", songMs, cursor);
  keyInput.push({ judge: "Bullet", key: "-", time: Date.now() });
};

const showOverlay = () => {
  colorOverlayContainer.classList.add("show");
  setTimeout(() => {
    colorOverlayContainer.classList.remove("show");
  }, 100);
};

const compClicked = (event, isTyped, key, isWheel, label = keyLabel(key, isWheel)) => {
  if (isMenuOpened || !menuAllowed || mouseClicked == key) return;
  if (!song.playing() && isPaused) {
    if (needsPointerLock()) lockPointer();
    else if (!isWheel && isOnResumePoint()) unpause();
    return;
  }
  if (auto) return;
  if (!isTyped && !settings.input.mouse && !isWheel) return;
  if (key && !isWheel) mouseClicked = key;
  else if (!isWheel) mouseClicked = true;
  mouseClickedMs = Date.now();
  const time = inputTime(event);
  const seekMs = seekAt(time);
  const beats = calcBeats(seekMs);
  sweepBullets(time, seekMs);
  const i = song.playing() ? noteUnderCursor(beats, isWheel) : -1;
  if (i >= 0) {
    if (isWheel && pattern.patterns[i].direction != key) return;
    hitNote(i, key, isWheel, beats, label, seekMs);
    return;
  }
  keyInput.push({ judge: "Empty", key: label, time: Date.now() });
  if (song.playing()) logEvent("empty", -1, "", label, seekMs);
  clickParticles.push(Factory.createClickDefault(mouseX, mouseY));
};

const keyLabel = (key, isWheel) => (isWheel ? (key == 1 ? "↑" : "↓") : key != undefined ? key : "•");

const addTimingHit = (judge, beats, targetBeat) => {
  const ms = timing.msAt(beats);
  timingHits.push({ ms: ms + offset + sync, deltaMs: (ms - timing.msAt(targetBeat)) / rate, judge });
};

const hitNote = (i, key, isWheel, beats, label = keyLabel(key, isWheel), seekMs) => {
  const pNote = pattern.patterns[i];
  const x = pNote.x;
  const y = pNote.y;
  const judge = (pNote.value == 1 ? judgeWheelTiming : judgeTiming)(framesFrom(pNote.beat, beats));
  const timing = beats < pNote.beat ? "FAST" : "LATE";
  countJudge(judge);
  addTimingHit(judge, beats, pNote.beat);
  if (pNote.value == 2) {
    grabbedNotes.add(i);
    keyPressing[key] = i;
    pressHoldNote(judge, i, beats, label);
  } else {
    calculateScore(judge, i);
  }
  clickParticles.push(Factory.createClickNote(x, y, pNote.value, judgeSkin, judge, pNote.direction));
  judgeParticles.push(Factory.createJudge(x, y, judgeSkin, judge, timing));
  logEvent("press", i, judge, label, seekMs);
  keyInput.push({ judge, key: label, time: Date.now() });
};

/* ---- Auto play ---------------------------------------------------------- */

const autoScale = () => {
  const res = (pixelRatio * settings.display.canvasRes) / 100;
  return {
    sx: (canvasOW / 200) * res,
    sy: (canvasOH / 200) * res,
    bulletRadius: canvasW / 80,
    noteRadius: canvasW / 40,
  };
};

const startAutoPlay = () =>
  createGameAutoPlay({
    get pattern() {
      return pattern;
    },
    get timing() {
      return timing;
    },
    get rate() {
      return rate;
    },
    get noteMaxDuration() {
      return noteMaxDuration;
    },
    get destroyedNotes() {
      return destroyedNotes;
    },
    get destroyedBullets() {
      return destroyedBullets;
    },
    calcBeats,
    framesFrom,
    moveCursor: (point) => {
      mouseX = point.x;
      mouseY = point.y;
    },
    press: (i, beats) => {
      const note = pattern.patterns[i];
      mouseClickedMs = Date.now();
      if (note.value == 1) {
        hitNote(i, note.direction, true, beats);
        return;
      }
      if (note.value == 2) mouseClicked = true;
      hitNote(i, `auto${i}`, false, beats, "•");
    },
    release: (i) => checkHoldNote(`auto${i}`),
  });

const countJudge = (judge) => {
  if (judge == "Perfect") perfect++;
  else if (judge == "Great") great++;
  else if (judge == "Good") good++;
  else if (judge == "Bad") bad++;
  else {
    miss++;
    showOverlay();
  }
};

const addScore = (judge, weight = 1, silent = false) => {
  judge = judge.toLowerCase();
  if (judge == "miss") {
    medalCheck(medal);
    combo = 0;
    return;
  }
  if (!silent) tick.play();
  combo++;
  if (maxCombo < combo) {
    maxCombo = combo;
  }
  let basicScore = (100000000 / patternLength) * weight;
  const scoreRate = mode == "test" ? 1 : rate;
  let rateCalc;
  if (scoreRate >= 1) {
    rateCalc = scoreRate * 0.5 + 0.5;
  } else {
    rateCalc = scoreRate * scoreRate * 1.3 - 0.3;
  }
  if (judge == "perfect") {
    score += Math.round((basicScore + combo * 5) * rateCalc);
  } else {
    medalCheck(medal - 1);
    if (judge == "great") {
      score += Math.round((basicScore * 0.8 + combo * 5) * rateCalc);
    } else if (judge == "good") {
      score += Math.round((basicScore * 0.4 + combo * 3) * rateCalc);
    } else {
      combo = 0;
      medalCheck(medal);
      score += Math.round(basicScore * 0.1 * rateCalc);
    }
  }
  if (combo % comboCount == 0 && combo != 0) {
    comboAlertMs = Date.now();
    comboAlertCount = combo;
  }
};

const checkLastNote = (i) => {
  if (i != patternLength - 1) return;
  if (mode == "play" && !autoPlay && localStorage.record < score) {
    newRecordTime = Date.now();
  }
  if (pattern.bullets.length) destroyAll(pattern.bullets[pattern.bullets.length - 1].beat);
  effectMs = Date.now();
  if (perfect != 0 && great == 0 && good == 0 && bad == 0 && miss == 0 && bullet == 0) {
    effectNum = 0;
  } else if (bad == 0 && miss == 0 && bullet == 0) {
    effectNum = 1;
  }
};

const calculateScore = (judge, i, ignoreMs) => {
  destroyedNotes.add(i);
  if (!ignoreMs) {
    const beats = calcBeats();
    pattern.patterns[i].beat = beats;
  }
  addScore(judge);
  checkLastNote(i);
};

const pressHoldNote = (judge, i, beats, key) => {
  const note = pattern.patterns[i];
  const hold = { total: holdTickCount(note.duration), next: 1, key, judge, motes: [] };
  while (hold.next < hold.total - 1 && note.beat + hold.next <= beats) hold.next++;
  holdTicks.set(i, hold);
  destroyedNotes.add(i);
  addScore(judge, 2 / hold.total);
};

const advanceHoldTicks = (i, beats) => {
  const note = pattern.patterns[i];
  const hold = holdTicks.get(i);
  const from = hold.next;
  while (hold.next < hold.total - 1 && note.beat + hold.next <= beats) {
    hold.next++;
    addScore("Perfect", 2 / hold.total, true);
  }
  if (hold.next > from) {
    holdTick.play();
    hold.lastTickAt = Date.now();
    clickParticles.push(Factory.createHoldTick(note.x, note.y, judgeSkin, hold.judge));
  }
};

const releaseHoldNote = (i, judge, beats, seekMs) => {
  const note = pattern.patterns[i];
  const { total, key } = holdTicks.get(i);
  advanceHoldTicks(i, beats);
  holdTicks.delete(i);
  grabbedNotes.delete(i);
  grabbedNotes.add(`${i}!`);
  countJudge(judge);
  if (judge == "Miss") {
    missPoint.push({ ms: song.seek() * 1000, isBullet: false });
  } else {
    addTimingHit(judge, beats, note.beat + note.duration);
    clickParticles.push(Factory.createHoldRelease(note.x, note.y, judgeSkin, judge));
  }
  const timing = beats < note.beat + note.duration ? "FAST" : "LATE";
  note.beat = beats - note.duration;
  addScore(judge, 2 / total);
  judgeParticles.push(Factory.createJudge(note.x, note.y, judgeSkin, judge, timing));
  logEvent("release", i, judge, key, seekMs);
  keyInput.push({ judge, key, time: Date.now() });
  checkLastNote(i);
};

Pace.on("done", () => {
  if (paceLoaded) return;
  if (load == 1) {
    doneLoading();
  }
  paceLoaded++;
  load++;
});

const doneLoading = () => {
  isReadyToStart = true;
  document.getElementById("loadingContainer").classList.add("ready");
};

const requestStart = () => {
  if (!isReadyToStart || isStarted) return;
  uiSound.play("select");
  if (needsPointerLock()) lockPointer();
  else startGame();
};

const startGame = () => {
  if (isStarted) return;
  isStarted = true;
  cntRender();
  document.getElementById("loadingContainer").classList.remove("ready");
  document.getElementById("componentCanvas").style.opacity = "1";
  document.getElementById("loadingContainer").style.opacity = "0";
  medals.forEach((e) => {
    e.style.opacity = "1";
  });
  setTimeout(() => {
    document.getElementById("loadingContainer").style.display = "none";
    document.getElementById("componentCanvas").style.transitionDuration = "0s";
    menuAllowed = true;
  }, 1000);
  setTimeout(() => {
    if (!isPaused && !song.playing()) {
      playSong();
    }
  }, 2000);
};

const markResumePoint = () => {
  resumeX = mouseX;
  resumeY = mouseY;
};

const isOnResumePoint = () => {
  const dx = ((mouseX - resumeX) * canvasW) / 200;
  const dy = ((mouseY - resumeY) * canvasH) / 200;
  const radius = Draw.CONFIG.CURSOR.SIZE;
  return dx * dx + dy * dy <= radius * radius;
};

const openMenu = () => {
  if (document.hasFocus()) uiSound.play("select");
  if (!isPaused) markResumePoint();
  markPaused();
  isPaused = true;
  floatingResumeContainer.style.opacity = 0;
  floatingResumeContainer.style.display = "none";
  isMenuOpened = true;
  menuContainer.style.display = "flex";
  song.pause();
  if (mode == "test") prepareExit(MENU_SETTLE_MS);
};

const showResumePrompt = () => {
  markPaused();
  isPaused = true;
  song.pause();
  floatingResumeContainer.style.display = "flex";
  floatingResumeContainer.style.opacity = 1;
};

const unpause = () => {
  if (isResumeBlocked()) return;
  if (recordStartMs) {
    logEvent("resume");
    emitPlay("play:resume");
  }
  isPaused = false;
  floatingResumeContainer.style.opacity = 0;
  setTimeout(() => {
    floatingResumeContainer.style.display = "none";
  }, 300);
  playSong();
};

const resume = () => {
  if (isResumeBlocked()) return;
  uiSound.play("select");
  cancelExit();
  saveSettings(settings);
  menuContainer.style.display = "none";
  isMenuOpened = false;
  lockPointer();
  showResumePrompt();
};

const retry = () => {
  uiSound.play("select");
  if (isResultShowing) {
    if (mode == "play" && !autoPlay && localStorage.record < score) localStorage.record = score;
    if (mode == "tutorial") location.reload();
    else leaveResult(mode, { settings }, window.location.search);
    return;
  }
  cancelExit();
  lockPointer();
  blackOverlayContainer.classList.add("show");

  setTimeout(() => {
    Draw.initialize();
    song.stop();
    cursorSweep.reset();
    pattern = structuredClone(patternBackup);
    timing = new Timing(pattern);
    speed = pattern.information.speed;
    nowSpeed = pattern.information.speed;
    currentTriggerIndex = 0;
    clickParticles = [];
    destroyParticles = [];
    judgeParticles = [];
    createdBullets = new Set([]);
    destroyedBullets = new Set([]);
    explodingBullets = new Set([]);
    destroyedNotes = new Set([]);
    grabbedNotes = new Set([]);
    holdTicks = new Map();
    missedNotes = new Set();
    score = 0;
    combo = 0;
    maxCombo = 0;
    perfect = 0;
    great = 0;
    good = 0;
    bad = 0;
    miss = 0;
    bullet = 0;
    mouseClicked = false;
    mouseClickedMs = -1;
    resultMs = 0;
    missPoint = [];
    timingHits = [];
    comboAlertMs = 0;
    comboAlertCount = 0;
    keyInput = [];
    record = [];
    recordStartMs = 0;
    pauseCount = 0;
    updatePauseLimit();
    keyInputMemory = 0;
    keyInputTime = 0;
    newRecordTime = 0;
    effectMs = 0;
    effectNum = -1;
    keyPressing = {};
    pressingKeys.clear();
    auto?.reset();
    medal = 1;
    medals[0].classList.remove("hide");
    medals[1].classList.remove("hide");
    globalAlpha = 1;
    blackOverlayContainer.classList.remove("show");
    menuContainer.style.display = "none";
    isMenuOpened = false;
    if (needsPointerLock()) {
      markResumePoint();
      showResumePrompt();
    } else {
      isPaused = false;
      playSong();
    }
  }, 100);
};

const completeTutorial = () =>
  fetch(`${api}/tutorial`, { method: "PUT", credentials: "include" })
    .then((res) => res.json())
    .then((data) => {
      if (data.result != "success") throw new Error(data.error);
    });

const skipTutorial = async () => {
  const { button } = await ask({ title: confirmExit, buttons: [tutorialSkipText, cancelText] });
  if (button != 0) return;
  try {
    await completeTutorial();
    leaveTo(`${url}/game?initialize=0`);
  } catch (error) {
    tellError(error);
  }
};

const home = () => {
  if (mode == "play") {
    exit();
  } else if (mode == "test") {
    leaveTo(`${url}/game?initialize=0`);
  } else {
    skipTutorial();
  }
};

const finish = () => {
  leaveTo(`${url}/game?initialize=0`);
};

const renderMasterVolume = () => {
  renderVolume(volumeMasterInput, volumeMasterValue, settings.sound.volume.master);
  Howler.volume(settings.sound.volume.master);
};

const volumeControl = createVolumeControl({
  getSettings: () => settings,
  render: renderMasterVolume,
});

/* ---- Switching screens -------------------------------------------------- */

const RESULT_SETTLE_MS = 1000;
const MENU_SETTLE_MS = 300;
const RESULT_FADE_MS = 250;
let prepareTimeout;
let isLeavingResult = false;

const exitScreen = () =>
  mode == "test" ? ["editor", { settings }, background == "0" ? "?background=0" : ""] : ["game"];

const prepareExit = (delay) => {
  clearTimeout(prepareTimeout);
  prepareTimeout = setTimeout(() => prepareScreen(...exitScreen()), delay);
};

const cancelExit = () => {
  clearTimeout(prepareTimeout);
  cancelScreen();
};

const leaveResult = async (...screen) => {
  if (isLeavingResult) return;
  isLeavingResult = true;
  clearTimeout(prepareTimeout);
  prepareScreen(...screen);
  for (const sound of [song, resultEffect]) {
    if (sound.playing()) sound.fade(sound.volume(), 0, RESULT_FADE_MS);
    else sound.stop();
  }
  await new Promise((resolve) => setTimeout(resolve, RESULT_FADE_MS));
  song.stop();
  resultEffect.stop();
  openScreen(...screen);
};

const exit = () => {
  if (isResultShowing) {
    leaveResult(...exitScreen());
    return;
  }
  if (menuAllowed && !isMenuOpened) openMenu();
  isPaused = true;
  menuAllowed = false;
  isReadyToStart = false;
  menuContainer.classList.add("leaving");
  openScreen(...exitScreen());
};

registerScreen({
  show: (state) => {
    if (!state || !settings) return;
    settings.sound.volume = state.settings.sound.volume;
    renderMasterVolume();
  },
  hide: () => {
    clearTimeout(prepareTimeout);
    isPaused = true;
    menuAllowed = false;
    song?.pause();
    resultEffect.stop();
    unlockPointer();
    return { state: { settings }, requests: [submission, volumeControl.flush()] };
  },
  back: () => {
    exit();
    return true;
  },
});

let scrollTimer = 0;

const globalScrollEvent = (e) => {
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
    } else {
      if (delta == 1) {
        //UP
        compClicked(e, false, 1, true);
      } else {
        //DOWN
        compClicked(e, false, -1, true);
      }
    }
  }
};

const medalCheck = (n) => {
  for (let i = 0; i <= n; i++) {
    medals[medal].classList.add("hide");
    medal--;
  }
};

const checkHoldNote = (key, label = key, event = null) => {
  const time = event ? inputTime(event) : performance.now();
  const seekMs = seekAt(time);
  const beats = calcBeats(seekMs);
  if (!auto) sweepBullets(time, seekMs);
  if (song.playing()) logEvent("up", -1, "", pressingKeys.get(key) ?? label, seekMs);
  mouseClicked = false;
  mouseClickedMs = Date.now();
  pressingKeys.delete(key);
  if (!Object.hasOwn(keyPressing, key)) return;
  const i = keyPressing[key];
  delete keyPressing[key];
  if (!grabbedNotes.has(i) || grabbedNotes.has(`${i}!`)) return;
  const note = pattern.patterns[i];
  releaseHoldNote(i, judgeReleaseTiming(framesFrom(note.beat + note.duration, beats)), beats, seekMs);
};

const keyNav = createKeyNav({
  getItems: () =>
    isResultShowing
      ? ["nextButton", "retryButton"].map((id) => document.getElementById(id))
      : [...document.querySelectorAll(".menuBtn:not(.disabled)")],
  onMove: () => uiSound.play("move"),
});

const buttonKeydown = (e) => {
  if (e.key == "Enter") keyNav.press();
  else if (!keyNav.move(e.key)) return false;
  e.preventDefault();
  return true;
};

const keyId = (e) => e.code || e.key;

document.addEventListener("keydown", (e) => {
  if (e.repeat) return;
  if (pressingKeys.has(keyId(e))) return;
  if (e.key == "Shift") {
    shiftDown = true;
  }
  if (isResultShowing) {
    if (reveal?.isFinished()) buttonKeydown(e);
    else reveal?.finish();
  } else {
    if (isMenuOpened && buttonKeydown(e)) return;
    if (!isStarted && e.key == "Enter") {
      requestStart();
      return;
    }
    if (e.key == "Escape") {
      e.preventDefault();
      if (Date.now() - pointerUnlockedMs < 200) return;
      if (menuAllowed) {
        if (!isMenuOpened) openMenu();
        else resume();
      }
      return;
    }
    if (inputMode == 1 && !/^[a-z]{1}$/i.test(e.key)) {
      return;
    } else if (inputMode == 2 && !(e.code == "KeyZ" || e.code == "KeyX")) {
      return;
    }
    pressingKeys.set(keyId(e), e.key);
    compClicked(e, true, keyId(e), false, e.key);
  }
});

document.addEventListener("keyup", (e) => {
  if (e.key == "Escape") {
    return;
  } else if (e.key == "Shift") {
    shiftDown = false;
  }
  checkHoldNote(keyId(e), e.key, e);
});

window.addEventListener("resize", () => {
  initialize(false);
});

window.addEventListener("blur", () => {
  shiftDown = false;
  new Set([...pressingKeys.keys(), ...Object.keys(keyPressing)]).forEach((key) => checkHoldNote(key));
  if (menuAllowed && !isMenuOpened) openMenu();
});

document.addEventListener("pointerlockchange", () => {
  document.body.classList.toggle("pointerLocked", isPointerLocked());
  if (isPointerLocked()) {
    if (!isStarted) startGame();
    return;
  }
  if (!isStarted || isResultShowing || isPaused) return;
  pointerUnlockedMs = Date.now();
  markResumePoint();
  if (menuAllowed) openMenu();
  else showResumePrompt();
});

window.addEventListener("wheel", globalScrollEvent);
document
  .getElementById("componentCanvas")
  .addEventListener("onpointerrawupdate" in window ? "pointerrawupdate" : "pointermove", trackMousePos);
document.getElementById("componentCanvas").addEventListener("mousedown", (event) => {
  compClicked(event, false, `${event.button}mouse`, false);
});
document.getElementById("componentCanvas").addEventListener("mouseup", (event) => {
  checkHoldNote(`${event.button}mouse`, undefined, event);
});

document.addEventListener("contextmenu", (event) => event.preventDefault());
document.addEventListener("dragstart", (event) => event.preventDefault());
document.addEventListener("selectstart", (event) => event.preventDefault());

document.querySelector(".volumeMaster").addEventListener("input", (event) => {
  volumeControl.set(event.target.value / 100);
});
const withSound = (cue, action) => () => {
  uiSound.play(cue);
  action();
};

uiSound.watchHover((target) => target.closest(".menuBtn:not(.disabled), #retryButton, #nextButton"));
document.getElementById("loadingContainer").addEventListener("click", requestStart);
scoreContainer.addEventListener("pointerdown", () => reveal?.finish());
document.getElementById("retryButton").addEventListener("click", retry);
document
  .getElementById("nextButton")
  .addEventListener("click", withSound("select", mode == "test" ? exit : mode == "tutorial" ? finish : home));
if (mode == "test") document.getElementById("backToEditor").addEventListener("click", withSound("back", exit));
document.getElementById("resume").addEventListener("click", resume);
document.getElementById("retry").addEventListener("click", retry);
document.getElementById("backToHome").addEventListener("click", withSound("back", home));
