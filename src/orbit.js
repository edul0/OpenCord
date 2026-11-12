for (const button of document.querySelectorAll("[data-dialog]")) {
  button.addEventListener("click", () => document.getElementById(button.dataset.dialog).showModal());
}
for (const button of document.querySelectorAll("[data-close]")) {
  button.addEventListener("click", () => button.closest("dialog").close());
}
const author = document.getElementById("author");
try {
  author.value = sessionStorage.getItem("orbit-author") || author.value;
  author.form.addEventListener("submit", () => sessionStorage.setItem("orbit-author", author.value));
} catch {
  // The form can still send messages if browser storage is disabled.
}
const composer = author.form;
composer.elements.text.addEventListener("keydown", (event) => {
  if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
    event.preventDefault();
    composer.requestSubmit();
  }
});
const historyPanel = document.getElementById("history");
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
