use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write as _};

pub struct Message {
    pub author: String,
    pub text: String,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
}

pub struct Channel {
    pub name: String,
    pub messages: Vec<Message>,
}

pub struct Server {
    pub name: String,
    pub channels: Vec<Channel>,
}

pub struct Chat {
    pub servers: Vec<Server>,
    journal: File,
}

pub enum ChatError {
    Invalid(&'static str),
    Storage(io::Error),
}

type Change = Result<(usize, usize), ChatError>;

impl Channel {
    fn new(name: String) -> Self {
        Self {
            name,
            messages: Vec::new(),
        }
    }
}

impl Chat {
    pub fn open(path: OsString) -> io::Result<Self> {
        let journal = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(&path)?;
        let mut chat = Self {
            servers: Vec::new(),
            journal,
        };
        chat.add_server("Laboratório".into());
        chat.servers[0]
            .channels
            .push(Channel::new("projetos".into()));
        chat.servers[0].channels[0].messages.push(Message {
            author: "Orbit".into(),
            text: "Bem-vindo ao Laboratório! Use #geral para conversar e #projetos para compartilhar o que você está construindo.".into(),
            avatar_url: None,
            banner_url: None,
        });
        for line in BufReader::new(File::open(path)?).split(b'\n') {
            let line = line?;
            if let Ok(line) = std::str::from_utf8(&line) {
                chat.replay(line);
            }
        }
        Ok(chat)
    }

    fn add_server(&mut self, name: String) {
        self.servers.push(Server {
            name,
            channels: vec![Channel::new("geral".into())],
        });
    }

    fn record(&mut self, record: &str) -> Result<(), ChatError> {
        writeln!(self.journal, "\n{record}\t.").map_err(ChatError::Storage)?;
        self.journal.sync_data().map_err(ChatError::Storage)
    }

    pub fn create_server(&mut self, name: &str) -> Change {
        validate(name, 40, "Use de 1 a 40 caracteres no nome do servidor.")?;
        self.record(&format!("S\t{}", encode(name)))?;
        let index = self.servers.len();
        self.add_server(name.to_owned());
        Ok((index, 0))
    }

    pub fn create_channel(&mut self, server: usize, name: &str) -> Change {
        validate(name, 32, "Use de 1 a 32 caracteres no nome do canal.")?;
        let name = name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-")
            .to_lowercase();
        if name.is_empty() {
            return Err(ChatError::Invalid(
                "Use de 1 a 32 caracteres no nome do canal.",
            ));
        }
        let channels = &self
            .servers
            .get(server)
            .ok_or(ChatError::Invalid("Servidor inexistente."))?
            .channels;
        if channels.iter().any(|channel| channel.name == name) {
            return Err(ChatError::Invalid("Já existe um canal com esse nome."));
        }
        let index = channels.len();
        self.record(&format!("C\t{server}\t{}", encode(&name)))?;
        self.servers[server].channels.push(Channel::new(name));
        Ok((server, index))
    }

    pub fn send(
        &mut self,
        server: usize,
        channel: usize,
        author: &str,
        text: &str,
        avatar_url: &str,
        banner_url: &str,
    ) -> Change {
        validate(author, 32, "Use de 1 a 32 caracteres no nome.")?;
        validate(text, 2000, "Use de 1 a 2000 caracteres na mensagem.")?;
        let avatar_url = validate_media_url(
            avatar_url,
            1000,
            "Use um link http(s) de até 1000 caracteres para o avatar.",
        )?;
        let banner_url = validate_media_url(
            banner_url,
            1000,
            "Use um link http(s) de até 1000 caracteres para o banner.",
        )?;
        if self
            .servers
            .get(server)
            .and_then(|s| s.channels.get(channel))
            .is_none()
        {
            return Err(ChatError::Invalid("Canal inexistente."));
        }
        self.record(&format!(
            "M\t{server}\t{channel}\t{}\t{}\t{}\t{}",
            encode(author),
            encode(text),
            encode(avatar_url.as_deref().unwrap_or("")),
            encode(banner_url.as_deref().unwrap_or(""))
        ))?;
        self.servers[server].channels[channel]
            .messages
            .push(Message {
                author: author.to_owned(),
                text: text.to_owned(),
                avatar_url,
                banner_url,
            });
        Ok((server, channel))
    }

    fn replay(&mut self, line: &str) {
        let parts: Vec<_> = line.trim_end_matches('\r').split('\t').collect();
        match parts.as_slice() {
            ["S", name, "."] => {
                if let Some(name) = decode(name) {
                    self.add_server(name);
                }
            }
            ["C", server, name, "."] => {
                if let (Ok(index), Some(name)) = (server.parse::<usize>(), decode(name)) {
                    if let Some(server) = self.servers.get_mut(index) {
                        server.channels.push(Channel::new(name));
                    }
                }
            }
            ["M", server, channel, author, text, "."] => {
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
                    room.messages.push(Message {
                        author,
                        text,
                        avatar_url: None,
                        banner_url: None,
                    });
                }
            }
            ["M", server, channel, author, text, avatar_url, banner_url, "."] => {
                let (Ok(server), Ok(channel)) = (server.parse::<usize>(), channel.parse::<usize>())
                else {
                    return;
                };
                let (Some(author), Some(text), Some(avatar_url), Some(banner_url)) = (
                    decode(author),
                    decode(text),
                    decode(avatar_url),
                    decode(banner_url),
                ) else {
                    return;
                };
                if let Some(room) = self
                    .servers
                    .get_mut(server)
                    .and_then(|s| s.channels.get_mut(channel))
                {
                    room.messages.push(Message {
                        author,
                        text,
                        avatar_url: (!avatar_url.is_empty()).then_some(avatar_url),
                        banner_url: (!banner_url.is_empty()).then_some(banner_url),
                    });
                }
            }
            _ => {}
        }
    }
}

fn validate(value: &str, limit: usize, message: &'static str) -> Result<(), ChatError> {
    let has_visible_text = value.chars().any(|char| !char.is_whitespace());
    if !has_visible_text || value.chars().count() > limit || value.contains('\0') {
        return Err(ChatError::Invalid(message));
    }
    Ok(())
}

fn validate_media_url(
    value: &str,
    limit: usize,
    message: &'static str,
) -> Result<Option<String>, ChatError> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().count() > limit || value.contains('\0') {
        return Err(ChatError::Invalid(message));
    }
    if !(value.starts_with("https://") || value.starts_with("http://")) {
        return Err(ChatError::Invalid(message));
    }
    Ok(Some(value.to_owned()))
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
