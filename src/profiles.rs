use axum::{
    extract::{Form, Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::json;
use sha1::{Digest, Sha1};
use std::collections::HashMap;

use crate::{
    model::{ChatError, Profile},
    storage_error, App, Failure,
};

const MISSING: Failure = (StatusCode::NOT_FOUND, "Perfil inexistente.");

fn secret(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("x-viscall-profile")
        .and_then(|value| value.to_str().ok())
        .or_else(|| {
            headers
                .get(header::COOKIE)?
                .to_str()
                .ok()?
                .split(';')
                .find_map(|cookie| cookie.trim().strip_prefix("viscall_profile="))
        })
}

pub fn identity(headers: &HeaderMap) -> Option<String> {
    let secret = secret(headers)?;
    (secret.len() == 64 && secret.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| format!("{:x}", Sha1::digest(secret.as_bytes())))
}

pub async fn own(State(app): State<App>, headers: HeaderMap) -> impl IntoResponse {
    let chat = app.chat.lock().unwrap();
    let id = identity(&headers);
    let profile = id.as_ref().and_then(|id| chat.profiles.get(id));
    Json(profile.map(|profile| public_json(id.as_deref().unwrap(), profile)))
}

pub async fn show(
    State(app): State<App>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, Failure> {
    let chat = app.chat.lock().unwrap();
    let profile = chat.profiles.get(&id).ok_or(MISSING)?;
    Ok(Json(public_json(&id, profile)))
}

fn public_json(id: &str, profile: &Profile) -> serde_json::Value {
    json!({ "name": profile.name, "bio": profile.bio, "color": profile.color,
        "banner": (!profile.banner.is_empty()).then(|| format!("/profile/{id}/banner")),
        "avatar": avatar_url(id, profile) })
}

pub fn avatar_url(id: &str, profile: &Profile) -> Option<String> {
    (!profile.avatar.is_empty()).then(|| format!("/profile/{id}/avatar"))
}

fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) && bytes.ends_with(&[0xff, 0xd9]) {
        Some("image/jpeg")
    } else if (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"))
        && bytes.len() >= 14
        && bytes.ends_with(&[0x3b])
    {
        let width = u16::from_le_bytes([bytes[6], bytes[7]]);
        let height = u16::from_le_bytes([bytes[8], bytes[9]]);
        (width > 0 && height > 0 && width <= 1600 && height <= 900).then_some("image/gif")
    } else {
        None
    }
}

fn valid_image(value: &str, allow_gif: bool) -> bool {
    if matches!(value, "" | "keep") {
        return true;
    }
    let Ok(bytes) = STANDARD.decode(value) else {
        return false;
    };
    match image_mime(&bytes) {
        Some("image/jpeg") => bytes.len() <= 120_000,
        Some("image/gif") => allow_gif && bytes.len() <= 1024 * 1024,
        _ => false,
    }
}

pub async fn media(
    State(app): State<App>,
    Path((id, media)): Path<(String, String)>,
) -> Result<impl IntoResponse, Failure> {
    let chat = app.chat.lock().unwrap();
    let profile = chat.profiles.get(&id).ok_or(MISSING)?;
    let encoded = match media.as_str() {
        "avatar" => &profile.avatar,
        "banner" => &profile.banner,
        _ => return Err(MISSING),
    };
    let image = STANDARD.decode(encoded).map_err(|_| MISSING)?;
    let mime = image_mime(&image).ok_or(MISSING)?;
    Ok(([(header::CONTENT_TYPE, mime)], image))
}

pub async fn save(
    State(app): State<App>,
    headers: HeaderMap,
    Form(mut fields): Form<HashMap<String, String>>,
) -> Result<impl IntoResponse, Failure> {
    let id =
        identity(&headers).ok_or((StatusCode::BAD_REQUEST, "Identificação do perfil inválida."))?;
    let name = fields.remove("name").unwrap_or_default().trim().to_owned();
    let bio = fields.remove("bio").unwrap_or_default().trim().to_owned();
    let color = fields.remove("color").unwrap_or_default();
    let banner = fields.remove("banner").unwrap_or_else(|| "keep".into());
    let avatar = fields.remove("avatar").unwrap_or_else(|| "keep".into());
    let valid_color = color.len() == 7
        && color.starts_with('#')
        && color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit);
    if name.is_empty() || name.chars().count() > 32 || bio.chars().count() > 190 || !valid_color {
        return Err((
            StatusCode::BAD_REQUEST,
            "Confira o nome, a bio e a cor do perfil.",
        ));
    }
    if !valid_image(&banner, true) || !valid_image(&avatar, false) {
        return Err((
            StatusCode::BAD_REQUEST,
            "Use uma foto de até 120 KB ou um GIF de banner de até 1 MB e 1600 × 900.",
        ));
    }

    let app_origin_https = app.origin.starts_with("https://");
    tokio::task::spawn_blocking(move || {
        let mut chat = app.chat.lock().unwrap();
        let previous = chat.profiles.get(&id);
        let keep = |value: String, old: Option<&String>| {
            if value == "keep" {
                old.cloned().unwrap_or_default()
            } else {
                value
            }
        };
        let banner = keep(banner, previous.map(|profile| &profile.banner));
        let avatar = keep(avatar, previous.map(|profile| &profile.avatar));
        chat.save_profile(
            id,
            Profile {
                name,
                bio,
                color,
                banner,
                avatar,
            },
        )
    })
    .await
    .map_err(|error| storage_error(std::io::Error::other(error)))?
    .map_err(|error| match error {
        ChatError::Storage(error) => storage_error(error),
        ChatError::Invalid(message) => (StatusCode::BAD_REQUEST, message),
    })?;
    let secure = if app_origin_https { "; Secure" } else { "" };
    let cookie = format!(
        "viscall_profile={}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Strict{secure}",
        secret(&headers).unwrap()
    );
    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, HeaderValue::from_str(&cookie).unwrap())],
    ))
}
