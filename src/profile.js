const profileDialog = document.getElementById("profile-dialog");
const profileForm = document.getElementById("profile-form");
const profileStatus = document.getElementById("profile-status");
let ownProfile;
let profileRequest = 0;
const mediaDraft = { banner: undefined, avatar: undefined };
const previewUrls = {};
const editors = [
  [document.getElementById("edit-banner"), document.getElementById("banner-options")],
  [document.getElementById("edit-avatar"), document.getElementById("avatar-options")],
];

function profileHeaders() {
  try {
    let key = localStorage.getItem("viscall-profile-key");
    if (!key) {
      key = [...crypto.getRandomValues(new Uint8Array(32))]
        .map((byte) => byte.toString(16).padStart(2, "0")).join("");
      localStorage.setItem("viscall-profile-key", key);
    }
    return { "X-Viscall-Profile": key };
  } catch {
    return {};
  }
}

function initial(name) {
  return [...name][0]?.toUpperCase() || "V";
}

function setProfileImage(element, url) {
  element.hidden = !url;
  if (url) element.src = url;
  else element.removeAttribute("src");
}

function closeMediaOptions() {
  for (const [button, options] of editors) {
    button.setAttribute("aria-expanded", "false");
    options.hidden = true;
  }
}

function clearPreviews() {
  for (const key of Object.keys(previewUrls)) {
    URL.revokeObjectURL(previewUrls[key]);
    delete previewUrls[key];
  }
}

function renderProfile(profile, editing) {
  clearPreviews();
  closeMediaOptions();
  for (const [button] of editors) button.hidden = !editing;
  const name = profile?.name || "Visitante";
  const bio = profile?.bio || "";
  const color = profile?.color || "#5656dc";
  const image = document.getElementById("profile-banner-image");
  document.getElementById("profile-name").textContent = name;
  document.getElementById("profile-bio").textContent = bio;
  document.getElementById("profile-initial").textContent = initial(name);
  document.getElementById("profile-banner").style.backgroundColor = color;
  setProfileImage(image, profile?.banner);
  setProfileImage(document.getElementById("profile-avatar-image"), profile?.avatar);
  profileForm.hidden = !editing;
  document.getElementById("close-profile").hidden = editing;
  if (editing) {
    profileForm.reset();
    mediaDraft.banner = mediaDraft.avatar = undefined;
    profileForm.elements.name.value = profile?.name || "";
    profileForm.elements.bio.value = bio;
    profileForm.elements.color.value = color;
    profileStatus.textContent = "";
  }
}

async function loadOwnProfile() {
  const response = await fetch("/profile/me", { headers: profileHeaders() });
  if (!response.ok) throw new Error("Perfil indisponível");
  ownProfile = await response.json();
  const name = ownProfile?.name || "Visitante";
  document.getElementById("my-name").textContent = name;
  document.getElementById("my-initial").textContent = initial(name);
  setProfileImage(document.getElementById("my-avatar-image"), ownProfile?.avatar);
}

document.getElementById("open-profile").addEventListener("click", () => {
  profileRequest++;
  renderProfile(ownProfile, true);
  profileDialog.showModal();
});
document.addEventListener("click", async (event) => {
  const button = event.target.closest("[data-profile]");
  if (!button) return;
  const version = ++profileRequest;
  try {
    const response = await fetch("/profile/" + encodeURIComponent(button.dataset.profile));
    if (!response.ok) return;
    const profile = await response.json();
    if (version !== profileRequest) return;
    renderProfile(profile, false);
    if (!profileDialog.open) profileDialog.showModal();
  } catch {}
});

async function compressPhoto(file, width, height) {
  if (file.size > 12 * 1024 * 1024) throw new Error("Escolha uma imagem de até 12 MB.");
  const bitmap = await createImageBitmap(file);
  try {
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const scale = Math.max(canvas.width / bitmap.width, canvas.height / bitmap.height);
    const scaledWidth = bitmap.width * scale;
    const scaledHeight = bitmap.height * scale;
    const ctx = canvas.getContext("2d");
    ctx.drawImage(bitmap, (width - scaledWidth) / 2, (height - scaledHeight) / 2, scaledWidth, scaledHeight);
    return canvas.toDataURL("image/jpeg", 0.72).split(",")[1];
  } finally {
    bitmap.close();
  }
}

function updateMediaDraft(kind, file) {
  if (previewUrls[kind]) URL.revokeObjectURL(previewUrls[kind]);
  previewUrls[kind] = file ? URL.createObjectURL(file) : undefined;
  mediaDraft[kind] = file;
  setProfileImage(document.getElementById("profile-" + kind + "-image"), previewUrls[kind]);
  closeMediaOptions();
}

for (const [button, options] of editors) {
  button.addEventListener("click", () => {
    const show = options.hidden;
    closeMediaOptions();
    options.hidden = !show;
    button.setAttribute("aria-expanded", String(show));
  });
  options.addEventListener("click", (event) => {
    const pick = event.target.closest("[data-pick]");
    const remove = event.target.closest("[data-remove-media]");
    if (pick) profileForm.elements[pick.dataset.pick].click();
    if (remove) updateMediaDraft(remove.dataset.removeMedia, null);
  });
}
profileDialog.addEventListener("close", clearPreviews);
profileForm.elements.color.addEventListener("input", (event) => {
  document.getElementById("profile-banner").style.backgroundColor = event.target.value;
});
for (const name of ["image", "gif", "avatar"]) {
  profileForm.elements[name].addEventListener("change", (event) => {
    const file = event.target.files[0];
    if (!file) return;
    if (name === "gif" && (file.type !== "image/gif" || file.size > 1024 * 1024)) {
      profileStatus.textContent = "Escolha um GIF de até 1 MB.";
      return;
    }
    profileStatus.textContent = "";
    updateMediaDraft(name === "avatar" ? "avatar" : "banner", file);
    event.target.value = "";
  });
}

async function encodeBanner(file) {
  if (file === undefined) return "keep";
  if (file === null) return "";
  if (file.type !== "image/gif") return compressPhoto(file, 960, 320);
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result.split(",")[1]);
    reader.onerror = () => reject(new Error("Não foi possível ler o GIF."));
    reader.readAsDataURL(file);
  });
}

profileForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const submit = profileForm.querySelector('[type="submit"]');
  const fields = profileForm.elements;
  submit.disabled = true;
  profileStatus.textContent = "";
  try {
    const banner = await encodeBanner(mediaDraft.banner);
    const avatar = mediaDraft.avatar === undefined ? "keep" : mediaDraft.avatar
      ? await compressPhoto(mediaDraft.avatar, 256, 256) : "";
    const body = new URLSearchParams({
      name: fields.name.value, bio: fields.bio.value, color: fields.color.value, banner, avatar,
    });
    const response = await fetch("/profile", { method: "POST", body, headers: profileHeaders() });
    if (!response.ok) throw new Error(await response.text());
    await loadOwnProfile();
    renderProfile(ownProfile, false);
  } catch (error) {
    profileStatus.textContent = error.message || "Não foi possível salvar o perfil.";
  } finally {
    submit.disabled = false;
  }
});
loadOwnProfile().catch(() => {});
