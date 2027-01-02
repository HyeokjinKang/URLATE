/* global io, iziToast, game, cdn, lang, alias, socketi18n, toastTitles */
import "./toast.js";
import { ask } from "./dialog.js";
import { escapeHtml } from "./utils.js";

let isErrorOccurred = false;
let achievementCount = 0;

export const socket = io(game, {
  withCredentials: true,
});

const medalIcon = new Image();
medalIcon.src = "/images/icons/medal-solid.svg";
const achievementsContainer = document.createElement("div");
achievementsContainer.id = "achievementsContainer";
document.body.appendChild(achievementsContainer);

const endSession = async (message) => {
  await ask({ title: toastTitles.disconnected, message, buttons: ["OK"], isRequired: true });
  window.location.href = "/logout";
};

socket.on("connect", () => {
  if (isErrorOccurred) {
    iziToast.success({
      title: toastTitles.connected,
      message: socketi18n.connected,
      timeout: 2000,
    });
  }
});

socket.on("disconnect", (reason) => {
  if (reason === "io server disconnect") {
    endSession(socketi18n.error);
  } else if (reason === "io client disconnect") return;
  console.error("[Socket.IO] Disconnected from server");
  iziToast.warning({
    title: toastTitles.disconnected,
    message: socketi18n.reconnecting,
    timeout: 2000,
  });
  isErrorOccurred = true;
});

socket.on("connect_error", (err) => {
  // The server rejects an unauthenticated handshake outright, so there is
  // nothing to retry here -- reconnecting would just loop.
  if (err && (err.data?.code === "unauthorized" || err.message === "unauthorized")) {
    socket.disconnect();
    endSession(socketi18n.unauthorized);
    return;
  }
  console.error("[Socket.IO] Cannot connect to server");
  iziToast.error({
    title: toastTitles.connectionError,
    message: socketi18n.reconnecting,
    timeout: 2000,
  });
  // The library only retries by itself when the transport failed, not when the server rejected the handshake.
  if (!socket.active) setTimeout(() => socket.connect(), 1000);
  isErrorOccurred = true;
});

socket.on("connection:conflict", () => {
  socket.disconnect();
  endSession(socketi18n.conflict);
});

socket.on("connection:unauthorized", () => {
  socket.disconnect();
  endSession(socketi18n.unauthorized);
});

socket.on("achievement", (data) => {
  data = JSON.parse(data);
  for (const achievement of data) {
    JSON.parse(achievement.rewards).forEach((reward) => {
      [...document.getElementsByClassName("achievementOverlay")].forEach((element, i) => {
        element.style.bottom = `${7 * (i + 1)}vh`;
      });
      const div = document.createElement("div");
      div.classList.add("achievementOverlay");
      achievementsContainer.appendChild(div);
      document.getElementsByClassName("achievementOverlay")[achievementCount].innerHTML = `
        <div class="achievementInner">
          <div class="achievementInnerLeft">
            <div class="achievementMedal">
              <img src="/images/icons/medal-solid.svg" />
            </div>
            <div class="achievementContentVertical">
              <span class="achievementContentTitle">${escapeHtml(achievement[`title_${lang}`])}</span>
              <span class="achievementContentDesc">${escapeHtml(achievement[`detail_${lang}`])}</span>
            </div>
          </div>
          <div class="achievementLine"></div>
          <div class="achievementInnerRight">
            <span class="achievementRewardTitle">${escapeHtml(socketi18n[reward[0]])}</span>
            <span class="achievementRewardDesc">${rewardHTML(reward[0], reward[1])}</span>
          </div>
        </div>`;
      achievementCount++;
      setTimeout(() => {
        achievementCount--;
        document.getElementsByClassName("achievementOverlay")[0].remove();
      }, 4000);
    });
  }
});

const rewardHTML = (type, id) => {
  if (type == "alias") return escapeHtml(alias[id]);
  if (type == "banner") {
    return `<img class="achievementRewardBanner" src="${cdn}/banners/${encodeURIComponent(id)}.webp" alt="${escapeHtml(id)}" />`;
  }
  return "-";
};
