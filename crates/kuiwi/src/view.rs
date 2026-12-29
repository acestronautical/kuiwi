//! Shows Kuiwi in a web browser on this computer, for trying it without a Kindle.

use std::{
    io::{BufRead, BufReader, ErrorKind, Write},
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
    let mut line = String::new();
    while reader.read_line(&mut line)? > 2 {
        line.clear();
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
        "/frame" if query == format!("seen={frame}") => reply(&mut stream, "204 No Content", "text/plain", "", b"")?,
        "/frame" => {
            let (w, h) = (app.width, app.height);
            reply(&mut stream, "200 OK", "application/octet-stream", &format!("X-Frame: {w} {h} {frame}\r\n"), &app.canvas.gray)?;
        }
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
                app.save()?;
                if app.reader.idle()? {
                    app.draw()?;
                    frame += 1;
                }
                std::thread::sleep(Duration::from_millis(8));
            }
            Err(e) => return Err(e.into()),
        }
    }
}
