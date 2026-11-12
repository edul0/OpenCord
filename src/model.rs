use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Seek, SeekFrom, Write as _};

pub struct Message {
    pub author: String,
    pub text: String,
    pub profile: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChannelKind {
    Text,
    Voice,
}

pub struct Profile {
    pub name: String,
    pub bio: String,
    pub color: String,
    pub banner: String,
    pub avatar: String,
}

pub struct Channel {
    pub kind: ChannelKind,
    pub category: Option<usize>,
    pub role: Option<usize>,
    pub name: String,
    pub messages: Vec<Message>,
}

pub struct Server {
    pub name: String,
    pub channels: Vec<Channel>,
    pub owner: Option<String>,
    pub categories: Vec<String>,
    pub roles: Vec<String>,
    pub members: HashMap<String, HashSet<usize>>,
}

pub struct Chat {
    pub servers: Vec<Server>,
    pub profiles: HashMap<String, Profile>,
    journal: File,
    storage_failed: bool,
}

pub enum ChatError {
    Invalid(&'static str),
    Storage(io::Error),
}

type Change = Result<(usize, usize), ChatError>;

impl Server {
    pub fn owned_by(&self, profile: Option<&str>) -> bool {
        profile.is_some() && self.owner.as_deref() == profile
    }

    pub fn can_create_channel(&self, profile: Option<&str>) -> bool {
        self.owner.is_none() || self.owned_by(profile)
    }

    pub fn permits(&self, channel: &Channel, profile: Option<&str>) -> bool {
        channel.role.is_none()
            || self.owned_by(profile)
            || profile
                .and_then(|id| self.members.get(id))
                .is_some_and(|roles| channel.role.is_some_and(|role| roles.contains(&role)))
    }
}

impl Channel {
    fn new(name: String, kind: ChannelKind) -> Self {
        Self {
            name,
            kind,
            category: None,
            role: None,
            messages: Vec::new(),
        }
    }
}

impl Chat {
    pub fn open(path: OsString) -> io::Result<Self> {
        let journal = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;
        journal.try_lock().map_err(io::Error::other)?;
        let mut chat = Self {
            servers: Vec::new(),
            profiles: HashMap::new(),
            journal,
            storage_failed: false,
        };
        chat.add_server("Laboratório".into(), None);
        chat.servers[0]
            .channels
            .push(Channel::new("projetos".into(), ChannelKind::Text));
        chat.servers[0].channels[0].messages.push(Message {
            author: "Viscall".into(),
            profile: None,
            text: "Bem-vindo ao Laboratório! Use #geral para conversar e #projetos para compartilhar o que você está construindo.".into(),
        });
        for line in BufReader::new(chat.journal.try_clone()?).split(b'\n') {
            let line = line?;
            if let Ok(line) = std::str::from_utf8(&line) {
                chat.replay(line);
            }
        }
        for id in 0..1 {
            if !chat.servers[id]
                .channels
                .iter()
                .any(|channel| channel.kind == ChannelKind::Voice)
            {
                chat.create_channel(id, "conversa", ChannelKind::Voice)
                    .map_err(|error| match error {
                        ChatError::Storage(error) => error,
                        ChatError::Invalid(message) => io::Error::other(message),
                    })?;
            }
        }
        Ok(chat)
    }

    pub fn channel(&self, server: usize, channel: usize) -> Option<&Channel> {
        self.servers.get(server)?.channels.get(channel)
    }

    fn add_server(&mut self, name: String, owner: Option<String>) {
        let mut channels = vec![Channel::new("geral".into(), ChannelKind::Text)];
        if owner.is_some() {
            channels.push(Channel::new("conversa".into(), ChannelKind::Voice));
        }
        self.servers.push(Server {
            name,
            channels,
            owner,
            categories: Vec::new(),
            roles: Vec::new(),
            members: HashMap::new(),
        });
    }

    fn record(&mut self, record: &str) -> Result<(), ChatError> {
        if self.storage_failed {
            return Err(ChatError::Storage(io::Error::other(
                "Arquivo precisa de recuperação.",
            )));
        }
        let end = self
            .journal
            .seek(SeekFrom::End(0))
            .map_err(ChatError::Storage)?;
        let result = writeln!(self.journal, "\n{record}\t.").and_then(|_| self.journal.sync_data());
        if let Err(error) = result {
            self.storage_failed = self
                .journal
                .set_len(end)
                .and_then(|_| self.journal.sync_data())
                .is_err();
            return Err(ChatError::Storage(error));
        }
        Ok(())
    }

    pub fn create_server(&mut self, name: &str, owner: Option<String>) -> Change {
        validate(name, 40, "Use de 1 a 40 caracteres no nome do servidor.")?;
        self.record(&format!(
            "S\t{}\t{}",
            encode(name),
            owner.as_deref().unwrap_or_default()
        ))?;
        let index = self.servers.len();
        self.add_server(name.to_owned(), owner);
        Ok((index, 0))
    }

    pub fn create_channel(&mut self, server: usize, name: &str, kind: ChannelKind) -> Change {
        validate(name, 32, "Use de 1 a 32 caracteres no nome do canal.")?;
        let name = name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-")
            .to_lowercase();
        let channels = &self
            .servers
            .get(server)
            .ok_or(ChatError::Invalid("Servidor inexistente."))?
            .channels;
        if channels
            .iter()
            .any(|channel| channel.name == name && channel.kind == kind)
        {
            return Err(ChatError::Invalid("Já existe um canal com esse nome."));
        }
        let index = channels.len();
        let tag = if kind == ChannelKind::Voice { "V" } else { "C" };
        self.record(&format!("{tag}\t{server}\t{}", encode(&name)))?;
        self.servers[server].channels.push(Channel::new(name, kind));
        Ok((server, index))
    }

    pub fn send(
        &mut self,
        server: usize,
        channel: usize,
        author: &str,
        text: &str,
        profile: Option<String>,
    ) -> Change {
        validate(author, 32, "Use de 1 a 32 caracteres no nome.")?;
        validate(text, 2000, "Use de 1 a 2000 caracteres na mensagem.")?;
        if !self
            .channel(server, channel)
            .is_some_and(|room| room.kind == ChannelKind::Text)
        {
            return Err(ChatError::Invalid("Selecione um canal de texto."));
        }
        self.record(&format!(
            "M\t{server}\t{channel}\t{}\t{}\t{}",
            encode(author),
            encode(text),
            profile.as_deref().unwrap_or_default()
        ))?;
        self.servers[server].channels[channel]
            .messages
            .push(Message {
                author: author.to_owned(),
                text: text.to_owned(),
                profile,
            });
        Ok((server, channel))
    }

    pub fn save_profile(&mut self, id: String, profile: Profile) -> Result<(), ChatError> {
        self.record(&format!(
            "P\t{id}\t{}\t{}\t{}\t{}\t{}",
            encode(&profile.name),
            encode(&profile.bio),
            profile.color,
            profile.banner,
            profile.avatar
        ))?;
        self.profiles.insert(id, profile);
        Ok(())
    }

    pub fn configure(
        &mut self,
        server: usize,
        actor: Option<&str>,
        fields: &HashMap<String, String>,
    ) -> Change {
        let room = self
            .servers
            .get(server)
            .ok_or(ChatError::Invalid("Servidor inexistente."))?;
        if !room.owned_by(actor) {
            return Err(ChatError::Invalid(
                "Só o proprietário pode configurar cargos e categorias.",
            ));
        }
        let value = |key| fields.get(key).map(String::as_str).unwrap_or("").trim();
        let index = |key, max| value(key).parse::<usize>().ok().filter(|id| *id < max);
        let optional = |key, max| {
            if value(key).is_empty() {
                Ok(None)
            } else {
                index(key, max)
                    .map(Some)
                    .ok_or(ChatError::Invalid("Seleção inválida."))
            }
        };
        let mut channel = 0;
        let action = match value("action") {
            tag @ ("category" | "role") => {
                let name = value("name");
                validate(name, 40, "Use de 1 a 40 caracteres.")?;
                let list = if tag == "category" {
                    &room.categories
                } else {
                    &room.roles
                };
                if list.iter().any(|item| item.eq_ignore_ascii_case(name)) {
                    return Err(ChatError::Invalid("Já existe um item com esse nome."));
                }
                format!("{tag}\t{}", encode(name))
            }
            "member" => {
                let profile = value("profile");
                if !self.profiles.contains_key(profile) {
                    return Err(ChatError::Invalid("Perfil inexistente."));
                }
                let role = index("role", room.roles.len())
                    .ok_or(ChatError::Invalid("Selecione um cargo."))?;
                let operation = if value("remove") == "on" {
                    "remove"
                } else {
                    "grant"
                };
                format!("member\t{profile}\t{role}\t{operation}")
            }
            "channel" => {
                channel = index("channel", room.channels.len())
                    .ok_or(ChatError::Invalid("Canal inexistente."))?;
                let category = optional("category", room.categories.len())?;
                let role = optional("role", room.roles.len())?;
                if channel == 0 && role.is_some() {
                    return Err(ChatError::Invalid(
                        "Mantenha o canal inicial aberto aos participantes.",
                    ));
                }
                format!(
                    "channel\t{channel}\t{}\t{}",
                    category.map(|id| id.to_string()).unwrap_or_default(),
                    role.map(|id| id.to_string()).unwrap_or_default()
                )
            }
            _ => return Err(ChatError::Invalid("Ação inválida.")),
        };
        let record = format!("A\t{server}\t{action}");
        self.record(&record)?;
        self.replay(&format!("{record}\t."));
        Ok((server, channel))
    }

    fn replay(&mut self, line: &str) {
        let parts: Vec<_> = line.trim_end_matches('\r').split('\t').collect();
        match parts.as_slice() {
            ["S", name, owner @ .., "."] if owner.len() <= 1 => {
                if let Some(name) = decode(name) {
                    self.add_server(
                        name,
                        owner
                            .first()
                            .filter(|id| !id.is_empty())
                            .map(|id| (*id).into()),
                    );
                }
            }
            [tag @ ("C" | "V"), server, name, "."] => {
                if let (Ok(index), Some(name)) = (server.parse::<usize>(), decode(name)) {
                    if let Some(server) = self.servers.get_mut(index) {
                        let kind = if *tag == "V" {
                            ChannelKind::Voice
                        } else {
                            ChannelKind::Text
                        };
                        server.channels.push(Channel::new(name, kind));
                    }
                }
            }
            ["M", server, channel, author, text, rest @ .., "."] if rest.len() <= 1 => {
                let (Ok(server), Ok(channel)) = (server.parse::<usize>(), channel.parse::<usize>())
                else {
                    return;
                };
                let (Some(author), Some(text)) = (decode(author), decode(text)) else {
                    return;
                };
                if let Some(room) = self
                    .servers
                    .get_mut(server)
                    .and_then(|s| s.channels.get_mut(channel))
                {
                    let profile = rest
                        .first()
                        .filter(|id| !id.is_empty())
                        .map(|id| (*id).to_owned());
                    room.messages.push(Message {
                        author,
                        text,
                        profile,
                    });
                }
            }
            ["A", server, action @ .., "."] => {
                if let Some(server) = server
                    .parse::<usize>()
                    .ok()
                    .and_then(|id| self.servers.get_mut(id))
                {
                    match action {
                        ["category", name] => {
                            if let Some(name) = decode(name) {
                                server.categories.push(name);
                            }
                        }
                        ["role", name] => {
                            if let Some(name) = decode(name) {
                                server.roles.push(name);
                            }
                        }
                        ["member", profile, role, operation] => {
                            if let Ok(role) = role.parse::<usize>() {
                                let roles = server.members.entry((*profile).into()).or_default();
                                if *operation == "remove" {
                                    roles.remove(&role);
                                } else {
                                    roles.insert(role);
                                }
                            }
                        }
                        ["channel", channel, category, role] => {
                            if let Some(channel) = channel
                                .parse::<usize>()
                                .ok()
                                .and_then(|id| server.channels.get_mut(id))
                            {
                                channel.category = category.parse().ok();
                                channel.role = role.parse().ok();
                            }
                        }
                        _ => {}
                    }
                }
            }
            ["P", id, name, bio, color, banner, avatar @ .., "."] if avatar.len() <= 1 => {
                if let (Some(name), Some(bio)) = (decode(name), decode(bio)) {
                    self.profiles.insert(
                        (*id).into(),
                        Profile {
                            name,
                            bio,
                            color: (*color).into(),
                            banner: (*banner).into(),
                            avatar: avatar.first().copied().unwrap_or_default().into(),
                        },
                    );
                }
            }
            _ => {}
        }
    }
}

fn validate(value: &str, limit: usize, message: &'static str) -> Result<(), ChatError> {
    if value.is_empty() || value.chars().count() > limit || value.contains('\0') {
        return Err(ChatError::Invalid(message));
    }
    Ok(())
}

fn encode(value: &str) -> String {
    let mut hex = String::with_capacity(value.len() * 2);
    for byte in value.bytes() {
        write!(hex, "{byte:02x}").expect("writing to a String");
    }
    hex
}

fn decode(hex: &str) -> Option<String> {
    let bytes = hex
        .as_bytes()
        .chunks(2)
        .map(|pair| {
            if pair.len() != 2 {
                return None;
            }
            u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()
        })
        .collect::<Option<Vec<_>>>()?;
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_history_and_new_messages_survive_reopening() -> io::Result<()> {
        let path = std::env::temp_dir().join(format!(
            "viscall-test-{}-{}.log",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, "\nM\t0\t0\t4f72626974\t4c656761646f\t.\n")?;
        {
            let mut chat = Chat::open(path.clone().into_os_string())?;
            assert_eq!(chat.channel(0, 0).unwrap().messages[1].text, "Legado");
            assert!(Chat::open(path.clone().into_os_string()).is_err());
            assert!(chat.send(0, 0, "Viscall", "Ação\n<teste>", None).is_ok());
            assert!(chat.create_server("Equipe", Some("owner".into())).is_ok());
            assert!(chat
                .save_profile(
                    "member".into(),
                    Profile {
                        name: "Pessoa".into(),
                        bio: "Bio".into(),
                        color: "#5656dc".into(),
                        banner: String::new(),
                        avatar: String::new(),
                    }
                )
                .is_ok());
            for fields in [
                HashMap::from([
                    ("action".into(), "role".into()),
                    ("name".into(), "Equipe".into()),
                ]),
                HashMap::from([
                    ("action".into(), "category".into()),
                    ("name".into(), "Reuniões".into()),
                ]),
                HashMap::from([
                    ("action".into(), "member".into()),
                    ("profile".into(), "member".into()),
                    ("role".into(), "0".into()),
                ]),
                HashMap::from([
                    ("action".into(), "channel".into()),
                    ("channel".into(), "1".into()),
                    ("category".into(), "0".into()),
                    ("role".into(), "0".into()),
                ]),
            ] {
                assert!(chat.configure(1, Some("member"), &fields).is_err());
                assert!(chat.configure(1, Some("owner"), &fields).is_ok());
            }
        }
        {
            let chat = Chat::open(path.clone().into_os_string())?;
            let messages = &chat.channel(0, 0).unwrap().messages;
            assert_eq!(messages[2].text, "Ação\n<teste>");
            let voice = chat.channel(1, 1).unwrap();
            assert!(voice.kind == ChannelKind::Voice);
            assert_eq!(voice.category, Some(0));
            assert!(chat.servers[1].permits(voice, Some("owner")));
            assert!(chat.servers[1].permits(voice, Some("member")));
            assert!(!chat.servers[1].permits(voice, None));
            assert_eq!(chat.profiles["member"].name, "Pessoa");
        }
        std::fs::remove_file(path)
    }
}
