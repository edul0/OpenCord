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

function hasVisibleText(value) {
  return /\S/u.test(value);
}

function validateComposer() {
  if (!hasVisibleText(author.value)) {
    author.setCustomValidity("Use de 1 a 32 caracteres no nome.");
  } else {
    author.setCustomValidity("");
  }
  if (!hasVisibleText(messageField.value)) {
    messageField.setCustomValidity("Use de 1 a 2000 caracteres na mensagem.");
  } else {
    messageField.setCustomValidity("");
  }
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
async function refreshHistory() {
  try {
    if (document.visibilityState === "visible") {
      const response = await fetch(historyPanel.dataset.url, { signal: AbortSignal.timeout(2500) });
      if (response.ok) {
        const html = await response.text();
        if (html !== previousHistory && html !== historyPanel.innerHTML) {
          const atBottom = historyPanel.scrollHeight - historyPanel.scrollTop - historyPanel.clientHeight < 50;
          historyPanel.innerHTML = html;
          if (atBottom) historyPanel.scrollTop = historyPanel.scrollHeight;
        }
        previousHistory = html;
      }
    }
  } catch {
    // Retry on the next interval if the local server is restarting.
  } finally {
    setTimeout(refreshHistory, 1800);
  }
}
setTimeout(refreshHistory, 1800);
