/* global api, desktopLogin, desktopi18n */
import { startSignIn } from "../modules/signin.js";

/** How long the Windows game waits for the browser */
const LOGIN_LIMIT_SEC = 5 * 60;

const byId = (id) => document.getElementById(id);

const show = (view) => {
  byId("signin").classList.toggle("hide", view != "signin");
  byId("ask").classList.toggle("hide", view != "ask");
};

const answer = (params) => {
  const query = new URLSearchParams({ ...params, state: desktopLogin.state });
  window.location.replace(`http://127.0.0.1:${desktopLogin.port}/callback?${query}`);
};

const fail = (error) => {
  console.error(error);
  byId("statement").textContent = desktopi18n.failed;
  byId("note").textContent = desktopi18n.failedNote;
  byId("actions").remove();
};

const request = async (path, body) => {
  const res = await fetch(`${api}${path}`, {
    credentials: "include",
    ...(body && {
      method: "POST",
      body: JSON.stringify(body),
      headers: { "Content-Type": "application/json" },
    }),
  });
  const data = await res.json();
  if (!res.ok || data.result == "failed") throw new Error(data.description ?? data.error);
  return data;
};

const grant = async () => {
  byId("actions").classList.add("hide");
  byId("statement").textContent = desktopi18n.returning;
  const { code } = await request("/auth/desktop/grant", { challenge: desktopLogin.challenge });
  answer({ code });
};

const join = () => {
  const kept = encodeURIComponent(new URLSearchParams(desktopLogin));
  document.cookie = `desktop=${kept}; path=/game; max-age=${LOGIN_LIMIT_SEC}; samesite=lax`;
  window.location.replace("/join");
};

const logIn = async (jwt) => {
  await request("/auth/login", { jwt });
  const { status } = await request("/auth/status");
  if (status == "Not registered") join();
  else await grant();
};

const signIn = () => {
  byId("statement").textContent = desktopi18n.signIn;
  show("signin");
  return startSignIn({
    onCredential: (jwt) => logIn(jwt).catch(fail),
    onFail: (noticeId) => byId(noticeId).classList.remove("hide"),
  });
};

const ask = async () => {
  const { user } = await request("/user");
  byId("statement").textContent = desktopi18n.askAs.replace("{name}", () => user.nickname);
  show("ask");
};

const start = async () => {
  const { status } = await request("/auth/status");
  if (status == "Logined") await ask();
  else if (status == "Not registered") join();
  else await signIn();
};

byId("allow").addEventListener("click", () => grant().catch(fail));
byId("other").addEventListener("click", signIn);
byId("cancel").addEventListener("click", () => answer({ error: "denied" }));

start().catch(fail);
