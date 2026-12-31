/* global api, googleClientId */

const STATE_REFRESH_MS = 1000 * 60 * 8;

const gsiLoaded = () => !!window.google?.accounts?.id;

const pageLoaded = () =>
  new Promise((resolve) => {
    if (document.readyState === "complete") resolve();
    else window.addEventListener("load", resolve, { once: true });
  });

const fetchState = async () => {
  const res = await fetch(`${api}/auth/state`, { method: "GET", credentials: "include" });
  if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
  const { state } = await res.json();
  if (typeof state !== "string" || !state) throw new Error("Missing sign-in state.");
  return state;
};

const renderButton = (state, onCredential) => {
  const gsi = window.google.accounts.id;
  gsi.initialize({
    client_id: googleClientId,
    callback: onCredential,
    nonce: state,
    context: "signin",
    ux_mode: "popup",
    use_fedcm_for_prompt: true,
  });

  const button = document.querySelector(".g_id_signin");
  const { clientWidth } = document.querySelector(".plate__enter");
  const width = Math.max(200, Math.min(400, Math.floor(clientWidth)));
  gsi.renderButton(button, { ...button.dataset, width, state });
};

/**
 * Render the Google button in `.g_id_signin` and keep its state fresh.
 *
 * @param {object} options
 * @param {boolean} [options.prompt] Also show the One Tap prompt
 * @param {(authResult: object) => void} options.onCredential
 * @param {(noticeId: "loginNotice" | "stateNotice") => void} options.onFail
 */
export const startSignIn = async ({ prompt = false, onCredential, onFail }) => {
  try {
    const [state] = await Promise.all([fetchState(), pageLoaded()]);
    if (!gsiLoaded()) {
      console.error("Google Identity Services failed to load.");
      onFail("loginNotice");
      return;
    }
    renderButton(state, onCredential);
  } catch (error) {
    console.error(error);
    onFail("stateNotice");
    return;
  }
  if (prompt) window.google.accounts.id.prompt();

  setInterval(() => {
    fetchState()
      .then((state) => {
        window.google.accounts.id.cancel();
        renderButton(state, onCredential);
      })
      .catch((error) => console.error(error));
  }, STATE_REFRESH_MS);
};
