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
        write!(html, r#"<article><div class="avatar" aria-hidden="true">{initial}</div><div><strong>{author}</strong><p>{text}</p></div></article>"#).unwrap();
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
<title>#{channel_name} · Viscall</title>
<meta name="theme-color" content="#202127">
<link rel="manifest" href="/manifest.webmanifest">
<link rel="apple-touch-icon" href="/icon-192.png">
<script src="/call.js" defer></script>
<link rel="stylesheet" href="/orbit.css">
<script src="/orbit.js" defer></script>
</head>
<body>
<nav class="servers" aria-label="Servidores">
<div class="brand" title="Viscall" aria-label="Viscall">V</div>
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
<div class="local"><i></i> Viscall</div>
</aside>
<main>
<header><span class="hash" aria-hidden="true">#</span> {channel_name}</header>
<section id="call" aria-label="Chamada" data-url="/call/{server_id}/{channel_id}">
<div class="call-controls">
<button type="button" id="join-call">Entrar na chamada</button>
<button type="button" id="leave-call" hidden>Sair</button>
<button type="button" data-media="mic" aria-pressed="false" disabled>Microfone</button>
<button type="button" data-media="camera" aria-pressed="false" disabled>Câmera</button>
<button type="button" data-media="screen" aria-pressed="false" disabled>Compartilhar tela</button>
</div>
<p id="call-status" role="status"></p>
<div class="call-media">
<div id="remote-media" aria-label="Mídia dos participantes"></div>
<video id="local-video" aria-label="Prévia local" autoplay muted playsinline hidden></video>
</div>
</section>
<section id="history" aria-label="Histórico de mensagens" data-url="/history/{server_id}/{channel_id}">{messages}</section>
<form class="composer" action="/message" method="post">
<input type="hidden" name="server" value="{server_id}">
<input type="hidden" name="channel" value="{channel_id}">
<label class="author">Seu nome <input id="author" name="author" value="Visitante" maxlength="32" required></label>
<p id="send-status" role="status"></p>
<div class="compose-row">
<textarea name="text" aria-label="Mensagem" placeholder="Conversar em #{channel_name}" rows="2" maxlength="2000" required></textarea>
<button type="submit">Enviar</button>
</div>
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
</body>
</html>"##,
        messages = history(channel)
    )
}
