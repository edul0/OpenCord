for (const button of document.querySelectorAll("[data-dialog]")) {
  button.addEventListener("click", () => document.getElementById(button.dataset.dialog).showModal());
}
for (const button of document.querySelectorAll("[data-close]")) {
  button.addEventListener("click", () => button.closest("dialog").close());
}
const author = document.getElementById("author");
const historyPanel = document.getElementById("history");
const composer = author.form;
const messageField = composer.elements.text;
const draftKey = `orbit-draft:${historyPanel.dataset.url}`;
const authorError = document.getElementById("author-error");
const messageError = document.getElementById("message-error");
const connectionStatus = document.getElementById("connection-status");
const localStatus = connectionStatus?.closest(".local");

function hasVisibleText(value) {
  return /\S/u.test(value);
}

function showFieldError(field, target, message) {
  field.setCustomValidity(message);
  if (target) target.textContent = message;
}

function validateComposer() {
  if (!hasVisibleText(author.value)) {
    showFieldError(author, authorError, "Use de 1 a 32 caracteres no nome.");
  } else {
    showFieldError(author, authorError, "");
  }
  if (!hasVisibleText(messageField.value)) {
    showFieldError(messageField, messageError, "Use de 1 a 2000 caracteres na mensagem.");
  } else {
    showFieldError(messageField, messageError, "");
  }
}

function setConnection(state, label) {
  if (!connectionStatus || !localStatus) return;
  localStatus.dataset.connection = state;
  connectionStatus.textContent = label;
}

try {
  author.value = sessionStorage.getItem("orbit-author") || author.value;
  messageField.value = sessionStorage.getItem(draftKey) || messageField.value;
  author.form.addEventListener("submit", () => {
    sessionStorage.setItem("orbit-author", author.value);
    sessionStorage.removeItem(draftKey);
  });
  messageField.addEventListener("input", () => sessionStorage.setItem(draftKey, messageField.value));
} catch {
  // The form can still send messages if browser storage is disabled.
}
composer.elements.text.addEventListener("keydown", (event) => {
  if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
    event.preventDefault();
    composer.requestSubmit();
  }
});
composer.addEventListener("submit", (event) => {
  validateComposer();
  if (!composer.reportValidity()) event.preventDefault();
});
author.addEventListener("input", validateComposer);
messageField.addEventListener("input", validateComposer);
validateComposer();
messageField.focus();
historyPanel.scrollTop = historyPanel.scrollHeight;
let previousHistory = null;
let hadConnectionFailure = false;
async function refreshHistory() {
  try {
    if (document.visibilityState === "visible") {
      if (hadConnectionFailure) setConnection("reconnecting", "Reconectando");
      const response = await fetch(historyPanel.dataset.url, { signal: AbortSignal.timeout(2500) });
      if (response.ok) {
        const html = await response.text();
        if (html !== previousHistory && html !== historyPanel.innerHTML) {
          const atBottom = historyPanel.scrollHeight - historyPanel.scrollTop - historyPanel.clientHeight < 50;
          historyPanel.innerHTML = html;
          if (atBottom) historyPanel.scrollTop = historyPanel.scrollHeight;
        }
        previousHistory = html;
        hadConnectionFailure = false;
        setConnection("online", "Conectado");
      } else {
        hadConnectionFailure = true;
        setConnection("offline", "Sem conexão");
      }
    }
  } catch {
    hadConnectionFailure = true;
    setConnection("offline", "Sem conexão");
    // Retry on the next interval if the local server is restarting.
  } finally {
    setTimeout(refreshHistory, 1800);
  }
}
setTimeout(refreshHistory, 1800);
