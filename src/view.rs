use crate::model::{Channel, Chat};
use std::fmt::Write;

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn history(channel: &Channel) -> String {
    let name = escape(&channel.name);
    let mut html = format!(
        r##"<div class="welcome"><span>#</span><h1>Bem-vindo a #{name}!</h1><p>Este é o início do canal #{name}.</p></div>"##
    );
    for message in &channel.messages {
        let author = escape(&message.author);
        let initial = escape(
            &message
                .author
                .chars()
                .take(1)
                .collect::<String>()
                .to_uppercase(),
        );
        let text = escape(&message.text);
        let avatar = match message.avatar_url.as_deref() {
            Some(url) => {
                let url = escape(url);
                format!(
                    r#"<img src="{url}" alt="Avatar de {author}" loading="lazy" referrerpolicy="no-referrer">"#
                )
            }
            None => initial,
        };
        let banner = message.banner_url.as_deref().map(|url| {
            let url = escape(url);
            format!(r#"<img class="profile-banner" src="{url}" alt="" loading="lazy" referrerpolicy="no-referrer">"#)
        }).unwrap_or_default();
        write!(html, r#"<article><div class="avatar">{avatar}</div><div class="message"><strong>{author}</strong>{banner}<p>{text}</p></div></article>"#).unwrap();
    }
    html
}

pub fn page(chat: &Chat, server_id: usize, channel_id: usize) -> String {
    let server = &chat.servers[server_id];
    let channel = &server.channels[channel_id];
    let server_name = escape(&server.name);
    let channel_name = escape(&channel.name);
    let mut servers = String::new();
    for (id, server) in chat.servers.iter().enumerate() {
        let current = if id == server_id {
            r#" aria-current="true""#
        } else {
            ""
        };
        let name = escape(&server.name);
        let initials = escape(
            &server
                .name
                .chars()
                .take(2)
                .collect::<String>()
                .to_uppercase(),
        );
        write!(
            servers,
            r#"<a href="/c/{id}/0" title="{name}" aria-label="{name}"{current}>{initials}</a>"#
        )
        .unwrap();
    }
    let mut channels = String::new();
    for (id, channel) in server.channels.iter().enumerate() {
        let current = if id == channel_id {
            r#" aria-current="page""#
        } else {
            ""
        };
        let name = escape(&channel.name);
        write!(channels, r##"<a href="/c/{server_id}/{id}"{current}><span aria-hidden="true">#</span> {name}</a>"##).unwrap();
    }

    format!(
        r##"<!doctype html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>#{channel_name} · Orbit Chat</title>
<link rel="stylesheet" href="/orbit.css">
<script src="/orbit.js" defer></script>
</head>
<body>
<nav class="servers" aria-label="Servidores">
<div class="brand" title="Orbit Chat" aria-label="Orbit Chat">◉</div>
<hr>
{servers}
<button class="new-server" type="button" data-dialog="server-dialog" aria-label="Criar servidor" title="Criar servidor">+</button>
</nav>
<aside class="sidebar">
<header>{server_name}</header>
<div class="channels">
<div class="section"><h2>Canais de texto</h2><button type="button" data-dialog="channel-dialog" aria-label="Criar canal" title="Criar canal">+</button></div>
<nav aria-label="Canais">{channels}</nav>
</div>
<div class="local" data-connection="online"><i aria-hidden="true"></i> <span id="connection-status">Conectado</span> · Orbit Chat · Local</div>
</aside>
<main>
<header><span class="hash" aria-hidden="true">#</span> {channel_name}</header>
<section id="history" aria-label="Histórico de mensagens" data-url="/history/{server_id}/{channel_id}">{messages}</section>
<form class="composer" action="/message" method="post">
<input type="hidden" name="server" value="{server_id}">
<input type="hidden" name="channel" value="{channel_id}">
<input type="hidden" name="avatar">
<input type="hidden" name="banner">
<label class="author">Seu nome <input id="author" name="author" value="Visitante" maxlength="32" required></label>
<button class="profile-button" type="button" data-dialog="profile-dialog">Perfil</button>
<p id="author-error" class="field-error" aria-live="polite"></p>
<div class="compose-row">
<textarea name="text" aria-label="Mensagem" placeholder="Conversar em #{channel_name}" rows="2" maxlength="2000" required></textarea>
<button type="submit">Enviar</button>
</div>
<p id="message-error" class="field-error" aria-live="polite"></p>
</form>
</main>
<dialog id="server-dialog">
<form action="/server" method="post">
<h2>Criar servidor</h2>
<label>Nome do servidor <input name="name" maxlength="40" required autofocus></label>
<div class="actions"><button type="button" data-close>Cancelar</button><button type="submit">Criar</button></div>
</form>
</dialog>
<dialog id="channel-dialog">
<form action="/channel" method="post">
<input type="hidden" name="server" value="{server_id}">
<h2>Criar canal de texto</h2>
<label>Nome do canal <input name="name" maxlength="32" required autofocus></label>
<div class="actions"><button type="button" data-close>Cancelar</button><button type="submit">Criar</button></div>
</form>
</dialog>
<dialog id="profile-dialog">
<form id="profile-form" method="dialog">
<h2>Perfil local</h2>
<label>Foto de perfil (URL, aceita GIF)
<input id="profile-avatar" maxlength="1000" placeholder="https://...">
</label>
<label>Banner (URL)
<input id="profile-banner" maxlength="1000" placeholder="https://...">
</label>
<p id="profile-error" class="field-error" aria-live="polite"></p>
<div class="actions"><button type="button" data-close>Cancelar</button><button type="submit">Salvar</button></div>
</form>
</dialog>
</body>
</html>"##,
        messages = history(channel)
    )
}
