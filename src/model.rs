use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Seek, SeekFrom, Write as _};

pub struct Message {
    pub author: String,
    pub text: String,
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
    storage_failed: bool,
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
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;
        journal.try_lock().map_err(io::Error::other)?;
        let mut chat = Self {
            servers: Vec::new(),
            journal,
            storage_failed: false,
        };
        chat.add_server("Laboratório".into());
        chat.servers[0]
            .channels
            .push(Channel::new("projetos".into()));
        chat.servers[0].channels[0].messages.push(Message {
            author: "Orbit".into(),
            text: "Bem-vindo ao Laboratório! Use #geral para conversar e #projetos para compartilhar o que você está construindo.".into(),
        });
        for line in BufReader::new(chat.journal.try_clone()?).split(b'\n') {
            let line = line?;
            if let Ok(line) = std::str::from_utf8(&line) {
                chat.replay(line);
            }
        }
        Ok(chat)
    }

    pub fn channel(&self, server: usize, channel: usize) -> Option<&Channel> {
        self.servers.get(server)?.channels.get(channel)
    }

    fn add_server(&mut self, name: String) {
        self.servers.push(Server {
            name,
            channels: vec![Channel::new("geral".into())],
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

    pub fn send(&mut self, server: usize, channel: usize, author: &str, text: &str) -> Change {
        validate(author, 32, "Use de 1 a 32 caracteres no nome.")?;
        validate(text, 2000, "Use de 1 a 2000 caracteres na mensagem.")?;
        if self
            .servers
            .get(server)
            .and_then(|s| s.channels.get(channel))
            .is_none()
        {
            return Err(ChatError::Invalid("Canal inexistente."));
        }
        self.record(&format!(
            "M\t{server}\t{channel}\t{}\t{}",
            encode(author),
            encode(text)
        ))?;
        self.servers[server].channels[channel]
            .messages
            .push(Message {
                author: author.to_owned(),
                text: text.to_owned(),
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
                    room.messages.push(Message { author, text });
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
            assert!(chat.send(0, 0, "Viscall", "Ação\n<teste>").is_ok());
        }
        {
            let chat = Chat::open(path.clone().into_os_string())?;
            let messages = &chat.channel(0, 0).unwrap().messages;
            assert_eq!(messages[2].text, "Ação\n<teste>");
        }
        std::fs::remove_file(path)
    }
}
