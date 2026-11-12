const callPanel = document.getElementById("call");
const statusLabel = document.getElementById("call-status");
const joinButton = document.getElementById("join-call");
const leaveButton = document.getElementById("leave-call");
const remoteMedia = document.getElementById("remote-media");
const sharedScreens = document.getElementById("shared-screens");

const mediaButtons = [...callPanel.querySelectorAll("[data-media]")];
let activeCall;
let callAudio;

function prepareCallSound() {
  try {
    callAudio ||= new AudioContext();
    callAudio.resume().catch(() => {});
  } catch {}
}

function playJoinSound() {
  if (callAudio?.state !== "running") return;
  const now = callAudio.currentTime;
  for (const [index, frequency] of [523.25, 659.25, 783.99].entries()) {
    const time = now + index * 0.065;
    const tone = callAudio.createOscillator();
    const volume = callAudio.createGain();
    tone.type = "sine";
    tone.frequency.value = frequency;
    volume.gain.setValueAtTime(0, time);
    volume.gain.linearRampToValueAtTime(0.075, time + 0.015);
    volume.gain.exponentialRampToValueAtTime(0.001, time + 0.13);
    tone.connect(volume).connect(callAudio.destination);
    tone.start(time);
    tone.stop(time + 0.14);
  }
}

function participantTile(local = false) {
  const tile = document.createElement("article");
  tile.className = "participant-tile";
  const avatar = document.createElement("div");
  avatar.className = "avatar participant-avatar";
  const letter = document.createElement("span");
  const image = document.createElement("img");
  image.alt = "";
  image.hidden = true;
  avatar.append(letter, image);
  const name = document.createElement("strong");
  name.className = "participant-name";
  const video = document.createElement("video");
  video.autoplay = video.playsInline = true;
  video.muted = true;
  video.hidden = true;
  video.setAttribute("aria-label", local ? "Prévia local" : "Vídeo do participante");
  tile.append(avatar, video, name);
  remoteMedia.append(tile);
  const share = document.createElement("figure");
  share.className = "screen-share";
  share.hidden = true;
  const screenVideo = document.createElement("video");
  screenVideo.autoplay = screenVideo.playsInline = screenVideo.muted = true;
  screenVideo.controls = true;
  const caption = document.createElement("figcaption");
  share.append(screenVideo, caption);
  sharedScreens.append(share);
  return { tile, video, letter, image, name, local, share, screenVideo, caption };
}

function showParticipant(card, identity) {
  const name = identity?.name || "Visitante";
  card.name.textContent = card.local ? name + " (você)" : name;
  card.caption.textContent = card.local ? "Sua tela" : "Tela de " + name;
  card.screenVideo.setAttribute("aria-label", card.caption.textContent);
  card.letter.textContent = [...name][0]?.toUpperCase() || "V";
  if (identity?.avatar) card.image.src = identity.avatar;
  else card.image.removeAttribute("src");
  card.image.hidden = !identity?.avatar;
}

function syncCallPanel() {
  const voice = document.getElementById("channel-content").dataset.voice === "true";
  callPanel.hidden = !voice && !activeCall;
  const label = document.getElementById("active-voice");
  label.hidden = !activeCall;
  label.textContent = activeCall ? "Canal de voz: " + activeCall.name : "";
}

// The offer establishes the same slot order at both ends of each peer connection.
const mediaSlots = [["mic", "audio"], ["camera", "video"], ["screen", "video"]];
const capture = {
  mic: () => navigator.mediaDevices.getUserMedia({ audio: true }),
  camera: () => navigator.mediaDevices.getUserMedia({ video: true }),
  screen: () => navigator.mediaDevices.getDisplayMedia({ video: true }),
};

function updatePreview(call) {
  if (call.local) {
    for (const [mode, element] of [["camera", call.local.video], ["screen", call.local.screenVideo]]) {
      const track = call.tracks[mode];
      if (element.srcObject?.getVideoTracks()[0] !== track) {
        element.srcObject = track ? new MediaStream([track]) : null;
      }
    }
    call.local.video.hidden = !call.tracks.camera;
    call.local.share.hidden = !call.tracks.screen;
  }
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
  for (const button of mediaButtons) button.disabled = !call.ready;
}

function removePeer(call, id) {
  const peer = call.peers.get(id);
  if (!peer) return;
  call.peers.delete(id);
  peer.pc.close();
  peer.audio.srcObject = null;
  removeCard(peer.card);
  updateCall(call);
}

function removeCard(card) {
  card.video.srcObject = card.screenVideo.srcObject = null;
  card.tile.remove();
  card.share.remove();
}

function endCall(message) {
  const call = activeCall;
  activeCall = undefined;
  call?.socket?.close();
  if (call) {
    for (const id of call.peers.keys()) removePeer(call, id);
    stopTracks(call);
    if (call.local) removeCard(call.local);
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
  const card = participantTile();
  showParticipant(card);
  const audio = document.createElement("audio");
  audio.autoplay = true;
  card.tile.append(audio);
  const peer = { id, pc, card, audio, media: {}, candidates: [], queue: Promise.resolve() };
  call.peers.set(id, peer);
  pc.ontrack = ({ track, transceiver }) => {
    const slot = mediaSlots[pc.getTransceivers().indexOf(transceiver)]?.[0];
    const element = { mic: audio, camera: card.video, screen: card.screenVideo }[slot];
    if (!element) return;
    element.srcObject = new MediaStream([track]);
    track.addEventListener("unmute", () => {
      element.play().catch(() => {});
      updateRemoteMedia(peer);
    });
    track.addEventListener("mute", () => updateRemoteMedia(peer));
    updateRemoteMedia(peer);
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

function updateRemoteMedia(peer) {
  const { card, media } = peer;
  const visible = (element, enabled) => {
    const track = element.srcObject?.getVideoTracks()[0];
    return Boolean(enabled && track && !track.muted);
  };
  card.video.hidden = !visible(card.video, media.camera);
  card.share.hidden = !visible(card.screenVideo, media.screen);
}

function syncTracks(call, peer) {
  return Promise.all(peer.pc.getTransceivers().map(({ sender }, index) =>
    sender.replaceTrack(call.tracks[mediaSlots[index]?.[0]] || null)
  ));
}

function sendMediaState(call, peer) {
  send(call, peer, "media", {
    media: { camera: Boolean(call.tracks.camera), screen: Boolean(call.tracks.screen) },
  });
}

async function signal(call, peer, { type, description, candidate, media }) {
  if (!current(call, peer)) return;
  const { pc } = peer;
  if (type === "joined") {
    for (const [, kind] of mediaSlots) pc.addTransceiver(kind, { direction: "sendrecv" });
    await syncTracks(call, peer);
    await pc.setLocalDescription(await pc.createOffer());
    send(call, peer, "offer", { description: pc.localDescription });
    sendMediaState(call, peer);
  } else if (type === "offer" || type === "answer") {
    await pc.setRemoteDescription(description);
    if (type === "offer") {
      for (const transceiver of pc.getTransceivers()) transceiver.direction = "sendrecv";
      await syncTracks(call, peer);
      await pc.setLocalDescription(await pc.createAnswer());
      send(call, peer, "answer", { description: pc.localDescription });
      sendMediaState(call, peer);
    }
    for (const pending of peer.candidates.splice(0)) await pc.addIceCandidate(pending);
  } else if (type === "media") {
    peer.media = media;
    updateRemoteMedia(peer);
  } else if (type === "candidate") {
    if (pc.remoteDescription) await pc.addIceCandidate(candidate);
    else if (peer.candidates.length < 128) peer.candidates.push(candidate);
  }
}

function onSignal(call, data) {
  if (activeCall !== call) return;
  const message = JSON.parse(data);
  if (message.type === "ready") {
    call.ready = true;
    call.local = participantTile(true);
    showParticipant(call.local, message.identity);
    playJoinSound();
    updateCall(call);
    return;
  }
  if (message.type === "full") {
    endCall(`A chamada já atingiu o limite de ${message.limit} pessoas.`);
    return;
  }
  if (message.type === "left") {
    removePeer(call, message.peer);
    return;
  }
  const peer = connection(call, message.peer);
  if (message.identity) showParticipant(peer.card, message.identity);
  if (message.type === "joined") playJoinSound();
  peer.queue = peer.queue.then(() => signal(call, peer, message)).catch(() => {
    if (!current(call, peer)) return;
    removePeer(call, peer.id);
    statusLabel.textContent = "A conexão com um participante falhou durante a sinalização.";
  });
}

async function joinVoiceChannel() {
  const path = callPanel.dataset.url;
  if (activeCall?.path === path) return;
  if (activeCall) endCall("");
  prepareCallSound();
  if (!window.isSecureContext || !window.RTCPeerConnection || !navigator.mediaDevices) {
    statusLabel.textContent = "Use um navegador compatível em HTTPS para entrar na chamada.";
    return;
  }
  const call = { tracks: {}, peers: new Map(), name: callPanel.dataset.name, path, ready: false };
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
}
joinButton.addEventListener("click", joinVoiceChannel);

async function setMedia(call, mode, enabled) {
  let track;
  try {
    if (enabled) [track] = (await capture[mode]()).getTracks();
    if (activeCall !== call || !call.ready) return;
    const previous = call.tracks[mode];
    delete call.tracks[mode];
    if (track) {
      const captured = track;
      call.tracks[mode] = captured;
      captured.addEventListener("ended", () => {
        if (activeCall === call && call.tracks[mode] === captured) toggleMedia(call, mode, false);
      });
      track = undefined;
    }
    updatePreview(call);
    previous?.stop();
    const result = await Promise.allSettled([...call.peers.values()].map(async (peer) => {
      await syncTracks(call, peer);
      sendMediaState(call, peer);
    }));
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
