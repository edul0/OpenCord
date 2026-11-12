mod model;
mod view;

use model::Chat;
use std::collections::HashMap;
use std::env;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

const ADDRESS: &str = "127.0.0.1:8787";

fn main() -> io::Result<()> {
    let listener = TcpListener::bind(ADDRESS)?;
    let mut chat = Chat::open(env::args_os().nth(1).unwrap_or_else(|| "orbit.log".into()))?;
    println!("Orbit Chat: http://{ADDRESS}");
    for incoming in listener.incoming() {
        let mut stream = incoming?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        if let Err(error) = handle(&mut stream, &mut chat) {
            eprintln!("Conexão encerrada: {error}");
        }
    }
    Ok(())
}

fn respond(
    stream: &mut TcpStream,
    status: &str,
    mime: &str,
    body: &str,
    extra: &str,
) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {mime}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; img-src 'self' https: http: data:; frame-ancestors 'none'; form-action 'self'\r\nConnection: close\r\n{extra}\r\n{body}",
        body.len()
    )
}

fn error(stream: &mut TcpStream, status: &str, message: &str) -> io::Result<()> {
    respond(stream, status, "text/plain", message, "")
}

fn redirect(stream: &mut TcpStream, path: &str) -> io::Result<()> {
    respond(
        stream,
        "303 See Other",
        "text/plain",
        "",
        &format!("Location: {path}\r\n"),
    )
}

fn handle(stream: &mut TcpStream, chat: &mut Chat) -> io::Result<()> {
    let mut reader = BufReader::new(&mut *stream);
    let mut line = String::new();
    reader.by_ref().take(8193).read_line(&mut line)?;
    let mut request = line.split_whitespace();
    let (Some(method), Some(path)) = (request.next(), request.next()) else {
        return Ok(());
    };
    let (method, path) = (method.to_owned(), path.to_owned());
    let mut headers = HashMap::new();
    let mut total = line.len();
    loop {
        line.clear();
        let size = reader.by_ref().take(8193).read_line(&mut line)?;
        total += size;
        if total > 8192 {
            return error(
                stream,
                "431 Request Header Fields Too Large",
                "Cabeçalho grande demais.",
            );
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        let Some((key, value)) = line.trim_end().split_once(':') else {
            return error(stream, "400 Bad Request", "Cabeçalho inválido.");
        };
        headers.insert(key.to_ascii_lowercase(), value.trim().to_owned());
    }
    let host = headers.get("host").map(String::as_str);
    if !matches!(host, Some("127.0.0.1:8787" | "localhost:8787")) {
        return error(
            stream,
            "403 Forbidden",
            "Abra o endereço local exibido no terminal.",
        );
    }
    if method == "GET" {
        let (mime, body) = match path.as_str() {
            "/" => return redirect(stream, "/c/0/0"),
            "/orbit.css" => ("text/css", include_str!("orbit.css").to_owned()),
            "/orbit.js" => ("text/javascript", include_str!("orbit.js").to_owned()),
            _ => {
                let Some((kind, server, channel)) = route(&path) else {
                    return error(stream, "404 Not Found", "Página inexistente.");
                };
                let Some(room) = chat
                    .servers
                    .get(server)
                    .and_then(|s| s.channels.get(channel))
                else {
                    return error(stream, "404 Not Found", "Canal inexistente.");
                };
                let page = if kind == "history" {
                    view::history(room)
                } else {
                    view::page(chat, server, channel)
                };
                ("text/html", page)
            }
        };
        return respond(stream, "200 OK", mime, &body, "");
    }
    if method != "POST" {
        return error(stream, "405 Method Not Allowed", "Método inválido.");
    }
    let origin = headers.get("origin").map(String::as_str);
    if origin != host.map(|host| format!("http://{host}")).as_deref() {
        return error(stream, "403 Forbidden", "Origem inválida.");
    }
    let size = headers
        .get("content-length")
        .and_then(|size| size.parse::<usize>().ok());
    let Some(size @ 1..=32768) = size else {
        return error(
            stream,
            "400 Bad Request",
            "Formulário vazio ou grande demais.",
        );
    };
    let mut body = vec![0; size];
    reader.read_exact(&mut body)?;
    let Ok(body) = std::str::from_utf8(&body) else {
        return error(stream, "400 Bad Request", "Formulário inválido.");
    };
    let fields: HashMap<_, _> = body
        .split('&')
        .filter_map(|field| {
            let (key, value) = field.split_once('=')?;
            Some((key, decode(value)?))
        })
        .collect();
    let field = |key| fields.get(key).map(String::as_str).unwrap_or("").trim();
    let id = |key| field(key).parse::<usize>().ok();
    let result = match (path.as_str(), id("server"), id("channel")) {
        ("/server", _, _) => chat.create_server(field("name")),
        ("/channel", Some(server), _) => chat.create_channel(server, field("name")),
        ("/message", Some(server), Some(channel)) => chat.send(
            server,
            channel,
            field("author"),
            field("text"),
            field("avatar"),
            field("banner"),
        ),
        _ => return error(stream, "404 Not Found", "Ação inexistente."),
    };
    match result {
        Ok((server, channel)) => redirect(stream, &format!("/c/{server}/{channel}")),
        Err(model::ChatError::Invalid(message)) => error(stream, "400 Bad Request", message),
        Err(model::ChatError::Storage(error_value)) => {
            eprintln!("Falha ao gravar: {error_value}");
            error(
                stream,
                "500 Internal Server Error",
                "Falha ao salvar a alteração.",
            )
        }
    }
}

fn route(path: &str) -> Option<(&str, usize, usize)> {
    let mut parts = path.strip_prefix('/')?.split('/');
    let kind = parts.next()?;
    if !matches!(kind, "c" | "history") {
        return None;
    }
    let server = parts.next()?.parse().ok()?;
    let channel = parts.next()?.parse().ok()?;
    parts.next().is_none().then_some((kind, server, channel))
}

fn decode(value: &str) -> Option<String> {
    let mut bytes = value.bytes();
    let mut decoded = Vec::new();
    while let Some(byte) = bytes.next() {
        decoded.push(match byte {
            b'+' => b' ',
            b'%' => {
                let high = (bytes.next()? as char).to_digit(16)?;
                let low = (bytes.next()? as char).to_digit(16)?;
                (high * 16 + low) as u8
            }
            other => other,
        });
    }
    String::from_utf8(decoded).ok()
}
