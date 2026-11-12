const profileDialog = document.getElementById("profile-dialog");
const profileForm = document.getElementById("profile-form");
const profileStatus = document.getElementById("profile-status");
let ownProfile;
let profileRequest = 0;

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

function renderProfile(profile, editing) {
  const name = profile?.name || "Visitante";
  const bio = profile?.bio || "";
  const color = profile?.color || "#5656dc";
  const image = document.getElementById("profile-banner-image");
  document.getElementById("profile-name").textContent = name;
  document.getElementById("profile-bio").textContent = bio;
  document.getElementById("profile-initial").textContent = initial(name);
  document.getElementById("profile-banner").style.backgroundColor = color;
  image.hidden = !profile?.banner;
  if (profile?.banner) image.src = profile.banner;
  else image.removeAttribute("src");
  profileForm.hidden = !editing;
  document.getElementById("close-profile").hidden = editing;
  if (editing) {
    profileForm.reset();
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

async function makeBanner(file) {
  if (file.size > 12 * 1024 * 1024) throw new Error("Escolha uma imagem de até 12 MB.");
  const bitmap = await createImageBitmap(file);
  try {
    const canvas = document.createElement("canvas");
    canvas.width = 960;
    canvas.height = 320;
    const scale = Math.max(canvas.width / bitmap.width, canvas.height / bitmap.height);
    const width = bitmap.width * scale;
    const height = bitmap.height * scale;
    canvas.getContext("2d").drawImage(bitmap, (canvas.width - width) / 2, (canvas.height - height) / 2, width, height);
    return canvas.toDataURL("image/jpeg", 0.72).split(",")[1];
  } finally {
    bitmap.close();
  }
}

profileForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const submit = profileForm.querySelector('[type="submit"]');
  const fields = profileForm.elements;
  submit.disabled = true;
  profileStatus.textContent = "";
  try {
    const banner = fields.remove.checked ? "" : fields.image.files[0] ? await makeBanner(fields.image.files[0]) : "keep";
    const body = new URLSearchParams({
      name: fields.name.value, bio: fields.bio.value, color: fields.color.value, banner,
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
