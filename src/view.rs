use crate::model::{Channel, ChannelKind, Chat};
use std::fmt::Write;

pub fn escape(value: &str) -> String {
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
        let name = match &message.profile {
            Some(id) => format!(
                r#"<button class="profile-link" type="button" data-profile="{}">{author}</button>"#,
                escape(id)
            ),
            None => format!("<strong>{author}</strong>"),
        };
        write!(html, r#"<article><div class="avatar" aria-hidden="true">{initial}</div><div>{name}<p>{text}</p></div></article>"#).unwrap();
    }
    html
}

pub fn page(chat: &Chat, server_id: usize, channel_id: usize, profile: Option<&str>) -> String {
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
            r#"<a href="/c/{id}/0" data-channel title="{name}" aria-label="{name}"{current}>{initials}</a>"#
        )
        .unwrap();
    }
    let mut channel_groups = String::new();
    let can_create = server.can_create_channel(profile);
    for group in std::iter::once(None).chain((0..server.categories.len()).map(Some)) {
        let mut lists = [String::new(), String::new()];
        for (id, channel) in server.channels.iter().enumerate() {
            if channel.category != group || !server.permits(channel, profile) {
                continue;
            }
            let current = if id == channel_id {
                r#" aria-current="page""#
            } else {
                ""
            };
            let name = escape(&channel.name);
            let (index, symbol) = match channel.kind {
                ChannelKind::Text => (0, "#"),
                ChannelKind::Voice => (1, "◖))"),
            };
            let role = channel
                .role
                .and_then(|id| server.roles.get(id))
                .map(|role| {
                    format!(
                        r#"<small class="channel-role" title="{}">▣</small>"#,
                        escape(role)
                    )
                })
                .unwrap_or_default();
            let voice_link = if channel.kind == ChannelKind::Voice {
                " data-join-voice"
            } else {
                ""
            };
            write!(lists[index], r##"<a href="/c/{server_id}/{id}" data-channel{voice_link}{current}><span aria-hidden="true">{symbol}</span> {name}{role}</a>"##).unwrap();
        }
        if let Some(id) = group {
            if lists.iter().all(String::is_empty) && !can_create {
                continue;
            }
            write!(
                channel_groups,
                r#"<h2 class="category-heading">{}</h2>"#,
                escape(&server.categories[id])
            )
            .unwrap();
        }
        for (list, kind, label) in [
            (&lists[0], "text", "Canais de texto"),
            (&lists[1], "voice", "Canais de voz"),
        ] {
            if group.is_some() && list.is_empty() {
                continue;
            }
            let add = if group.is_none() && can_create {
                let singular = if kind == "text" { "texto" } else { "voz" };
                format!(
                    r#"<button type="button" data-dialog="channel-dialog" data-kind="{kind}" aria-label="Criar canal de {singular}">+</button>"#
                )
            } else {
                String::new()
            };
            write!(channel_groups, r#"<div class="section"><h3>{label}</h3>{add}</div><nav aria-label="{label}">{list}</nav>"#).unwrap();
        }
    }
    let (manage_button, manage_dialog) = if server.owned_by(profile) {
        (
            r#"<button class="manage-button" type="button" data-dialog="manage-dialog" aria-label="Configurações do servidor" title="Configurações do servidor">⚙</button>"#,
            crate::manage_view::dialog(chat, server, server_id),
        )
    } else {
        ("", String::new())
    };

    let voice = channel.kind == ChannelKind::Voice;
    let symbol = if voice { "◖))" } else { "#" };
    let call_hidden = if voice { "" } else { " hidden" };
    let channel_content = if voice {
        format!(
            r#"<div class="voice-intro"><h1>{channel_name}</h1><p>Até 10 pessoas neste canal de voz.</p></div>"#
        )
    } else {
        format!(
            r##"<section id="history" aria-label="Histórico de mensagens" data-url="/history/{server_id}/{channel_id}">{messages}</section>
<form class="composer" action="/message" method="post">
<input type="hidden" name="server" value="{server_id}">
<input type="hidden" name="channel" value="{channel_id}">
<input type="hidden" name="author" value="Visitante">
<p id="send-status" role="status"></p>
<div class="compose-row">
<textarea name="text" aria-label="Mensagem" placeholder="Conversar em #{channel_name}" rows="2" maxlength="2000" required></textarea>
<button type="submit">Enviar</button>
</div>
</form>"##,
            messages = history(channel)
        )
    };

    format!(
        r##"<!doctype html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{symbol} {channel_name} · Viscall</title>
<meta name="theme-color" content="#202127">
<link rel="manifest" href="/manifest.webmanifest">
<link rel="apple-touch-icon" href="/icon-192.png">
<script src="/call.js" defer></script>
<script src="/profile.js" defer></script>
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
<header>{server_name}{manage_button}</header>
<div class="channels">{channel_groups}</div>
<button type="button" class="local profile-self" id="open-profile"><span class="avatar" id="my-avatar"><span id="my-initial">V</span><img id="my-avatar-image" alt="" hidden></span><span><strong id="my-name">Visitante</strong><small>Meu perfil</small></span></button>
</aside>
<main>
<header id="channel-heading"><span class="hash" aria-hidden="true">{symbol}</span> {channel_name}</header>
<section id="call" aria-label="Chamada" data-url="/call/{server_id}/{channel_id}" data-name="{channel_name}"{call_hidden}>
<strong id="active-voice" hidden></strong>
<div class="call-controls">
<button type="button" id="join-call">Entrar na chamada</button>
<button type="button" id="leave-call" hidden>Sair</button>
<button type="button" data-media="mic" aria-pressed="false" disabled>Microfone</button>
<button type="button" data-media="camera" aria-pressed="false" disabled>Câmera</button>
<button type="button" data-media="screen" aria-pressed="false" disabled>Compartilhar tela</button>
</div>
<p id="call-status" role="status"></p>
<div class="call-media">
<div id="shared-screens" aria-label="Telas compartilhadas"></div>
<div id="remote-media" aria-label="Participantes da chamada"></div>
</div>
</section>
<p id="channel-notice" role="status"></p>
<div id="channel-content" data-voice="{voice}">{channel_content}</div>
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
<h2>Criar canal</h2>
<label>Tipo de canal <select name="kind"><option value="text">Texto</option><option value="voice">Voz</option></select></label>
<label>Nome do canal <input name="name" maxlength="32" required autofocus></label>
<div class="actions"><button type="button" data-close>Cancelar</button><button type="submit">Criar</button></div>
</form>
</dialog>
{manage_dialog}
<dialog id="profile-dialog">
<div class="profile-banner" id="profile-banner">
<img id="profile-banner-image" alt="" hidden>
<button type="button" class="profile-pencil" id="edit-banner" aria-label="Editar banner" aria-expanded="false" aria-controls="banner-options" hidden>✎</button>
<div class="profile-options" id="banner-options" hidden>
<label>Cor do banner <input form="profile-form" name="color" type="color" value="#5656dc"></label>
<button type="button" data-pick="image">Escolher imagem</button>
<button type="button" data-pick="gif">Escolher GIF</button>
<button type="button" data-remove-media="banner">Remover imagem do banner</button>
</div>
</div>
<div class="profile-body">
<div class="profile-avatar-wrap">
<span class="avatar profile-avatar"><span id="profile-initial"></span><img id="profile-avatar-image" alt="" hidden></span>
<button type="button" class="profile-pencil" id="edit-avatar" aria-label="Editar foto do perfil" aria-expanded="false" aria-controls="avatar-options" hidden>✎</button>
<div class="profile-options" id="avatar-options" hidden>
<button type="button" data-pick="avatar">Escolher foto</button>
<button type="button" data-remove-media="avatar">Remover foto</button>
</div>
</div>
<h2 id="profile-name">Perfil</h2>
<p id="profile-bio"></p>
<form id="profile-form" hidden>
<label>Nome de exibição <input name="name" maxlength="32" required></label>
<label>Sobre mim <textarea name="bio" maxlength="190" rows="3"></textarea></label>
<input name="image" type="file" accept="image/png,image/jpeg,image/webp" hidden>
<input name="gif" type="file" accept="image/gif" hidden>
<input name="avatar" type="file" accept="image/png,image/jpeg,image/webp" hidden>
<p id="profile-status" role="status"></p>
<div class="actions"><button type="button" data-close>Cancelar</button><button type="submit">Salvar</button></div>
</form>
<button type="button" data-close id="close-profile">Fechar</button>
</div>
</dialog>
</body>
</html>"##
    )
}
