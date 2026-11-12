use axum::{
    extract::{Form, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use hmac::{Hmac, Mac};
use sha1::Sha1;
use std::{
    collections::HashMap,
    env, io,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::App;

const SESSION_SECONDS: u64 = 7 * 24 * 60 * 60;
const COOKIE: &str = "viscall_access=";

#[derive(Clone)]
pub struct Access(Option<Arc<str>>);

impl Access {
    pub fn from_env(origin: &str, local_origin: &str) -> io::Result<Self> {
        match env::var("VISCALL_ACCESS_KEY") {
            Ok(key) if key.len() >= 32 && origin.starts_with("https://") => Ok(Self(Some(key.into()))),
            Err(env::VarError::NotPresent) if origin == local_origin => Ok(Self(None)),
            _ => Err(io::Error::other("Para publicar, configure origem HTTPS e VISCALL_ACCESS_KEY com pelo menos 32 caracteres aleatórios.")),
        }
    }

    pub fn permits(&self, headers: &HeaderMap) -> bool {
        let Some(key) = &self.0 else { return true };
        let Some((expiry, signature)) = headers
            .get(header::COOKIE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| {
                value
                    .split(';')
                    .find_map(|cookie| cookie.trim().strip_prefix(COOKIE))
            })
            .and_then(|value| value.split_once('.'))
        else {
            return false;
        };
        if !expiry.parse::<u64>().is_ok_and(|value| value > now()) {
            return false;
        }
        let Ok(signature) = URL_SAFE_NO_PAD.decode(signature) else {
            return false;
        };
        signed(key, expiry).verify_slice(&signature).is_ok()
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn signed(key: &str, expiry: &str) -> Hmac<Sha1> {
    let mut mac = Hmac::<Sha1>::new_from_slice(key.as_bytes()).expect("HMAC key");
    mac.update(b"viscall-session:");
    mac.update(expiry.as_bytes());
    mac
}

pub async fn login_page() -> impl IntoResponse {
    Html(
        r#"<!doctype html><html lang="pt-BR"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Entrar no Viscall</title><link rel="stylesheet" href="/orbit.css">
<link rel="manifest" href="/manifest.webmanifest"><link rel="apple-touch-icon" href="/icon-192.png">
<body class="login"><main><h1>Viscall</h1>
<form method="post" action="/login"><label>Chave de acesso
<input type="password" name="key" required autofocus></label>
<button type="submit">Entrar</button></form></main></body></html>"#,
    )
}

pub async fn login(State(app): State<App>, Form(form): Form<HashMap<String, String>>) -> Response {
    let Some(key) = &app.access.0 else {
        return Redirect::to("/").into_response();
    };
    let presented = form.get("key").map(String::as_str).unwrap_or_default();
    let test_signature = signed(presented, "login").finalize().into_bytes();
    if signed(key, "login").verify_slice(&test_signature).is_err() {
        return (
            StatusCode::UNAUTHORIZED,
            "Chave inválida. Volte à tela de entrada e tente novamente.",
        )
            .into_response();
    }
    let expiry = (now() + SESSION_SECONDS).to_string();
    let signature = URL_SAFE_NO_PAD.encode(signed(key, &expiry).finalize().into_bytes());
    let cookie = format!("{COOKIE}{expiry}.{signature}; Path=/; Max-Age={SESSION_SECONDS}; Secure; HttpOnly; SameSite=Lax");
    let mut response = Redirect::to("/").into_response();
    response
        .headers_mut()
        .insert(header::SET_COOKIE, HeaderValue::from_str(&cookie).unwrap());
    response
}
