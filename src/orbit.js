let historyVersion = 0;
let navigationVersion = 0;
let channelPath = location.pathname;
const drafts = new Map();
const channelContent = document.getElementById("channel-content");

function scrollHistory() {
  const panel = document.getElementById("history");
  if (panel) panel.scrollTop = panel.scrollHeight;
}
scrollHistory();

async function refreshHistory() {
  const panel = document.getElementById("history");
  if (!panel) return;
  const version = ++historyVersion;
  try {
    const response = await fetch(panel.dataset.url, { headers: profileHeaders(), signal: AbortSignal.timeout(2500) });
    if (!response.ok) return;
    const html = await response.text();
    if (!panel.isConnected || version !== historyVersion || html === panel.innerHTML) return;
    const atBottom = panel.scrollHeight - panel.scrollTop - panel.clientHeight < 50;
    panel.innerHTML = html;
    if (atBottom) panel.scrollTop = panel.scrollHeight;
  } catch {
    // The next poll retries after an interruption.
  }
}

async function pollHistory() {
  if (document.visibilityState === "visible") await refreshHistory();
  setTimeout(pollHistory, 1800);
}
setTimeout(pollHistory, 1800);

async function navigateChannel(url, push = true) {
  const version = ++navigationVersion;
  try {
    const response = await fetch(url, { headers: profileHeaders(), signal: AbortSignal.timeout(6000) });
    if (!response.ok) throw new Error("Canal indisponível");
    const next = new DOMParser().parseFromString(await response.text(), "text/html");
    if (version !== navigationVersion) return;
    const content = next.getElementById("channel-content");
    const call = next.getElementById("call");
    if (!content || !call) throw new Error("Canal indisponível");
    const draft = channelContent.querySelector("textarea")?.value;
    if (draft) drafts.set(channelPath, draft);
    else drafts.delete(channelPath);
    channelPath = new URL(url, location.href).pathname;
    channelContent.replaceChildren(...content.childNodes);
    channelContent.dataset.voice = content.dataset.voice;
    document.getElementById("channel-heading").replaceChildren(...next.getElementById("channel-heading").childNodes);
    for (const selector of [".channels", ".sidebar > header", ".servers", "#channel-dialog"]) {
      document.querySelector(selector).replaceChildren(...next.querySelector(selector).childNodes);
    }
    document.getElementById("manage-dialog")?.remove();
    const manager = next.getElementById("manage-dialog");
    if (manager) document.body.append(manager);
    const message = channelContent.querySelector("textarea");
    if (message) message.value = drafts.get(channelPath) || "";
    document.getElementById("channel-notice").textContent = "";
    document.title = next.title;
    if (push) history.pushState(null, "", url);
    callPanel.dataset.url = call.dataset.url;
    callPanel.dataset.name = call.dataset.name;
    syncCallPanel();
    scrollHistory();
    return true;
  } catch {
    if (version === navigationVersion) {
      document.getElementById("channel-notice").textContent = "Não foi possível abrir o canal. Confira seu acesso e tente novamente.";
    }
  }
}

document.addEventListener("click", (event) => {
  const link = event.target.closest("[data-channel]");
  if (link && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey) {
    event.preventDefault();
    const join = link.hasAttribute("data-join-voice");
    if (join) prepareCallSound();
    if (new URL(link.href).pathname !== channelPath) {
      navigateChannel(link.href).then((opened) => {
        if (opened && join) joinVoiceChannel();
      });
    } else if (join) {
      joinVoiceChannel();
    }
    return;
  }
  const open = event.target.closest("[data-dialog]");
  if (open) {
    if (open.dataset.dialog === "server-dialog" && !ownProfile) {
      document.getElementById("open-profile").click();
      profileStatus.textContent = "Salve seu perfil para criar um servidor.";
      return;
    }
    const dialog = document.getElementById(open.dataset.dialog);
    if (open.dataset.kind) dialog.querySelector('[name="kind"]').value = open.dataset.kind;
    if (dialog.id === "manage-dialog") setManagedChannel(dialog.querySelector("#manage-channel"));
    dialog.showModal();
  }
  const close = event.target.closest("[data-close]");
  if (close) close.closest("dialog").close();
});
window.addEventListener("popstate", () => navigateChannel(location.href, false));

function setManagedChannel(form) {
  const channel = form.elements.channel.selectedOptions[0];
  form.elements.category.value = channel.dataset.category;
  form.elements.role.value = channel.dataset.role;
}
document.addEventListener("change", (event) => {
  if (event.target.matches("#manage-channel [name=channel]")) setManagedChannel(event.target.form);
});

document.addEventListener("submit", async (event) => {
  const composer = event.target.closest(".composer");
  if (!composer) return;
  event.preventDefault();
  const message = composer.elements.text;
  const submit = composer.querySelector("[type=submit]");
  const sendStatus = composer.querySelector("#send-status");
  if (submit.disabled) return;
  const body = new URLSearchParams(new FormData(composer));
  composer.dataset.path = channelPath;
  sendStatus.textContent = "";
  submit.disabled = true;
  message.readOnly = true;
  try {
    const response = await fetch(composer.action, {
      method: "POST", body,
      headers: { ...profileHeaders(), Accept: "application/json" },
      redirect: "error", signal: AbortSignal.timeout(8000),
    });
    if (response.status !== 204) throw new Error("Envio indisponível");
    message.value = "";
    if (!composer.isConnected) drafts.delete(new URL(composer.dataset.path, location.href).pathname);
    await refreshHistory();
  } catch {
    sendStatus.textContent = "Envio não confirmado. Confira o histórico antes de tentar novamente.";
  } finally {
    message.readOnly = false;
    submit.disabled = false;
  }
});
document.addEventListener("keydown", (event) => {
  if (event.target.matches(".composer textarea") && event.key === "Enter" && !event.shiftKey && !event.isComposing) {
    event.preventDefault();
    event.target.form.requestSubmit();
  }
});
if ("serviceWorker" in navigator) navigator.serviceWorker.register("/sw.js").catch(() => {});
