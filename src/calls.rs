use crate::{App, Failure, Room, MISSING};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::{IntoResponse, Response},
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha1::Sha1;
use std::{
    collections::HashMap,
    env, io,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::mpsc::{self, Receiver, Sender};

const MAX_PARTICIPANTS: usize = 10;
type Rooms = HashMap<Room, HashMap<usize, Sender<Message>>>;

#[derive(Clone)]
pub struct Calls {
    rooms: Arc<Mutex<Rooms>>,
    next_id: Arc<AtomicUsize>,
    stun: Option<String>,
    turn: Option<Arc<Turn>>,
}

struct Turn {
    urls: Vec<String>,
    secret: String,
}

impl Calls {
    pub fn from_env() -> io::Result<Self> {
        let urls = env::var("VISCALL_TURN_URLS").unwrap_or_default();
        let secret = env::var("VISCALL_TURN_SECRET").unwrap_or_default();
        let turn = match (urls.is_empty(), secret.is_empty()) {
            (true, true) => None,
            (false, false) => Some(Arc::new(Turn {
                urls: urls.split(',').map(|url| url.trim().to_owned()).collect(),
                secret,
            })),
            _ => {
                return Err(io::Error::other(
                    "Configure VISCALL_TURN_URLS e VISCALL_TURN_SECRET juntos.",
                ))
            }
        };
        Ok(Self {
            rooms: Arc::default(),
            next_id: Arc::default(),
            stun: match env::var("VISCALL_STUN_URL") {
                Ok(url) if url.is_empty() => None,
                Ok(url) => Some(url),
                Err(_) => Some("stun:stun.l.google.com:19302".into()),
            },
            turn,
        })
    }

    fn join(&self, room: Room, identity: Value) -> Option<Participant> {
        let mut rooms = self.rooms.lock().unwrap();
        let peers = rooms.entry(room).or_default();
        if peers.len() >= MAX_PARTICIPANTS {
            return None;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = mpsc::channel(256);
        let joined = event(json!({ "type": "joined", "peer": id, "identity": identity }));
        for peer in peers.values() {
            let _ = peer.try_send(joined.clone());
        }
        peers.insert(id, sender);
        Some(Participant {
            calls: self.clone(),
            room,
            id,
            identity,
            receiver,
        })
    }
}

struct Participant {
    calls: Calls,
    room: Room,
    id: usize,
    identity: Value,
    receiver: Receiver<Message>,
}

impl Participant {
    fn relay(&self, signal: Value) -> Option<()> {
        let target = usize::try_from(signal["target"].as_u64()?).ok()?;
        if target == self.id {
            return None;
        }
        let kind = signal["type"].as_str()?;
        let field = match kind {
            "offer" | "answer" => "description",
            "candidate" => "candidate",
            "media"
                if signal["media"]["camera"].is_boolean()
                    && signal["media"]["screen"].is_boolean() =>
            {
                "media"
            }
            _ => return None,
        };
        let rooms = self.calls.rooms.lock().unwrap();
        if let Some(peer) = rooms.get(&self.room).and_then(|peers| peers.get(&target)) {
            let mut message = json!({ "type": kind, "peer": self.id });
            message[field] = if kind == "media" {
                json!({ "camera": signal["media"]["camera"], "screen": signal["media"]["screen"] })
            } else {
                signal[field].clone()
            };
            if kind == "offer" {
                message["identity"] = self.identity.clone();
            }
            let _ = peer.try_send(event(message));
        }
        Some(())
    }
}

impl Drop for Participant {
    fn drop(&mut self) {
        let mut rooms = self.calls.rooms.lock().unwrap();
        let peers = rooms.get_mut(&self.room).unwrap();
        peers.remove(&self.id);
        if peers.is_empty() {
            rooms.remove(&self.room);
        } else {
            let left = event(json!({ "type": "left", "peer": self.id }));
            for peer in peers.values() {
                let _ = peer.try_send(left.clone());
            }
        }
    }
}

fn event(value: Value) -> Message {
    Message::Text(value.to_string().into())
}

pub async fn upgrade(
    State(app): State<App>,
    Path(room): Path<Room>,
    headers: axum::http::HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, Failure> {
    let profile = crate::profiles::identity(&headers);
    check_access(&app, room, profile.as_deref())?;
    Ok(ws
        .max_message_size(32 * 1024)
        .max_frame_size(32 * 1024)
        .on_upgrade(move |socket| serve(socket, app, room, profile)))
}

async fn send(socket: &mut WebSocket, message: Message) -> bool {
    matches!(
        tokio::time::timeout(Duration::from_secs(5), socket.send(message)).await,
        Ok(Ok(()))
    )
}

fn check_access(app: &App, room: Room, profile: Option<&str>) -> Result<(), Failure> {
    let chat = app.chat.lock().unwrap();
    crate::permitted(&chat, room, profile)?;
    chat.channel(room.0, room.1)
        .filter(|channel| channel.kind == crate::model::ChannelKind::Voice)
        .ok_or(MISSING)?;
    Ok(())
}

async fn serve(mut socket: WebSocket, app: App, room: Room, profile: Option<String>) {
    let identity = {
        let chat = app.chat.lock().unwrap();
        profile.as_ref().and_then(|id| chat.profiles.get(id).map(|profile| (id, profile)))
            .map(|(id, profile)| json!({ "name": profile.name, "avatar": crate::profiles::avatar_url(id, profile) }))
            .unwrap_or_else(|| json!({ "name": "Visitante" }))
    };
    let Some(mut peer) = app.calls.join(room, identity) else {
        send(
            &mut socket,
            event(json!({ "type": "full", "limit": MAX_PARTICIPANTS })),
        )
        .await;
        return;
    };
    if !send(
        &mut socket,
        event(json!({ "type": "ready", "identity": peer.identity })),
    )
    .await
    {
        return;
    }
    let mut awaiting_pong = false;
    let mut heartbeat = tokio::time::interval(Duration::from_secs(25));
    loop {
        tokio::select! {
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => {
                    let Ok(signal) = serde_json::from_str::<Value>(&text) else { break };
                    if peer.relay(signal).is_none() { break; }
                }
                Some(Ok(Message::Pong(_))) => awaiting_pong = false,
                Some(Ok(Message::Ping(_))) => {}
                _ => break,
            },
            outgoing = peer.receiver.recv() => {
                let Some(message) = outgoing else { break };
                if !send(&mut socket, message).await { break; }
            },
            _ = heartbeat.tick() => {
                if check_access(&app, room, profile.as_deref()).is_err() { break; }
                if awaiting_pong || !send(&mut socket, Message::Ping(Default::default())).await { break; }
                awaiting_pong = true;
            },
        }
    }
}

pub async fn ice(State(app): State<App>) -> impl IntoResponse {
    let mut servers = Vec::new();
    if let Some(stun) = &app.calls.stun {
        servers.push(json!({ "urls": stun }));
    }
    if let Some(turn) = &app.calls.turn {
        let expiry = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            + 86400;
        let username = format!("{expiry}:viscall");
        let mut mac = Hmac::<Sha1>::new_from_slice(turn.secret.as_bytes()).expect("HMAC key");
        mac.update(username.as_bytes());
        servers.push(json!({
            "urls": turn.urls,
            "username": username,
            "credential": STANDARD.encode(mac.finalize().into_bytes())
        }));
    }
    Json(json!({ "iceServers": servers }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_allow_ten_people_and_route_signals_only_to_the_target() {
        let calls = Calls {
            rooms: Arc::default(),
            next_id: Arc::default(),
            stun: None,
            turn: None,
        };
        let room = (0, 0);
        let mut first = calls.join(room, json!({"name": "Teste"})).unwrap();
        let mut second = calls.join(room, json!({"name": "Teste"})).unwrap();
        let elsewhere = calls.join((0, 1), json!({"name": "Outro"})).unwrap();
        let mut others: Vec<_> = (2..MAX_PARTICIPANTS)
            .map(|_| calls.join(room, json!({"name": "Teste"})).unwrap())
            .collect();
        assert_eq!(MAX_PARTICIPANTS, 10);
        assert!(calls.join(room, json!({"name": "Teste"})).is_none());
        while first.receiver.try_recv().is_ok() {}
        while second.receiver.try_recv().is_ok() {}

        first.relay(json!({ "type": "offer", "target": second.id, "peer": elsewhere.id, "description": {} })).unwrap();
        let Message::Text(message) = second.receiver.try_recv().unwrap() else {
            panic!("expected text")
        };
        assert_eq!(
            serde_json::from_str::<Value>(&message).unwrap()["peer"],
            first.id
        );
        first
            .relay(json!({ "type": "offer", "target": elsewhere.id, "description": {} }))
            .unwrap();
        assert!(first.receiver.try_recv().is_err());
        assert!(second.receiver.try_recv().is_err());

        let mut elsewhere = elsewhere;
        assert!(elsewhere.receiver.try_recv().is_err());
        drop(others.pop().unwrap());
        let Message::Text(message) = second.receiver.try_recv().unwrap() else {
            panic!("expected text")
        };
        assert_eq!(
            serde_json::from_str::<Value>(&message).unwrap()["type"],
            "left"
        );
        assert!(calls.join(room, json!({"name": "Teste"})).is_some());
    }
}
