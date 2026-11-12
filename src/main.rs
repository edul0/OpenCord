mod access;
mod calls;
mod manage_view;
mod model;
mod profiles;
mod view;

use axum::{
    extract::{DefaultBodyLimit, Form, Path, Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use model::{ChannelKind, Chat};
use std::{
    collections::HashMap,
    env, io,
    net::SocketAddr,
    sync::{Arc, Mutex},
};

#[derive(Clone)]
struct App {
    chat: Arc<Mutex<Chat>>,
    calls: calls::Calls,
    access: access::Access,
    origin: Arc<str>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bind: SocketAddr = env::var("VISCALL_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8787".into())
        .parse()?;
    if !bind.ip().is_loopback() {
        return Err(
            io::Error::other("O Viscall deve escutar em loopback atrás do proxy HTTPS.").into(),
        );
    }
    let local_origin = format!("http://{bind}");
    let origin = env::var("VISCALL_ORIGIN").unwrap_or_else(|_| local_origin.clone());
    let origin_uri: axum::http::Uri = origin.parse()?;
    if origin_uri.authority().is_none()
        || origin_uri
            .path_and_query()
            .is_some_and(|value| value.as_str() != "/")
        || origin.ends_with('/')
        || origin.contains('@')
    {
        return Err(io::Error::other("VISCALL_ORIGIN deve conter apenas esquema e host.").into());
    }
    let path = env::args_os()
        .nth(1)
        .or_else(|| env::var_os("VISCALL_DATA"))
        .unwrap_or_else(|| "orbit.log".into());
    let app = App {
        chat: Arc::new(Mutex::new(Chat::open(path)?)),
        calls: calls::Calls::from_env()?,
        access: access::Access::from_env(&origin, &local_origin)?,
        origin: Arc::from(origin.as_str()),
    };
    let router = Router::new()
        .route("/login", get(access::login_page).post(access::login))
        .route("/", get(|| async { Redirect::to("/c/0/0") }))
        .route("/c/{server}/{channel}", get(page))
        .route("/history/{server}/{channel}", get(history))
        .route("/server", post(change))
        .route("/channel", post(change))
        .route("/manage", post(change))
        .route("/message", post(change))
        .route("/call/{server}/{channel}", get(calls::upgrade))
        .route("/ice", get(calls::ice))
        .route("/profile/me", get(profiles::own))
        .route("/profile/{id}", get(profiles::show))
        .route("/profile/{id}/{media}", get(profiles::media))
        .route(
            "/profile",
            post(profiles::save).layer(DefaultBodyLimit::max(5 * 1024 * 1024)),
        )
        .route(
            "/orbit.css",
            get(|| async { asset("text/css", include_str!("orbit.css")) }),
        )
        .route(
            "/orbit.js",
            get(|| async { asset("text/javascript", include_str!("orbit.js")) }),
        )
        .route(
            "/profile.js",
            get(|| async { asset("text/javascript", include_str!("profile.js")) }),
        )
        .route(
            "/call.js",
            get(|| async { asset("text/javascript", include_str!("call.js")) }),
        )
        .route(
            "/sw.js",
            get(|| async { asset("text/javascript", include_str!("sw.js")) }),
        )
        .route(
            "/manifest.webmanifest",
            get(|| async {
                asset(
                    "application/manifest+json",
                    include_str!("manifest.webmanifest"),
                )
            }),
        )
        .route(
            "/icon-192.png",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "image/png")],
                    &include_bytes!("icon-192.png")[..],
                )
            }),
        )
        .route(
            "/icon-512.png",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "image/png")],
                    &include_bytes!("icon-512.png")[..],
                )
            }),
        )
        .layer(DefaultBodyLimit::max(32768))
        .layer(middleware::from_fn_with_state(app.clone(), protect))
        .with_state(app);
    let listener = tokio::net::TcpListener::bind(bind).await?;
    println!("Viscall: {origin}");
    axum::serve(listener, router).await?;
    Ok(())
}

async fn protect(State(app): State<App>, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    let origin = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());
    let expected_host = app.origin.split_once("://").map(|(_, host)| host);
    let local_alias = &*app.origin == "http://127.0.0.1:8787" && host == Some("localhost:8787");
    let expected_origin = if local_alias {
        "http://localhost:8787"
    } else {
        &app.origin
    };
    let writes = req.method() == Method::POST || req.uri().path().starts_with("/call/");
    if host.is_none()
        || (host != expected_host && !local_alias)
        || (writes && origin != Some(expected_origin))
    {
        return (StatusCode::FORBIDDEN, "Endereço ou origem inválida.").into_response();
    }
    let scheme = if expected_origin.starts_with("https://") {
        "wss"
    } else {
        "ws"
    };
    let policy = format!(
        "default-src 'self'; img-src 'self' blob:; connect-src 'self' {scheme}://{}; frame-ancestors 'none'; form-action 'self'; base-uri 'none'",
        host.unwrap(),
    );
    let public = matches!(
        req.uri().path(),
        "/login" | "/orbit.css" | "/manifest.webmanifest" | "/icon-192.png" | "/icon-512.png"
    );
    let mut response = if public || app.access.permits(req.headers()) {
        next.run(req).await
    } else if req.method() == Method::GET
        && req
            .headers()
            .get("sec-fetch-mode")
            .is_some_and(|value| value == "navigate")
    {
        Redirect::to("/login").into_response()
    } else {
        (StatusCode::UNAUTHORIZED, "Entre no Viscall para continuar.").into_response()
    };
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(&policy).unwrap(),
    );
    response
}

fn asset(mime: &'static str, body: &'static str) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, mime)], body)
}

type Room = (usize, usize);
type Failure = (StatusCode, &'static str);
const DENIED: Failure = (StatusCode::FORBIDDEN, "Você não tem acesso a este canal.");
const MISSING: Failure = (StatusCode::NOT_FOUND, "Canal inexistente.");

fn permitted(chat: &Chat, (server, channel): Room, profile: Option<&str>) -> Result<(), Failure> {
    let room = chat.channel(server, channel).ok_or(MISSING)?;
    if chat.servers[server].permits(room, profile) {
        Ok(())
    } else {
        Err(DENIED)
    }
}

async fn page(
    State(app): State<App>,
    Path((server, channel)): Path<Room>,
    headers: axum::http::HeaderMap,
) -> Result<Html<String>, Failure> {
    let chat = app.chat.lock().unwrap();
    let profile = profiles::identity(&headers);
    permitted(&chat, (server, channel), profile.as_deref())?;
    Ok(Html(view::page(&chat, server, channel, profile.as_deref())))
}

async fn history(
    State(app): State<App>,
    Path((server, channel)): Path<Room>,
    headers: axum::http::HeaderMap,
) -> Result<Html<String>, Failure> {
    let chat = app.chat.lock().unwrap();
    permitted(
        &chat,
        (server, channel),
        profiles::identity(&headers).as_deref(),
    )?;
    let room = chat
        .channel(server, channel)
        .filter(|room| room.kind == ChannelKind::Text)
        .ok_or(MISSING)?;
    Ok(Html(view::history(room)))
}

async fn change(
    State(app): State<App>,
    uri: axum::http::Uri,
    headers: axum::http::HeaderMap,
    Form(fields): Form<HashMap<String, String>>,
) -> Result<Response, Failure> {
    let path = uri.path().to_owned();
    let background_send = path == "/message"
        && headers
            .get(header::ACCEPT)
            .is_some_and(|value| value == "application/json");
    let result = tokio::task::spawn_blocking(move || {
        let field = |key| fields.get(key).map(String::as_str).unwrap_or("").trim();
        let id = |key| field(key).parse::<usize>().ok();
        let mut chat = app.chat.lock().unwrap();
        match (path.as_str(), id("server"), id("channel")) {
            ("/server", _, _) => {
                let owner =
                    profiles::identity(&headers).filter(|id| chat.profiles.contains_key(id));
                match owner {
                    Some(owner) => chat.create_server(field("name"), Some(owner)),
                    None => Err(model::ChatError::Invalid(
                        "Salve seu perfil antes de criar um servidor.",
                    )),
                }
            }
            ("/manage", Some(server), _) => {
                chat.configure(server, profiles::identity(&headers).as_deref(), &fields)
            }
            ("/channel", Some(server), _)
                if chat.servers.get(server).is_some_and(|room| {
                    room.can_create_channel(profiles::identity(&headers).as_deref())
                }) =>
            {
                match field("kind") {
                    "" | "text" => chat.create_channel(server, field("name"), ChannelKind::Text),
                    "voice" => chat.create_channel(server, field("name"), ChannelKind::Voice),
                    _ => Err(model::ChatError::Invalid("Tipo de canal inválido.")),
                }
            }
            ("/message", Some(server), Some(channel)) => {
                let profile =
                    profiles::identity(&headers).filter(|id| chat.profiles.contains_key(id));
                if permitted(&chat, (server, channel), profile.as_deref()).is_err() {
                    return Err(model::ChatError::Invalid(
                        "Você não tem acesso a este canal.",
                    ));
                }
                let author = profile
                    .as_ref()
                    .and_then(|id| chat.profiles.get(id))
                    .map(|profile| profile.name.clone())
                    .unwrap_or_else(|| field("author").to_owned());
                chat.send(server, channel, &author, field("text"), profile)
            }
            _ => Err(model::ChatError::Invalid("Formulário inválido.")),
        }
    })
    .await
    .map_err(|error| storage_error(io::Error::other(error)))?;
    match result {
        Ok(_) if background_send => Ok(StatusCode::NO_CONTENT.into_response()),
        Ok((server, channel)) => {
            Ok(Redirect::to(&format!("/c/{server}/{channel}")).into_response())
        }
        Err(model::ChatError::Invalid(message)) => Err((StatusCode::BAD_REQUEST, message)),
        Err(model::ChatError::Storage(error)) => Err(storage_error(error)),
    }
}

fn storage_error(error: io::Error) -> Failure {
    eprintln!("Falha ao gravar: {error}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Falha ao salvar a alteração.",
    )
}
