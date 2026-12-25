/* global Howl, Howler, cdn, api, replayi18n */
import {
  upperBound,
  lowerBound,
  isOffscreen,
  msToFrames,
  PRESS_WINDOW_FRAMES,
  RELEASE_LATE_FRAMES,
  hitSoundSrc,
  holdTickSoundSrc,
} from "../modules/utils.js";
import Factory from "../modules/factory.js";
import Updater from "../modules/updater.js";
import Renderer from "../modules/renderer.js";
import { parsePattern, Timing } from "../modules/pattern.js";
import {
  parseReplayFile,
  ReplaySim,
  analyzeReplay,
  cursorAt,
  lastAt,
  NOTE_RADIUS_RATIO,
  BULLET_RADIUS_RATIO,
} from "../modules/replay.js";

const DIFFICULTY_NAMES = ["EZ", "MID", "HARD"];
const FRAME_MS = 1000 / 60;
const JUMP_MS = 5000;
/** Beyond this the replay jumps without effects or sounds. */
const SILENT_JUMP_MS = 250;
const GUESS_GAP_MS = 300;
const TRAIL_MS = 1200;
const TIMELINE_RANGE_MS = 300;
const JUDGE_COLORS = {
  Perfect: "#5ee0b0",
  Great: "#69b7ff",
  Good: "#c7a6ff",
  Bad: "#ffb547",
  Miss: "#ff5d6c",
};

const $ = (id) => document.getElementById(id);
const canvas = $("replayCanvas");
const ctx = canvas.getContext("2d");
const frame = $("canvasFrame");
const stage = $("stage");
const timelineCanvas = $("timeline");
const timelineCtx = timelineCanvas.getContext("2d");
const dropZone = $("dropZone");
const chartForm = $("chartForm");

let settings = null;
let tracks = [];
let skin = null;
let Draw = null;
let tick = null;
let holdTick = null;
const albumImg = new Image();

let replay = null;
let pattern = null;
let timing = null;
let sim = null;
let analysis = null;
let finalSim = null;
let song = null;
let songMs = 0;
let rate = 1;
let speedMult = 1;
let pausedMs = 0;
let playing = false;
let difficultyIndex = 0;
let noteMaxDuration = 0;
let issues = [];

let canvasW = 0;
let canvasH = 0;
let clickParticles = [];
let destroyParticles = [];
let judgeParticles = [];
let createdBullets = new Set();
let keyInput = [];
let keyInputTime = 0;
let clickedMs = -1;

/* ---- Bootstrap ---------------------------------------------------------- */

const ready = Promise.all([
  fetch(`${api}/user`, { credentials: "include" })
    .then((res) => res.json())
    .then((data) => {
      if (data.result != "success") throw new Error("Not signed in.");
      settings = JSON.parse(data.user.settings);
    }),
  fetch(`${api}/tracks`, { credentials: "include" })
    .then((res) => res.json())
    .then((data) => {
      if (data.result == "success") tracks = data.tracks;
    })
    .catch(() => {}),
]).then(() => {
  tick = new Howl({ src: [hitSoundSrc(settings.sound.hitSound)], volume: settings.sound.volume.hitSound });
  holdTick = new Howl({ src: [holdTickSoundSrc(settings.sound.hitSound)], volume: settings.sound.volume.hitSound });
  Howler.volume(settings.sound.volume.master);
  return fetch(`${cdn}/skins/${settings.game.skin}.json`)
    .then((res) => res.json())
    .then((data) => {
      skin = data;
    });
});

const showError = (error) => {
  console.error(error);
  $("dropError").textContent = `${replayi18n.error} ${error?.message ?? ""}`;
};

const readFile = async (file) => {
  $("dropError").textContent = "";
  try {
    const parsed = parseReplayFile(await file.text());
    replay = parsed;
    $("cursorNote").hidden = parsed.track.length > 0;
    $("cursorTrackNote").hidden = parsed.track.length == 0;
    const submitted = parsed.meta.submitted ?? {};
    const fileName = parsed.meta.fileName;
    const difficulty = Number(submitted.difficultySelection);
    if (!fileName || !(difficulty >= 1 && difficulty <= 3)) {
      chartForm.hidden = false;
      if (fileName) chartForm.fileName.value = fileName;
      if (submitted.rate) chartForm.rate.value = submitted.rate;
      return;
    }
    await loadChart(fileName, difficulty, Number(submitted.rate) || 1);
  } catch (error) {
    showError(error);
  }
};

$("fileInput").addEventListener("change", (e) => {
  const [file] = e.target.files;
  if (file) readFile(file);
  e.target.value = "";
});

chartForm.addEventListener("submit", (e) => {
  e.preventDefault();
  loadChart(chartForm.fileName.value, Number(chartForm.difficulty.value), Number(chartForm.rate.value) || 1).catch(
    showError,
  );
});

for (const target of [dropZone, stage]) {
  target.addEventListener("dragover", (e) => {
    e.preventDefault();
    dropZone.classList.add("dragging");
  });
  target.addEventListener("dragleave", () => dropZone.classList.remove("dragging"));
  target.addEventListener("drop", (e) => {
    e.preventDefault();
    dropZone.classList.remove("dragging");
    const [file] = e.dataTransfer.files;
    if (file) {
      pause();
      readFile(file);
    }
  });
}

$("openAnother").addEventListener("click", () => {
  pause();
  chartForm.hidden = true;
  dropZone.hidden = false;
});

/* ---- Loading ------------------------------------------------------------ */

const sha256Hex = async (text) => {
  if (!crypto.subtle) return null;
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, "0")).join("");
};

const loadSong = (fileName) =>
  new Promise((resolve, reject) => {
    const howl = new Howl({
      src: `${cdn}/tracks/${settings.sound.res}/${fileName}.ogg`,
      format: ["ogg"],
      onload: () => resolve(howl),
      onloaderror: (id, error) => reject(new Error(`Song: ${error}`)),
      onend: () => {
        playing = false;
        pausedMs = songMs;
        updatePlayButton();
      },
    });
  });

const loadChart = async (fileName, difficulty, playRate) => {
  await ready;
  difficultyIndex = difficulty - 1;
  rate = playRate;
  const res = await fetch(`${cdn}/URLATE-patterns/${encodeURIComponent(fileName)}/${difficultyIndex}.json`);
  if (!res.ok) throw new Error(`Chart: HTTP ${res.status}`);
  const text = await res.text();
  const hash = await sha256Hex(text);
  pattern = parsePattern(text);
  timing = new Timing(pattern);
  noteMaxDuration = Math.max(0, ...pattern.patterns.map((n) => n.duration || 0)) + 4;

  song?.unload();
  song = await loadSong(fileName);
  songMs = song.duration() * 1000;
  song.volume(settings.sound.volume.music);

  const options = {
    pattern,
    timing,
    events: replay.events,
    soundOffset: Number(replay.settings.soundOffset) || 0,
    displayOffset: Number(replay.settings.displayOffset) || 0,
    rate,
  };
  sim = new ReplaySim(options);
  finalSim = new ReplaySim(options);
  finalSim.advanceTo(Infinity);
  analysis = analyzeReplay({ ...options, settings: replay.settings });
  issues = replay.events.filter(
    (e) => e.kind == "miss" || e.kind == "bullet" || (e.judge && e.judge != "Perfect" && e.judge != "Great"),
  );

  const track = tracks.find((t) => t.fileName == fileName);
  const title = track ? (settings.general.detailLang == "original" ? track.originalName : track.name) : fileName;
  const albumUrl = `${cdn}/albums/${settings.display.albumRes}/${fileName}.webp`;
  albumImg.src = albumUrl;
  $("canvasBackground").style.backgroundImage = `url("${albumUrl}")`;
  $("chartWarning").hidden = !(replay.settings.patternHash && hash && replay.settings.patternHash != hash);

  Draw = new Renderer(ctx, { canvasW: 1, canvasH: 1, cursorZoom: settings.game.size }, skin);
  resize();
  renderPanel(title);
  seekTo(0);
  dropZone.hidden = true;
  chartForm.hidden = true;
  $("panel").hidden = false;
  $("controls").hidden = false;
  $("openAnother").hidden = false;
  resize();
};

/* ---- Panel -------------------------------------------------------------- */

const formatMs = (ms) => {
  const sign = ms < 0 ? "-" : "";
  const abs = Math.abs(ms);
  const min = Math.floor(abs / 60000);
  const sec = ((abs % 60000) / 1000).toFixed(3).padStart(6, "0");
  return `${sign}${min}:${sec}`;
};

const fillList = (list, rows) => {
  list.replaceChildren(
    ...rows.flatMap(([label, value, mismatch]) => {
      const dt = document.createElement("dt");
      dt.textContent = label;
      const dd = document.createElement("dd");
      dd.textContent = value;
      if (mismatch) dd.classList.add("mismatch");
      return [dt, dd];
    }),
  );
};

const renderPanel = (title) => {
  const meta = replay.meta;
  const s = replay.settings;
  const difficulty = `${DIFFICULTY_NAMES[difficultyIndex] ?? "?"}${rate != 1 ? ` · ${rate}×` : ""}`;
  $("replayHeadline").textContent = [meta.nickname, title, difficulty].filter(Boolean).join(" — ");
  const rows = [
    [replayi18n.player, meta.nickname ?? "-"],
    [replayi18n.chart, `${title} ${difficulty}`],
    [
      replayi18n.verdict,
      [meta.verdict, meta.detail].filter(Boolean).join(" · ") || "-",
      meta.verdict && meta.verdict != "ok",
    ],
    [replayi18n.received, meta.receivedAt ? new Date(meta.receivedAt).toLocaleString() : "-"],
    [replayi18n.client, replay.client ?? "-"],
    [replayi18n.screen, s.canvasWidth ? `${s.canvasWidth}×${s.canvasHeight} @${s.pixelRatio}x` : "-"],
    [replayi18n.offsets, `${s.soundOffset ?? 0} / ${s.displayOffset ?? 0} ms`],
  ];
  fillList($("metaList"), rows);

  const submitted = meta.submitted ?? {};
  const pauses = analysis.pauses;
  fillList($("timingList"), [
    [replayi18n.mean, `${analysis.meanMs.toFixed(1)} ms`],
    [replayi18n.sd, `${analysis.sdMs.toFixed(1)} ms`],
    [replayi18n.far, String(analysis.farPresses)],
    [
      replayi18n.wall,
      analysis.wallRatio === null ? "-" : `${analysis.wallRatio.toFixed(3)}×`,
      analysis.wallRatio !== null && Math.abs(analysis.wallRatio - 1) > 0.02,
    ],
    [
      replayi18n.pauses,
      pauses.length ? `${pauses.length} (${(pauses.reduce((a, p) => a + p.wallMs, 0) / 1000).toFixed(1)} s)` : "0",
    ],
  ]);
  renderJudgeTable(submitted);
};

const JUDGE_ROWS = ["perfect", "great", "good", "bad", "miss", "bullet"];

const renderJudgeTable = (submitted) => {
  const tbody = $("judgeTable").tBodies[0];
  const rows = [
    ...JUDGE_ROWS.map((key) => [key[0].toUpperCase() + key.slice(1), key]),
    [replayi18n.score, "score"],
    [replayi18n.combo, "maxCombo"],
  ];
  tbody.replaceChildren(
    ...rows.map(([label, key]) => {
      const tr = document.createElement("tr");
      const final = key in finalSim.counts ? finalSim.counts[key] : finalSim[key];
      const sent = submitted[key];
      const cells = [label, "", final.toLocaleString(), sent == null ? "-" : Number(sent).toLocaleString()];
      cells.forEach((text, i) => {
        const td = document.createElement("td");
        td.textContent = text;
        if (i == 1) td.dataset.key = key;
        if (i == 3 && sent != null && !closeEnough(key, final, Number(sent))) td.classList.add("mismatch");
        tr.append(td);
      });
      return tr;
    }),
  );
};

const closeEnough = (key, a, b) => {
  if (key == "score") return Math.abs(a - b) <= a * 0.002 + 2000;
  if (key == "maxCombo") return Math.abs(a - b) <= 3;
  return a == b;
};

const updateLiveCells = () => {
  for (const td of $("judgeTable").querySelectorAll("td[data-key]")) {
    const key = td.dataset.key;
    const value = key in sim.counts ? sim.counts[key] : sim[key];
    td.textContent = value.toLocaleString();
  }
};

/* ---- Playback ----------------------------------------------------------- */

const currentMs = () => (playing ? song.seek() * 1000 : pausedMs);

const updatePlayButton = () => {
  $("playButton").textContent = playing ? "❚❚" : "▶";
  $("playButton").setAttribute("aria-label", playing ? "Pause" : "Play");
};

const play = () => {
  if (!song || playing) return;
  if (pausedMs >= songMs - 1) pausedMs = 0;
  song.rate(rate * speedMult);
  song.seek(pausedMs / 1000);
  song.play();
  playing = true;
  updatePlayButton();
};

const pause = () => {
  if (!playing) return;
  pausedMs = song.seek() * 1000;
  song.pause();
  playing = false;
  updatePlayButton();
};

const clearEffects = () => {
  clickParticles = [];
  destroyParticles = [];
  judgeParticles = [];
  keyInput = [];
};

const markCreatedBullets = (beats) => {
  createdBullets = new Set();
  const end = upperBound(pattern.bullets, beats);
  for (let i = 0; i < end; i++) createdBullets.add(i);
};

const seekTo = (ms) => {
  if (!sim) return;
  const target = Math.max(0, Math.min(songMs, ms));
  pausedMs = target;
  if (playing) song.seek(target / 1000);
  sim.reset();
  sim.advanceTo(target);
  clearEffects();
  markCreatedBullets(sim.renderBeatsAt(target));
};

const jumpToIssue = (direction) => {
  const now = currentMs();
  const list = direction > 0 ? issues : [...issues].reverse();
  const found = list.find((e) => (direction > 0 ? e.seekMs > now + 50 : e.seekMs < now - 50));
  if (found) seekTo(found.seekMs - 600);
};

$("playButton").addEventListener("click", () => (playing ? pause() : play()));
$("prevIssue").addEventListener("click", () => jumpToIssue(-1));
$("nextIssue").addEventListener("click", () => jumpToIssue(1));
$("speedSelect").addEventListener("change", (e) => {
  speedMult = Number(e.target.value) || 1;
  song?.rate(rate * speedMult);
});

document.addEventListener("keydown", (e) => {
  if (!sim || e.target.closest("input, select, button")) return;
  if (e.code == "Space") {
    e.preventDefault();
    playing ? pause() : play();
  } else if (e.key == "ArrowLeft" || e.key == "ArrowRight") {
    e.preventDefault();
    const sign = e.key == "ArrowLeft" ? -1 : 1;
    if (!e.shiftKey) pause();
    seekTo(currentMs() + sign * (e.shiftKey ? JUMP_MS : FRAME_MS));
  } else if (e.key == "[") jumpToIssue(-1);
  else if (e.key == "]") jumpToIssue(1);
});

/* ---- Live effects ------------------------------------------------------- */

const liveHooks = {
  event(event, note) {
    const now = Date.now();
    if (event.kind == "press" && note) {
      const timingLabel = event.judge == "Miss" ? null : sim.beatsAt(event.seekMs) < note.beat ? "FAST" : "LATE";
      clickParticles.push(
        Factory.createClickNote(note.x, note.y, note.value, settings.game.judgeSkin, event.judge, note.direction),
      );
      judgeParticles.push(Factory.createJudge(note.x, note.y, settings.game.judgeSkin, event.judge, timingLabel));
      tick.play();
      clickedMs = now;
      keyInput.push({ judge: event.judge, key: event.key || "•", time: now });
    } else if (event.kind == "release" && note) {
      if (event.judge != "Miss") {
        clickParticles.push(Factory.createHoldRelease(note.x, note.y, settings.game.judgeSkin, event.judge));
      }
      const timingLabel = sim.beatsAt(event.seekMs) < note.beat + note.duration ? "FAST" : "LATE";
      judgeParticles.push(Factory.createJudge(note.x, note.y, settings.game.judgeSkin, event.judge, timingLabel));
      keyInput.push({ judge: event.judge, key: event.key || "•", time: now });
    } else if (event.kind == "miss" && note) {
      judgeParticles.push(Factory.createJudge(note.x, note.y, settings.game.judgeSkin, "Miss"));
      keyInput.push({ judge: "Miss", key: "-", time: now });
    } else if (event.kind == "bullet") {
      const bullet = pattern.bullets[event.index];
      const pos = bullet ? Updater.bulletPos(bullet, sim.renderBeatsAt(event.seekMs), timing) : event;
      destroyParticles.push(...Factory.createExplosions(pos.x, pos.y));
      keyInput.push({ judge: "Bullet", key: "-", time: now });
    } else if (event.kind == "empty") {
      clickParticles.push(Factory.createClickDefault(event.x, event.y));
      clickedMs = now;
      keyInput.push({ judge: "Empty", key: event.key || "•", time: now });
    }
  },
  tick(i, hold) {
    const note = pattern.patterns[i];
    holdTick.play();
    hold.lastTickAt = Date.now();
    clickParticles.push(Factory.createHoldTick(note.x, note.y, settings.game.judgeSkin, hold.judge));
  },
  explode(j) {
    const bullet = pattern.bullets[j];
    if (!bullet || !createdBullets.has(j)) return;
    const pos = Updater.bulletPos(bullet, sim.renderBeatsAt(sim.seekMs), timing);
    destroyParticles.push(...Factory.createExplosions(pos.x, pos.y));
  },
};

/* ---- Rendering ---------------------------------------------------------- */

const resize = () => {
  const s = replay?.settings ?? {};
  const aspect = s.canvasWidth && s.canvasHeight ? s.canvasWidth / s.canvasHeight : 16 / 9;
  const box = stage.getBoundingClientRect();
  let width = box.width;
  let height = width / aspect;
  if (height > box.height) {
    height = box.height;
    width = height * aspect;
  }
  frame.style.width = `${width}px`;
  frame.style.height = `${height}px`;
  const ratio = window.devicePixelRatio || 1;
  canvasW = Math.round(width * ratio);
  canvasH = Math.round(height * ratio);
  canvas.width = canvasW;
  canvas.height = canvasH;
  Draw?.setSize({ canvasW, canvasH });

  const tl = timelineCanvas.getBoundingClientRect();
  timelineCanvas.width = Math.round(tl.width * ratio);
  timelineCanvas.height = Math.round(tl.height * ratio);
};

window.addEventListener("resize", resize);

const toCanvas = (x, y) => ({ cx: (canvasW / 200) * (x + 100), cy: (canvasH / 200) * (y + 100) });

const framesFrom = (target, beats) => msToFrames((timing.msAt(beats) - timing.msAt(target)) / rate);

const noteState = { progress: 0, tailProgress: 0, endProgress: 0, globalAlpha: 1, isGrabbed: false };
const shiftedNote = { beat: 0, duration: 0 };

const drawNotes = (beats, globalAlpha) => {
  const speed = pattern.information.speed;
  const start = lowerBound(pattern.patterns, beats - noteMaxDuration);
  const end = upperBound(pattern.patterns, beats + 5 / speed);
  for (let i = end - 1; i >= start; i--) {
    const note = pattern.patterns[i];
    shiftedNote.beat = sim.noteBeats[i];
    shiftedNote.duration = note.duration;
    Updater.noteProgress(shiftedNote, beats, speed, noteState);
    if ((!sim.destroyedNotes.has(i) || sim.missedNotes.has(i)) && noteState.progress > 100) {
      noteState.progress = 100 + (framesFrom(note.beat, beats) / PRESS_WINDOW_FRAMES) * 30;
    }
    const grabbed = sim.grabbedNotes.has(i);
    if (grabbed && noteState.endProgress > 100) {
      noteState.endProgress = 100 + (framesFrom(note.beat + note.duration, beats) / RELEASE_LATE_FRAMES) * 30;
    }
    noteState.globalAlpha = globalAlpha;
    noteState.isGrabbed = grabbed;
    Draw.note(note, noteState);
  }
};

const drawBullets = (beats) => {
  const [start, end] = sim.bulletRange(beats);
  for (let i = start; i < end; i++) {
    if (sim.destroyedBullets.has(i)) continue;
    const pos = Updater.bulletPos(pattern.bullets[i], beats, timing);
    if (!createdBullets.has(i)) {
      createdBullets.add(i);
      destroyParticles.push(...Factory.createExplosions(pos.x, pos.y));
    }
    if (!isOffscreen(pos.x, pos.y)) Draw.bullet(pos);
  }
};

const drawHolds = (beats) => {
  for (const [i, hold] of sim.holds) {
    const note = pattern.patterns[i];
    Updater.holdMotes(hold);
    hold.x = note.x;
    hold.y = note.y;
    hold.judgeSkin = settings.game.judgeSkin;
    hold.heldBeats = beats - note.beat;
    Draw.holdEffect(hold);
  }
};

const drawPath = (ms) => {
  const end = lastAt(replay.track, ms);
  if (end < 1) return;
  ctx.save();
  ctx.lineWidth = Math.max(1, canvasW / 700);
  ctx.strokeStyle = "#ffffff";
  for (let i = end; i > 0; i--) {
    const a = replay.track[i - 1];
    const b = replay.track[i];
    const age = ms - b.seekMs;
    if (age > TRAIL_MS) break;
    const from = toCanvas(a.x, a.y);
    const to = toCanvas(b.x, b.y);
    ctx.globalAlpha = 0.6 * (1 - age / TRAIL_MS);
    ctx.beginPath();
    ctx.moveTo(from.cx, from.cy);
    ctx.lineTo(to.cx, to.cy);
    ctx.stroke();
  }
  ctx.restore();
};

const drawTrail = (ms) => {
  if (replay.track.length) drawPath(ms);
  const end = lastAt(replay.events, ms);
  ctx.save();
  for (let i = end; i >= 0; i--) {
    const event = replay.events[i];
    const age = ms - event.seekMs;
    if (age > TRAIL_MS) break;
    if (event.kind != "press" && event.kind != "empty" && event.kind != "release" && event.kind != "bullet") continue;
    const { cx, cy } = toCanvas(event.x, event.y);
    ctx.globalAlpha = 1 - age / TRAIL_MS;
    ctx.strokeStyle = event.kind == "bullet" ? JUDGE_COLORS.Miss : (JUDGE_COLORS[event.judge] ?? "#ffffff");
    ctx.lineWidth = Math.max(1, canvasW / 900);
    const r = canvasW / 160;
    ctx.beginPath();
    if (event.kind == "empty") {
      ctx.moveTo(cx - r, cy - r);
      ctx.lineTo(cx + r, cy + r);
      ctx.moveTo(cx + r, cy - r);
      ctx.lineTo(cx - r, cy + r);
    } else {
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
    }
    ctx.stroke();
  }
  ctx.restore();
};

const drawRadius = (cursor) => {
  const { cx, cy } = toCanvas(cursor.x, cursor.y);
  ctx.save();
  ctx.lineWidth = Math.max(1, canvasW / 1200);
  ctx.setLineDash([canvasW / 300, canvasW / 300]);
  ctx.strokeStyle = "rgba(255, 255, 255, 0.55)";
  ctx.beginPath();
  ctx.arc(cx, cy, canvasW * NOTE_RADIUS_RATIO, 0, Math.PI * 2);
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.strokeStyle = "rgba(255, 93, 108, 0.8)";
  ctx.beginPath();
  ctx.arc(cx, cy, canvasW * BULLET_RADIUS_RATIO, 0, Math.PI * 2);
  ctx.stroke();
  ctx.restore();
};

const drawScene = (ms) => {
  ctx.clearRect(0, 0, canvasW, canvasH);
  const beats = sim.renderBeatsAt(ms);
  const globalAlpha = timing.opacityAt(beats);
  ctx.lineWidth = 5;
  ctx.globalAlpha = globalAlpha;

  const textEnd = upperBound(pattern.triggers, beats);
  const textStart = lowerBound(pattern.triggers, beats - 32);
  for (let i = textStart; i < textEnd; i++) {
    const t = pattern.triggers[i];
    if (t.value == 5 && t.beat <= beats && beats <= t.beat + t.duration) Draw.triggerText(t);
  }

  drawNotes(beats, globalAlpha);
  drawBullets(beats);

  Updater.particles(destroyParticles);
  Updater.particles(clickParticles);
  Updater.particles(judgeParticles, settings.game.applyJudge);
  Draw.explosions(destroyParticles);
  drawHolds(beats);
  Draw.clickEffects(clickParticles);
  Draw.judges(judgeParticles);

  if (keyInput.length > 12) keyInput.splice(0, keyInput.length - 12);
  if (keyInput.length && keyInput[keyInput.length - 1].time != keyInputTime)
    keyInputTime = keyInput[keyInput.length - 1].time;
  Draw.keyInputUI(keyInput, keyInputTime);
  Draw.scorePanelUI({ score: sim.score, combo: sim.combo, difficulty: difficultyIndex }, albumImg);
  Draw.systemInfoUI({ speed: Number(timing.speedAt(beats).toFixed(2)), bpm: Number(timing.bpmAt(beats).toFixed(2)) });
  Draw.progressBarUI(Math.min(1, ms / songMs));

  const cursor = cursorAt(replay.path, ms);
  if ($("trailToggle").checked) drawTrail(ms);
  if ($("radiusToggle").checked) drawRadius(cursor);
  ctx.save();
  ctx.globalAlpha = cursor.gap > GUESS_GAP_MS ? 0.4 : 1;
  Draw.cursor(cursor, { isClicked: false, clickedMs });
  ctx.restore();
};

/* ---- Timeline ----------------------------------------------------------- */

const drawTimeline = (ms) => {
  const w = timelineCanvas.width;
  const h = timelineCanvas.height;
  const ratio = window.devicePixelRatio || 1;
  const pad = 16 * ratio;
  const span = w - pad * 2;
  const xAt = (t) => pad + (t / songMs) * span;
  const mid = h / 2;
  const tc = timelineCtx;
  tc.clearRect(0, 0, w, h);

  tc.fillStyle = "rgba(255, 255, 255, 0.04)";
  tc.fillRect(pad, 0, span, h);
  tc.strokeStyle = "rgba(255, 255, 255, 0.15)";
  tc.lineWidth = ratio;
  tc.beginPath();
  tc.moveTo(pad, mid);
  tc.lineTo(pad + span, mid);
  tc.stroke();

  tc.fillStyle = "rgba(255, 255, 255, 0.12)";
  for (const p of analysis.pauses) tc.fillRect(xAt(p.seekMs) - ratio, 0, 2 * ratio, h);

  const scale = (h / 2 - 6 * ratio) / TIMELINE_RANGE_MS;
  for (const p of analysis.presses) {
    const y = mid + Math.max(-TIMELINE_RANGE_MS, Math.min(TIMELINE_RANGE_MS, p.deltaMs)) * scale;
    tc.fillStyle = JUDGE_COLORS[p.judge] ?? "#ffffff";
    tc.globalAlpha = p.kind == "release" ? 0.5 : 0.9;
    tc.fillRect(xAt(p.seekMs) - ratio, y - ratio, 2 * ratio, 2 * ratio);
  }
  tc.globalAlpha = 1;

  for (const e of replay.events) {
    if (e.kind != "miss" && e.kind != "bullet") continue;
    tc.fillStyle = e.kind == "miss" ? JUDGE_COLORS.Miss : "#ff8a3d";
    tc.fillRect(xAt(e.seekMs) - ratio, e.kind == "miss" ? 0 : h - 6 * ratio, 2 * ratio, 6 * ratio);
  }

  tc.fillStyle = "#ffffff";
  tc.fillRect(xAt(ms) - ratio, 0, 2 * ratio, h);
};

let scrubbing = false;
const scrubTo = (e) => {
  const rect = timelineCanvas.getBoundingClientRect();
  const pad = 16;
  const t = ((e.clientX - rect.left - pad) / (rect.width - pad * 2)) * songMs;
  seekTo(t);
};
timelineCanvas.addEventListener("pointerdown", (e) => {
  if (!sim) return;
  scrubbing = true;
  timelineCanvas.setPointerCapture(e.pointerId);
  scrubTo(e);
});
timelineCanvas.addEventListener("pointermove", (e) => scrubbing && scrubTo(e));
timelineCanvas.addEventListener("pointerup", () => (scrubbing = false));

/* ---- Loop --------------------------------------------------------------- */

const loop = () => {
  requestAnimationFrame(loop);
  if (!sim || !Draw) return;
  const ms = currentMs();
  if (ms < sim.seekMs || ms - sim.seekMs > SILENT_JUMP_MS * speedMult * 4) {
    seekTo(ms);
  } else {
    sim.advanceTo(ms, playing ? liveHooks : null);
  }
  drawScene(ms);
  drawTimeline(ms);
  updateLiveCells();
  $("timeText").textContent = `${formatMs(ms)} / ${formatMs(songMs)}`;
};

requestAnimationFrame(loop);
