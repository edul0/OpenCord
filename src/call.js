const callPanel = document.getElementById("call");
const statusLabel = document.getElementById("call-status");
const joinButton = document.getElementById("join-call");
const leaveButton = document.getElementById("leave-call");
const remoteMedia = document.getElementById("remote-media");
const preview = document.getElementById("local-video");
const mediaButtons = [...callPanel.querySelectorAll("[data-media]")];
let activeCall;

function syncCallPanel() {
  const voice = document.getElementById("channel-content").dataset.voice === "true";
  callPanel.hidden = !voice && !activeCall;
  const label = document.getElementById("active-voice");
  label.hidden = !activeCall;
  label.textContent = activeCall ? "Canal de voz: " + activeCall.name : "";
}

const kinds = ["audio", "video"];
const capture = {
  mic: () => navigator.mediaDevices.getUserMedia({ audio: true }),
  camera: () => navigator.mediaDevices.getUserMedia({ video: true }),
  screen: () => navigator.mediaDevices.getDisplayMedia({ video: true }),
};

function updatePreview(call) {
  const video = call?.tracks.screen || call?.tracks.camera;
  preview.srcObject = video ? new MediaStream([video]) : null;
  preview.hidden = !video;
  for (const button of mediaButtons) {
    button.setAttribute("aria-pressed", String(Boolean(call?.tracks[button.dataset.media])));
  }
}

function stopTracks(call) {
  for (const track of Object.values(call.tracks)) track.stop();
  call.tracks = {};
  updatePreview(call);
}

function updateCall(call) {
  const connected = [...call.peers.values()].filter(({ pc }) => pc.connectionState === "connected").length;
  const waiting = call.peers.size - connected;
  const message = connected
    ? `${connected + 1} pessoas conectadas${waiting ? ` · ${waiting} em conexão` : ""}.`
    : waiting ? "Conectando aos participantes…" : "Aguardando outras pessoas entrarem neste canal…";
  statusLabel.textContent = message;
  for (const button of mediaButtons) button.disabled = !connected;
}

function removePeer(call, id) {
  const peer = call.peers.get(id);
  if (!peer) return;
  call.peers.delete(id);
  peer.pc.close();
  peer.video.srcObject = null;
  peer.video.remove();
  if (!call.peers.size) stopTracks(call);
  updateCall(call);
}

function endCall(message) {
  const call = activeCall;
  activeCall = undefined;
  call?.socket?.close();
  if (call) {
    for (const id of call.peers.keys()) removePeer(call, id);
    stopTracks(call);
  }
  joinButton.disabled = false;
  leaveButton.hidden = true;
  for (const button of mediaButtons) button.disabled = true;
  statusLabel.textContent = message;
  syncCallPanel();
}

function current(call, peer) {
  return activeCall === call && call.peers.get(peer.id) === peer;
}

function send(call, peer, type, fields) {
  if (current(call, peer) && call.socket.readyState === WebSocket.OPEN) {
    call.socket.send(JSON.stringify({ type, target: peer.id, ...fields }));
  }
}

function connection(call, id) {
  const existing = call.peers.get(id);
  if (existing) return existing;
  const pc = new RTCPeerConnection(call.config);
  const remote = new MediaStream();
  const video = document.createElement("video");
  video.autoplay = video.controls = video.playsInline = true;
  video.hidden = true;
  video.setAttribute("aria-label", "Mídia de participante");
  video.srcObject = remote;
  remoteMedia.append(video);
  const peer = { id, pc, video, candidates: [], queue: Promise.resolve() };
  call.peers.set(id, peer);
  pc.ontrack = ({ track }) => {
    remote.addTrack(track);
    track.addEventListener("unmute", () => { video.hidden = false; }, { once: true });
  };
  pc.onicecandidate = ({ candidate }) => {
    if (candidate) send(call, peer, "candidate", { candidate });
  };
  pc.onconnectionstatechange = () => {
    if (!current(call, peer)) return;
    if (pc.connectionState === "failed") {
      removePeer(call, id);
      statusLabel.textContent = "A conexão com um participante falhou. Entre novamente para tentar reconectar.";
    } else {
      updateCall(call);
    }
  };
  updateCall(call);
  return peer;
}

function syncTracks(call, peer) {
  return Promise.all(peer.pc.getTransceivers().map(({ sender, receiver }) => {
    const track = receiver.track.kind === "audio"
      ? call.tracks.mic : call.tracks.screen || call.tracks.camera;
    return sender.replaceTrack(track || null);
  }));
}

async function signal(call, peer, { type, description, candidate }) {
  if (!current(call, peer)) return;
  const { pc } = peer;
  if (type === "joined") {
    for (const kind of kinds) pc.addTransceiver(kind, { direction: "sendrecv" });
    await syncTracks(call, peer);
    await pc.setLocalDescription(await pc.createOffer());
    send(call, peer, "offer", { description: pc.localDescription });
  } else if (type === "offer" || type === "answer") {
    await pc.setRemoteDescription(description);
    if (type === "offer") {
      for (const transceiver of pc.getTransceivers()) transceiver.direction = "sendrecv";
      await syncTracks(call, peer);
      await pc.setLocalDescription(await pc.createAnswer());
      send(call, peer, "answer", { description: pc.localDescription });
    }
    for (const pending of peer.candidates.splice(0)) await pc.addIceCandidate(pending);
  } else if (type === "candidate") {
    if (pc.remoteDescription) await pc.addIceCandidate(candidate);
    else if (peer.candidates.length < 128) peer.candidates.push(candidate);
  }
}

function onSignal(call, data) {
  if (activeCall !== call) return;
  const message = JSON.parse(data);
  if (message.type === "full") {
    endCall(`A chamada já atingiu o limite de ${message.limit} pessoas.`);
    return;
  }
  if (message.type === "left") {
    removePeer(call, message.peer);
    return;
  }
  const peer = connection(call, message.peer);
  peer.queue = peer.queue.then(() => signal(call, peer, message)).catch(() => {
    if (!current(call, peer)) return;
    removePeer(call, peer.id);
    statusLabel.textContent = "A conexão com um participante falhou durante a sinalização.";
  });
}

joinButton.addEventListener("click", async () => {
  if (!window.isSecureContext || !window.RTCPeerConnection || !navigator.mediaDevices) {
    statusLabel.textContent = "Use um navegador compatível em HTTPS para entrar na chamada.";
    return;
  }
  const call = { tracks: {}, peers: new Map(), name: callPanel.dataset.name };
  const path = callPanel.dataset.url;
  activeCall = call;
  syncCallPanel();
  joinButton.disabled = true;
  leaveButton.hidden = false;
  statusLabel.textContent = "Entrando na chamada…";
  try {
    const response = await fetch("/ice", { signal: AbortSignal.timeout(8000) });
    if (!response.ok) throw new Error("ICE indisponível");
    call.config = await response.json();
    if (activeCall !== call) return;
    const url = new URL(path, location.href);
    url.protocol = location.protocol === "https:" ? "wss:" : "ws:";
    const socket = call.socket = new WebSocket(url);
    socket.onopen = () => { if (activeCall === call) updateCall(call); };
    socket.onclose = () => {
      if (activeCall === call) endCall("A sinalização foi encerrada. Entre novamente para continuar.");
    };
    socket.onmessage = ({ data }) => onSignal(call, data);
  } catch {
    if (activeCall === call) endCall("Não foi possível entrar na chamada.");
  }
});

async function setMedia(call, mode, enabled) {
  let track;
  try {
    if (enabled) [track] = (await capture[mode]()).getTracks();
    if (activeCall !== call || !call.peers.size) return;
    const previous = [];
    for (const name of mode === "mic" ? ["mic"] : ["camera", "screen"]) {
      if (call.tracks[name]) previous.push(call.tracks[name]);
      delete call.tracks[name];
    }
    if (track) {
      const captured = track;
      call.tracks[mode] = captured;
      captured.addEventListener("ended", () => {
        if (activeCall === call && call.tracks[mode] === captured) toggleMedia(call, mode, false);
      });
      track = undefined;
    }
    updatePreview(call);
    for (const old of previous) old.stop();
    const result = await Promise.allSettled([...call.peers.values()].map((peer) => syncTracks(call, peer)));
    if (activeCall === call && result.some(({ status }) => status === "rejected")) {
      statusLabel.textContent = "Alguns participantes podem não receber a mídia atual.";
    }
  } finally {
    track?.stop();
  }
}

function toggleMedia(call, mode, enabled) {
  if (call.mediaBusy) {
    if (!enabled) call.mediaBusy.finally(() => {
      if (activeCall === call && call.tracks[mode]?.readyState === "ended") toggleMedia(call, mode, false);
    });
    return;
  }
  call.mediaBusy = setMedia(call, mode, enabled).catch(() => {
    if (activeCall === call) statusLabel.textContent = "Não foi possível alterar a mídia. Verifique as permissões.";
  }).finally(() => { call.mediaBusy = undefined; });
}

for (const button of mediaButtons) {
  const mode = button.dataset.media;
  button.hidden = mode === "screen" && !navigator.mediaDevices?.getDisplayMedia;
  button.addEventListener("click", () => {
    const call = activeCall;
    if (call && !button.disabled) toggleMedia(call, mode, !call.tracks[mode]);
  });
}
leaveButton.addEventListener("click", () => endCall("Você saiu da chamada."));
window.addEventListener("pagehide", () => {
  if (activeCall) endCall("Você saiu da chamada.");
});
