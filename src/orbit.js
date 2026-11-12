for (const button of document.querySelectorAll("[data-dialog]")) {
  button.addEventListener("click", () => document.getElementById(button.dataset.dialog).showModal());
}
for (const button of document.querySelectorAll("[data-close]")) {
  button.addEventListener("click", () => button.closest("dialog").close());
}

const author = document.getElementById("author");
const composer = author.form;
const message = composer.elements.text;
const submit = composer.querySelector("[type=submit]");
const sendStatus = document.getElementById("send-status");
const historyPanel = document.getElementById("history");
historyPanel.scrollTop = historyPanel.scrollHeight;
try {
  author.value = sessionStorage.getItem("orbit-author") || author.value;
} catch {
  // The form can still send messages if browser storage is disabled.
}

composer.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (submit.disabled) return;
  try { sessionStorage.setItem("orbit-author", author.value); } catch {}
  const body = new URLSearchParams(new FormData(composer));
  sendStatus.textContent = "";
  submit.disabled = true;
  message.readOnly = true;
  try {
    const response = await fetch(composer.action, {
      method: "POST",
      body,
      headers: { Accept: "application/json" },
      redirect: "error",
      signal: AbortSignal.timeout(8000),
    });
    if (response.status !== 204) throw new Error("Envio indisponível");
    message.value = "";
    await refreshHistory();
  } catch {
    sendStatus.textContent = "Envio não confirmado. Confira o histórico antes de tentar novamente.";
  } finally {
    message.readOnly = false;
    submit.disabled = false;
  }
});
message.addEventListener("keydown", (event) => {
  if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
    event.preventDefault();
    composer.requestSubmit();
  }
});

let requestVersion = 0;
let appliedVersion = 0;
let previousHistory = null;
async function refreshHistory() {
  const version = ++requestVersion;
  try {
    const response = await fetch(historyPanel.dataset.url, { signal: AbortSignal.timeout(2500) });
    if (!response.ok) return;
    const html = await response.text();
    if (version < appliedVersion) return;
    appliedVersion = version;
    if (html === previousHistory) return;
    const atBottom = historyPanel.scrollHeight - historyPanel.scrollTop - historyPanel.clientHeight < 50;
    historyPanel.innerHTML = html;
    if (atBottom) historyPanel.scrollTop = historyPanel.scrollHeight;
    previousHistory = html;
  } catch {
    // The next poll retries after an interruption.
  }
}

async function pollHistory() {
  if (document.visibilityState === "visible") await refreshHistory();
  setTimeout(pollHistory, 1800);
}
setTimeout(pollHistory, 1800);
if ("serviceWorker" in navigator) navigator.serviceWorker.register("/sw.js").catch(() => {});
