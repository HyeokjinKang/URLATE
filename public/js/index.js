/* global api, projectUrl, lang, loginFailed, loginError */
import { tell } from "../modules/dialog.js";
import { startSignIn } from "../modules/signin.js";

const isSafari = /^((?!chrome|android).)*safari/i.test(navigator.userAgent);

const canPlay = !isSafari && window.matchMedia("(pointer: fine)").matches;

function readJson(res) {
  if (!res.ok) {
    throw new Error(`${res.status} ${res.statusText}`);
  }
  return res.json();
}

const FEED_ORIGIN = "https://mirai.urlate.coupy.dev";
const FEED_LIMIT = 3;

function feedDate(iso) {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return null;
  const pad = (n) => String(n).padStart(2, "0");
  const y = at.getUTCFullYear();
  const m = pad(at.getUTCMonth() + 1);
  const d = pad(at.getUTCDate());
  return { attr: `${y}-${m}-${d}`, text: `${y}.${m}.${d}` };
}

function feedUrl(raw) {
  try {
    const url = new URL(raw);
    return url.origin === FEED_ORIGIN ? url.href : null;
  } catch {
    return null;
  }
}

function feedRow(entry) {
  const url = feedUrl(entry.url);
  const date = feedDate(entry.date);
  if (!url || !date || typeof entry.title !== "string" || !entry.title) {
    return null;
  }

  const row = document.createElement("li");
  row.className = "feed__row";

  const link = document.createElement("a");
  link.href = url;
  link.target = "_blank";
  link.rel = "noopener noreferrer";

  const time = document.createElement("time");
  time.className = "feed__date";
  time.dateTime = date.attr;
  time.textContent = date.text;

  const title = document.createElement("span");
  title.className = "feed__title";
  title.textContent = entry.title;

  link.append(time, title);
  row.append(link);
  return row;
}

function fillFeed(name) {
  const box = document.querySelector(`.feed__body[data-feed="${name}"]`);
  if (!box) return;
  const status = box.querySelector("[data-feed-status]");
  const list = box.querySelector("[data-feed-list]");
  const empty = box.querySelector("[data-feed-empty]");
  if (!status || !list || !empty) return;

  const settle = (shown) => {
    status.classList.add("hide");
    shown.classList.remove("hide");
    box.setAttribute("aria-busy", "false");
  };

  fetch(`${api}/${name}/${lang}?limit=${FEED_LIMIT}`)
    .then(readJson)
    .then((body) => {
      if (body.result != "success" || !Array.isArray(body.data)) {
        throw new Error(`Unexpected ${name} response.`);
      }
      const rows = body.data.map(feedRow).filter(Boolean);
      if (!rows.length) {
        settle(empty);
        return;
      }
      list.append(...rows);
      settle(list);
    })
    .catch((error) => {
      console.error(error);
      settle(empty);
    });
}

document.addEventListener("DOMContentLoaded", () => {
  if (!canPlay) {
    document.querySelector(".plate__enter").classList.add("is-unsupported");
    document.getElementById("unsupportedNotice").classList.remove("hide");
  }

  fillFeed("notices");
  fillFeed("posts");

  fetch(`${api}/auth/status`, {
    method: "GET",
    credentials: "include",
  })
    .then(readJson)
    .then((data) => {
      if (data.status == "Logined") {
        window.location.href = `${projectUrl}/game`;
      } else if (data.status == "Not registered") {
        window.location.href = `${projectUrl}/join`;
      }
    })
    .catch((error) => {
      console.error(error);
    });
});

function showNotice(id) {
  if (canPlay) {
    document.getElementById(id).classList.remove("hide");
  }
}

function handleCredentialResponse(authResult) {
  if (!canPlay) return;

  fetch(`${api}/auth/login`, {
    method: "POST",
    credentials: "include",
    body: JSON.stringify({
      jwt: authResult,
    }),
    headers: {
      "Content-Type": "application/json",
    },
  })
    .then((res) => res.json())
    .then((data) => {
      if (data.result == "success") {
        window.location.href = `${projectUrl}/game`;
      } else {
        tell({ title: loginFailed });
      }
    })
    .catch((error) => {
      console.error(error);
      tell({ title: loginError });
    });
}

startSignIn({ prompt: canPlay, onCredential: handleCredentialResponse, onFail: showNotice });
