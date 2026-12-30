//! Signing in to someone's own Calibre or drive, in the two ways that web servers have for it.

// The errors are ureq's own.
#![allow(clippy::result_large_err)]

use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Result;
use ring::rand::{SecureRandom, SystemRandom};
use url::{Origin, Url};

/// How the server wants to be told.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Way {
    /// The password as it is, which is only safe over `https`.
    Basic,
    /// Only a sum made with the password.
    Digest { realm: String, nonce: String, opaque: Option<String>, qop: bool },
}

#[derive(Clone)]
struct Login {
    /// Nothing else gets to see the password.
    to: Origin,
    name: String,
    password: String,
    way: Option<Way>,
    /// How often this way was used.
    count: u32,
}

/// Shared by everything that is loaded at the same time.
#[derive(Clone, Default)]
pub struct SignIn(Arc<Mutex<Option<Login>>>);

/// The parts of `realm="calibre", qop="auth"`.
fn parts(text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some((name, after)) = rest.split_once('=') {
        let name = name.trim_matches([' ', ',']).to_ascii_lowercase();
        let (value, after) = match after.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"').unwrap_or((quoted, "")),
            None => after.split_once(',').unwrap_or((after, "")),
        };
        found.push((name, value.trim().to_string()));
        rest = after;
    }
    found
}

impl Way {
    fn read(header: &str) -> Option<Self> {
        let (kind, rest) = header.trim().split_once(' ').unwrap_or((header.trim(), ""));
        if kind.eq_ignore_ascii_case("basic") {
            return Some(Self::Basic);
        }
        let parts = parts(rest);
        let part = |name: &str| parts.iter().find(|(known, _)| known == name).map(|(_, value)| value.clone());
        let known = part("algorithm").is_none_or(|algorithm| algorithm.eq_ignore_ascii_case("md5"));
        if !kind.eq_ignore_ascii_case("digest") || !known {
            return None;
        }
        let qop = part("qop").is_some_and(|ways| ways.split(',').any(|way| way.trim().eq_ignore_ascii_case("auth")));
        Some(Self::Digest { realm: part("realm")?, nonce: part("nonce")?, opaque: part("opaque"), qop })
    }

    /// `ours` is something that nobody can guess.
    fn header(&self, name: &str, password: &str, (method, path): (&str, &str), count: u32, ours: &str) -> String {
        let Self::Digest { realm, nonce, opaque, qop } = self else {
            return format!("Basic {}", base64(format!("{name}:{password}").as_bytes()));
        };
        let sum = |text: String| format!("{:x}", md5::compute(text));
        let (who, what) = (sum(format!("{name}:{realm}:{password}")), sum(format!("{method}:{path}")));
        let answer = if *qop { sum(format!("{who}:{nonce}:{count:08x}:{ours}:auth:{what}")) } else { sum(format!("{who}:{nonce}:{what}")) };
        let quoted = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"");
        let mut out = format!("Digest username=\"{}\", realm=\"{}\", nonce=\"{nonce}\", uri=\"{path}\", algorithm=MD5, response=\"{answer}\"", quoted(name), quoted(realm));
        if *qop {
            out += &format!(", qop=auth, nc={count:08x}, cnonce=\"{ours}\"");
        }
        if let Some(opaque) = opaque {
            out += &format!(", opaque=\"{opaque}\"");
        }
        out
    }
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for part in bytes.chunks(3) {
        let number = part.iter().fold(0u32, |sum, byte| sum << 8 | u32::from(*byte)) << (8 * (3 - part.len()));
        for n in 0..4 {
            out.push(if n <= part.len() { char::from(LETTERS[(number >> (18 - 6 * n)) as usize & 63]) } else { '=' });
        }
    }
    out
}

fn random() -> String {
    let mut bytes = [0; 16];
    let _ = SystemRandom::new().fill(&mut bytes);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl SignIn {
    fn login(&self) -> std::sync::MutexGuard<'_, Option<Login>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Uses this name and password for the server at `url`, and for no other.
    pub fn set(&self, url: &str, login: Option<&(String, String)>) {
        let to = Url::parse(url).map(|url| url.origin());
        let mut now = self.login();
        let (Ok(to), Some((name, password))) = (to, login) else {
            *now = None;
            return;
        };
        if !now.as_ref().is_some_and(|now| now.to == to && now.name == *name && now.password == *password) {
            *now = Some(Login { to, name: name.clone(), password: password.clone(), way: None, count: 0 });
        }
    }

    /// What to say at `url`, and the way that was used. Nothing if nobody has asked.
    fn header(&self, method: &str, url: &Url) -> Option<(String, Way)> {
        let mut login = self.login();
        let login = login.as_mut().filter(|login| login.to == url.origin())?;
        let way = login.way.clone()?;
        login.count += 1;
        let path = url.query().map_or_else(|| url.path().to_string(), |query| format!("{}?{query}", url.path()));
        Some((way.header(&login.name, &login.password, (method, &path), login.count, &random()), way))
    }

    /// Takes in how the server wants to be told. Returns whether it is worth another try.
    fn learn(&self, url: &Url, answer: &ureq::Response, used: Option<&Way>) -> bool {
        let mut login = self.login();
        let Some(login) = login.as_mut().filter(|login| login.to == url.origin()) else { return false };
        let ways: Vec<Way> = answer.all("www-authenticate").into_iter().filter_map(Way::read).collect();
        // The one that keeps the password to itself, if there is a choice.
        let Some(way) = ways.iter().find(|way| **way != Way::Basic).or(ways.first()) else { return false };
        // The same question again means that the answer was wrong. After some time, a server asks anew.
        let again = used != Some(way);
        (login.way, login.count) = (Some(way.clone()), 0);
        again
    }

    pub fn call(&self, agent: &ureq::Agent, url: &str) -> Result<ureq::Response> {
        self.send(agent, "GET", &Url::parse(url)?, |request| request.call())
    }

    /// The same for any method. `send` may be called again, once the server has said how it wants to be told.
    pub fn send(&self, agent: &ureq::Agent, method: &str, url: &Url, mut send: impl FnMut(ureq::Request) -> Result<ureq::Response, ureq::Error>) -> Result<ureq::Response> {
        let mut tries = 0;
        loop {
            let header = self.header(method, url);
            let mut request = agent.request_url(method, url);
            if let Some((header, _)) = &header {
                request = request.set("Authorization", header);
            }
            tries += 1;
            match send(request) {
                Err(ureq::Error::Status(401, answer)) if tries < 3 && self.learn(url, &answer, header.as_ref().map(|(_, way)| way)) => {}
                answer => return Ok(answer?),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };

    use super::*;

    #[test]
    fn the_sum_is_the_one_in_the_standard() {
        let way = Way::read(r#"Digest realm="testrealm@host.com", qop="auth,auth-int", nonce="dcd98b7102dd2f0e8b11d0f600bfb0c093", opaque="5ccc069c403ebaf9f0171e9517f40e41""#).unwrap();
        let header = way.header("Mufasa", "Circle Of Life", ("GET", "/dir/index.html"), 1, "0a4f113b");
        assert!(header.contains("response=\"6629fae49393a05397450978507c4ef1\"") && header.contains("nc=00000001"), "{header}");
        assert!(header.ends_with("opaque=\"5ccc069c403ebaf9f0171e9517f40e41\""));
        assert_eq!(Way::Basic.header("user", "pw", ("GET", "/"), 1, ""), "Basic dXNlcjpwdw==");
        assert_eq!([base64(b"a:b"), base64(b"ab")], ["YTpi", "YWI="]);
        assert_eq!(Way::read("Digest realm=\"x\", nonce=\"y\", algorithm=SHA-256"), None);
    }

    /// A server that wants a sum, and changes its question after two answers. Returns its address.
    fn server() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut right = 0;
            for stream in listener.incoming().flatten() {
                let mut lines = BufReader::new(&stream).lines().map_while(Result::ok);
                let path = lines.next().unwrap_or_default().split(' ').nth(1).unwrap_or("").to_string();
                let said = lines.take_while(|line| !line.is_empty()).find_map(|line| line.strip_prefix("Authorization: Digest ").map(parts));
                let nonce = format!("n{}", right / 2);
                let part = |name: &str| said.iter().flatten().find(|(known, _)| known == name).map(|(_, value)| value.clone()).unwrap_or_default();
                let way = Way::Digest { realm: "calibre".into(), nonce: part("nonce"), opaque: None, qop: true };
                let expected = way.header("reader", "tea & Cake", ("GET", &path), u32::from_str_radix(&part("nc"), 16).unwrap_or(0), &part("cnonce"));
                let ok = part("nonce") == nonce && expected.contains(&format!("response=\"{}\"", part("response")));
                right += u32::from(ok);
                let head = if ok { "200 OK".into() } else { format!("401 No\r\nWWW-Authenticate: Digest realm=\"calibre\", nonce=\"{nonce}\", algorithm=\"MD5\", qop=\"auth\"") };
                let _ = write!(&stream, "HTTP/1.1 {head}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        });
        url
    }

    #[test]
    fn the_password_goes_to_its_own_server_only() {
        let (url, other, agent, sign_in) = (server(), server(), ureq::agent(), SignIn::default());
        let status = |url: &str| match sign_in.call(&agent, &format!("{url}/ajax/search/x?query=a+b")) {
            Ok(answer) => answer.status(),
            Err(e) => match e.downcast_ref() {
                Some(ureq::Error::Status(status, _)) => *status,
                _ => 0,
            },
        };
        let login = |password: &str| Some(("reader".to_string(), password.to_string()));
        assert_eq!(status(&url), 401);
        sign_in.set(&url, login("wrong").as_ref());
        assert_eq!(status(&url), 401);
        sign_in.set(&url, login("tea & Cake").as_ref());
        assert_eq!([(); 5].map(|()| status(&url)), [200; 5], "also when it asks anew");
        assert_eq!(status(&other), 401);
        sign_in.set(&url, None);
        assert_eq!(status(&url), 401);
    }
}
