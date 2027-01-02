/* global api, projectUrl, joini18n */
import { tell } from "../modules/dialog.js";

// A 4xx/5xx response body isn't guaranteed to be JSON (a proxy's HTML error page,
// for example), so check the status before parsing to avoid a misleading error.
function readJson(res) {
  if (!res.ok) {
    throw new Error(`${res.status} ${res.statusText}`);
  }
  return res.json();
}

document.addEventListener("DOMContentLoaded", () => {
  fetch(`${api}/auth/status`, {
    method: "GET",
    credentials: "include",
  })
    .then(readJson)
    .then((data) => {
      if (data.status == "Logined") {
        window.location.href = `${projectUrl}/game`;
      } else if (data.status == "Not logined") {
        window.location.href = projectUrl;
      }
      if (data.tempName && nameReg.test(data.tempName)) {
        document.getElementById("nickname").value = data.tempName;
      }
    })
    .catch((error) => {
      console.error(error);
    });
});

const nameReg = /^[a-zA-Z0-9_-]{5,12}$/;

document.getElementById("nickname").addEventListener(
  "blur",
  () => {
    requestAnimationFrame(() => {
      if (!nameReg.test(document.getElementById("nickname").value)) {
        document.getElementById("name").classList.add("show");
      } else {
        document.getElementById("name").classList.remove("show");
      }
    });
  },
  true,
);

let isJoining = false;

const check = () => {
  if (isJoining) return;
  if (!nameReg.test(document.getElementById("nickname").value)) {
    document.getElementById("name").classList.add("show");
  } else {
    document.getElementById("name").classList.remove("show");
    document.getElementById("nameExist").classList.remove("show");
    isJoining = true;
    fetch(`${api}/auth/join`, {
      method: "POST",
      credentials: "include",
      body: JSON.stringify({
        displayName: document.getElementById("nickname").value,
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
          isJoining = false;
          const reason = {
            "Exist Name": joini18n.nameExist,
            Duplicated: joini18n.nameExist,
            "Reserved Name": joini18n.nameReserved,
          }[data.error];
          if (reason) {
            const el = document.getElementById("nameExist");
            el.textContent = reason;
            el.style.display = "initial";
            el.classList.add("show");
          } else {
            console.error(data);
            tell({ title: joini18n.error });
          }
        }
      })
      .catch((error) => {
        isJoining = false;
        console.error(error);
        tell({ title: joini18n.error });
      });
  }
};

document.getElementById("submit").addEventListener("click", check);

document.addEventListener("keydown", (event) => {
  if (event.code == "Enter") {
    check();
  }
});
