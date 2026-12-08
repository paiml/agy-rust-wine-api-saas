// Frontend behavior: the try-it widget and the signup form.
// The API key lives only in this browser tab's sessionStorage.

const API = (window.WINE_API_BASE || "").replace(/\/$/, "");
const KEY_STORAGE = "wine-api-key";

function savedKey() {
  try { return sessionStorage.getItem(KEY_STORAGE) || ""; } catch { return ""; }
}

function saveKey(key) {
  try { sessionStorage.setItem(KEY_STORAGE, key); } catch { /* storage blocked */ }
}

function showStatus(el, text, ok) {
  el.textContent = text;
  el.className = "status " + (ok ? "ok" : "err");
}

// --- Try-it widget (index.html) ---------------------------------------------
const tryForm = document.querySelector("#try-it");
if (tryForm) {
  const keyInput = tryForm.querySelector("#try-key");
  const endpoint = tryForm.querySelector("#try-endpoint");
  const status = document.querySelector("#try-status");
  const output = document.querySelector("#try-output");
  keyInput.value = savedKey();

  tryForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const key = keyInput.value.trim();
    saveKey(key);
    output.textContent = "Loading…";
    try {
      const response = await fetch(API + endpoint.value, {
        headers: key ? { "x-api-key": key } : {},
      });
      const body = await response.json();
      showStatus(status, `${response.status} ${response.statusText}`, response.ok);
      output.textContent = JSON.stringify(body, null, 2);
    } catch (err) {
      showStatus(status, `Could not reach the API at ${API}`, false);
      output.textContent = String(err);
    }
  });
}

// --- Signup form (signup.html) ----------------------------------------------
const signupForm = document.querySelector("#signup");
if (signupForm) {
  const plan = signupForm.querySelector("#plan");
  const requested = new URLSearchParams(location.search).get("plan");
  if (requested === "pro" || requested === "free") plan.value = requested;

  const status = document.querySelector("#signup-status");
  const result = document.querySelector("#signup-result");

  signupForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const email = signupForm.querySelector("#email").value.trim();
    try {
      const response = await fetch(API + "/signup", {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ email, plan: plan.value }),
      });
      const body = await response.json();
      if (!response.ok) {
        showStatus(status, body.error || `Signup failed (${response.status})`, false);
        return;
      }
      saveKey(body.api_key);
      showStatus(status, `Your ${body.plan} key is ready: ${body.requests_per_minute} requests per minute.`, true);
      result.hidden = false;
      result.querySelector(".key").textContent = body.api_key;
      signupForm.hidden = true;
    } catch (err) {
      showStatus(status, `Could not reach the API at ${API}`, false);
    }
  });

  const copy = document.querySelector("#copy-key");
  copy?.addEventListener("click", async () => {
    const key = result.querySelector(".key").textContent;
    try {
      await navigator.clipboard.writeText(key);
      copy.textContent = "Copied";
    } catch {
      copy.textContent = "Select and copy it manually";
    }
  });
}
