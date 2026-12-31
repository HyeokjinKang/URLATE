/* global api, desktopLogin, desktopi18n */
const question = document.getElementById("question");
const note = document.getElementById("note");
const actions = document.getElementById("actions");
const allow = document.getElementById("allow");
const deny = document.getElementById("deny");

const answer = (params) => {
  const query = new URLSearchParams({ ...params, state: desktopLogin.state });
  window.location.replace(`http://127.0.0.1:${desktopLogin.port}/callback?${query}`);
};

const fail = (error) => {
  console.error(error);
  question.textContent = desktopi18n.failed;
  note.textContent = desktopi18n.failedNote;
  actions.remove();
};

const request = async (path, options) => {
  const res = await fetch(`${api}${path}`, { credentials: "include", ...options });
  const data = await res.json();
  if (data.result != "success") throw new Error(data.description ?? data.error);
  return data;
};

request("/user")
  .then(({ user }) => {
    question.textContent = desktopi18n.askAs.replace("{name}", () => user.nickname);
    allow.disabled = false;
    allow.focus();
  })
  .catch(fail);

allow.addEventListener("click", () => {
  allow.disabled = true;
  request("/auth/desktop/grant", {
    method: "POST",
    body: JSON.stringify({ challenge: desktopLogin.challenge }),
    headers: { "Content-Type": "application/json" },
  })
    .then(({ code }) => answer({ code }))
    .catch(fail);
});

deny.addEventListener("click", () => answer({ error: "denied" }));
