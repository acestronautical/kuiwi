//! Shows Kuiwi in a web browser on this computer, for trying it without a Kindle.

use std::{
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    time::Duration,
};

use anyhow::Result;

use crate::App;

fn reply(stream: &mut TcpStream, status: &str, kind: &str, extra: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{extra}\r\n",
        body.len()
    )?;
    stream.write_all(body)
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let code = text.get(at + 1..at + 3).and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (bytes[at], code) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn answer(mut stream: TcpStream, app: &mut App, frame: &mut u64) -> Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let (mut ours, mut from_page, mut length) = (false, false, 0);
    let mut line = String::new();
    while reader.read_line(&mut line)? > 2 {
        let (name, value) = line.split_once(':').unwrap_or((&line, ""));
        match name.to_ascii_lowercase().as_str() {
            "host" => ours = matches!(value.trim().rsplit_once(':'), Some(("127.0.0.1" | "localhost", _))),
            "x-kuiwi" => from_page = true,
            "content-length" => length = value.trim().parse().unwrap_or(0),
            _ => {}
        }
        line.clear();
    }
    // Other web pages can reach this too, and must not press buttons or add files. They cannot send this header.
    if !ours || first.starts_with("POST") && !from_page {
        return Ok(reply(&mut stream, "403 Forbidden", "text/plain", "", b"")?);
    }
    let path = first.split(' ').nth(1).unwrap_or("/");
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    match path {
        "/do" if first.starts_with("POST") => {
            if app.step(&decode(query))? {
                app.draw()?;
                *frame += 1;
            }
            reply(&mut stream, "204 No Content", "text/plain", "", b"")?;
        }
        "/add" if first.starts_with("POST") => {
            let mut file = reader.take(length);
            let added = app.add(&decode(query), &mut file);
            // A browser only listens for the answer once it has sent everything.
            std::io::copy(&mut file, &mut std::io::sink())?;
            match added {
                Ok(()) => reply(&mut stream, "204 No Content", "text/plain", "", b"")?,
                Err(e) => reply(&mut stream, "400 Bad Request", "text/plain; charset=utf-8", "", format!("{e:#}").as_bytes())?,
            }
        }
        "/frame" if query == format!("seen={frame}") => reply(&mut stream, "204 No Content", "text/plain", "", b"")?,
        "/frame" => {
            let (w, h) = app.canvas.size();
            reply(&mut stream, "200 OK", "application/octet-stream", &format!("X-Frame: {w} {h} {frame}\r\n"), &app.canvas.gray)?;
        }
        "/icon.svg" => reply(&mut stream, "200 OK", "image/svg+xml", "", kuiwi_ui::ICON)?,
        "/" => reply(&mut stream, "200 OK", "text/html; charset=utf-8", "", include_bytes!("view.html"))?,
        _ => reply(&mut stream, "404 Not Found", "text/plain", "", b"")?,
    }
    Ok(())
}

pub fn serve(app: &mut App, port: u16) -> Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    listener.set_nonblocking(true)?;
    println!("Kuiwi is at http://127.0.0.1:{port}/");
    app.draw()?;
    let mut frame = 1;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Err(e) = answer(stream, app, &mut frame) {
                    eprintln!("{e:#}");
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                app.shell.save()?;
                if app.shell.idle()? {
                    app.draw()?;
                    frame += 1;
                }
                std::thread::sleep(Duration::from_millis(8));
            }
            Err(e) => return Err(e.into()),
        }
    }
}
