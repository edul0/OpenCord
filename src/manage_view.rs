use crate::{
    model::{Chat, Server},
    view::escape,
};
use std::fmt::Write;

fn options(items: impl IntoIterator<Item = (String, String)>) -> String {
    let mut html = String::new();
    for (id, name) in items {
        write!(
            html,
            r#"<option value="{}">{}</option>"#,
            escape(&id),
            escape(&name)
        )
        .unwrap();
    }
    html
}

fn indexed_options(names: &[String]) -> String {
    options(
        names
            .iter()
            .enumerate()
            .map(|(id, name)| (id.to_string(), name.clone())),
    )
}

pub fn dialog(chat: &Chat, server: &Server, id: usize) -> String {
    let roles = indexed_options(&server.roles);
    let categories = indexed_options(&server.categories);
    let mut channels = String::new();
    for (id, channel) in server.channels.iter().enumerate() {
        let category = channel
            .category
            .map(|id| id.to_string())
            .unwrap_or_default();
        let role = channel.role.map(|id| id.to_string()).unwrap_or_default();
        write!(
            channels,
            r#"<option value="{id}" data-category="{category}" data-role="{role}">{}</option>"#,
            escape(&channel.name)
        )
        .unwrap();
    }
    let mut profiles: Vec<_> = chat.profiles.iter().collect();
    profiles.sort_by(|(id_a, a), (id_b, b)| a.name.cmp(&b.name).then(id_a.cmp(id_b)));
    let profiles = options(profiles.into_iter().map(|(id, profile)| {
        let current = server
            .members
            .get(id)
            .map(|roles| {
                server
                    .roles
                    .iter()
                    .enumerate()
                    .filter(|(id, _)| roles.contains(id))
                    .map(|(_, name)| name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|names| !names.is_empty());
        let label = match current {
            Some(roles) => format!("{} ({roles}) · {}", profile.name, &id[..6]),
            None => format!("{} · {}", profile.name, &id[..6]),
        };
        (id.clone(), label)
    }));
    let server = format!(r#"<input type="hidden" name="server" value="{id}">"#);
    format!(
        r#"<dialog id="manage-dialog">
<div class="manage-heading"><h2>Configurações do servidor</h2><button type="button" data-close>Fechar</button></div>
<form action="/manage" method="post">{server}<input type="hidden" name="action" value="category">
<label>Nova categoria <input name="name" maxlength="40" required></label><button type="submit">Criar categoria</button></form>
<form action="/manage" method="post">{server}<input type="hidden" name="action" value="role">
<label>Novo cargo <input name="name" maxlength="40" required></label><button type="submit">Criar cargo</button></form>
<form action="/manage" method="post">{server}<input type="hidden" name="action" value="member">
<label>Perfil <select name="profile" required><option value="">Selecione</option>{profiles}</select></label>
<label>Cargo <select name="role" required><option value="">Selecione</option>{roles}</select></label>
<label class="checkbox-label"><input type="checkbox" name="remove"> Remover este cargo do perfil</label>
<button type="submit">Aplicar cargo</button></form>
<form action="/manage" method="post" id="manage-channel">{server}<input type="hidden" name="action" value="channel">
<label>Canal <select name="channel">{channels}</select></label>
<label>Categoria <select name="category"><option value="">Sem categoria</option>{categories}</select></label>
<label>Quem pode acessar <select name="role"><option value="">Todos os participantes</option>{roles}</select></label>
<button type="submit">Salvar canal</button></form></dialog>"#
    )
}
