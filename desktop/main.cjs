const { app, BrowserWindow, desktopCapturer, dialog, screen } = require("electron");

const site = "https://viscall.vistall.com.br";
const sameOrigin = (url) => URL.canParse(url) && new URL(url).origin === site;

app.whenReady().then(async () => {
  const window = new BrowserWindow({
    width: 1150,
    height: 800,
    backgroundColor: "#202127",
    autoHideMenuBar: true,
    webPreferences: { sandbox: true, contextIsolation: true, nodeIntegration: false },
  });
  const contents = window.webContents;
  contents.setWindowOpenHandler(() => ({ action: "deny" }));
  for (const event of ["will-navigate", "will-redirect"]) {
    contents.on(event, (navigation) => {
      if (!sameOrigin(navigation.url)) navigation.preventDefault();
    });
  }
  contents.session.setPermissionCheckHandler((requester, permission, origin, details) =>
    requester === contents && ["media", "display-capture"].includes(permission) && sameOrigin(origin) && details.isMainFrame
  );
  contents.session.setPermissionRequestHandler(async (requester, permission, callback, details) => {
    if (requester !== contents || !details.isMainFrame
        || !sameOrigin(details.requestingUrl)) return callback(false);
    if (permission === "display-capture") return callback(true);
    if (permission !== "media") return callback(false);
    try {
      const { response } = await dialog.showMessageBox(window, {
        type: "question",
        message: "Permitir que o Viscall use o microfone ou a câmera solicitados?",
        buttons: ["Cancelar", "Permitir"],
        defaultId: 0,
        cancelId: 0,
      });
      callback(response === 1 && !contents.isDestroyed() && sameOrigin(contents.getURL()));
    } catch {
      callback(false);
    }
  });
  contents.session.setDisplayMediaRequestHandler(async (request, callback) => {
    if (!sameOrigin(request.securityOrigin) || !request.userGesture || !request.frame
        || request.frame.parent) return callback(null);
    try {
      const { response } = await dialog.showMessageBox(window, {
        type: "question",
        message: "Compartilhar toda a tela principal com os participantes da chamada?",
        buttons: ["Cancelar", "Compartilhar"],
        defaultId: 0,
        cancelId: 0,
      });
      if (response !== 1 || contents.isDestroyed() || !sameOrigin(contents.getURL())) return callback(null);
      const sources = await desktopCapturer.getSources({ types: ["screen"], thumbnailSize: { width: 0, height: 0 } });
      const source = sources.find((item) => item.display_id === String(screen.getPrimaryDisplay().id));
      callback(source ? { video: source } : null);
    } catch {
      callback(null);
    }
  });
  try {
    await window.loadURL(site);
  } catch {
    if (!window.isDestroyed()) {
      await dialog.showMessageBox(window, {
        type: "error",
        message: "Não foi possível abrir o Viscall. Confira a conexão e se o serviço está online.",
      });
      app.quit();
    }
  }
});

app.on("window-all-closed", () => app.quit());
