use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::Duration;

pub const DISCORD_CLIENT_ID: &str = "1576816469206106212";
pub const OWNER_DISCORD_ID: &str = "1094891598107652167";
const OAUTH_PORT: u16 = 58432;
const OAUTH_REDIRECT: &str = "http://127.0.0.1:58432/callback";

#[derive(Serialize, Deserialize, Clone)]
pub struct DiscordSession {
    pub token: String,
    pub user_id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
    pub discriminator: String,
}

#[derive(Serialize, Clone)]
pub struct FriendSuggestion {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
    pub source: String,
}

fn data_dir() -> PathBuf {
    let base = dirs::data_local_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Clipify");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn session_path() -> PathBuf {
    data_dir().join("discord_session.json")
}

pub fn load_session() -> Option<DiscordSession> {
    let data = fs::read_to_string(session_path()).ok()?;
    serde_json::from_str(&data).ok()
}

pub fn save_session(s: &DiscordSession) {
    let _ = fs::write(session_path(), serde_json::to_string_pretty(s).unwrap_or_default());
}

pub fn clear_session() {
    let _ = fs::remove_file(session_path());
}

pub fn avatar_url(user_id: &str, avatar: &Option<String>, discriminator: &str) -> Option<String> {
    if let Some(a) = avatar {
        let ext = if a.starts_with("a_") { "gif" } else { "png" };
        return Some(format!("https://cdn.discordapp.com/avatars/{}/{}.{}?size=128", user_id, a, ext));
    }
    let idx = discriminator.parse::<u32>().unwrap_or(0) % 5;
    Some(format!("https://cdn.discordapp.com/embed/avatars/{}.png", idx))
}

fn fetch_me(token: &str) -> Result<DiscordSession, String> {
    let client = reqwest::blocking::Client::new();
    let res = client
        .get("https://discord.com/api/v10/users/@me")
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("Discord API error: {}", res.status()));
    }
    let v: serde_json::Value = res.json().map_err(|e| e.to_string())?;
    Ok(DiscordSession {
        token: token.to_string(),
        user_id: v["id"].as_str().unwrap_or("").to_string(),
        username: v["username"].as_str().unwrap_or("user").to_string(),
        global_name: v["global_name"].as_str().map(|s| s.to_string()),
        avatar: v["avatar"].as_str().map(|s| s.to_string()),
        discriminator: v["discriminator"].as_str().unwrap_or("0").to_string(),
    })
}

fn exchange_code(code: &str) -> Result<String, String> {
    // User OAuth code flow only (no bot). Discord requires client_secret.
    let secret = std::env::var("DISCORD_CLIENT_SECRET").unwrap_or_default();
    if secret.is_empty() {
        return Err(
            "Set DISCORD_CLIENT_SECRET env var to your Discord app Client Secret (Developer Portal → OAuth2). No bot/server install is used."
                .into(),
        );
    }
    let client = reqwest::blocking::Client::new();
    let res = client
        .post("https://discord.com/api/oauth2/token")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .form(&[
            ("client_id", DISCORD_CLIENT_ID),
            ("client_secret", secret.as_str()),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", OAUTH_REDIRECT),
        ])
        .send()
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        let body = res.text().unwrap_or_default();
        return Err(format!("Token exchange failed: {}", body.chars().take(300).collect::<String>()));
    }
    let v: serde_json::Value = res.json().map_err(|e| e.to_string())?;
    v["access_token"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| "No access_token in Discord response".to_string())
}

fn urlencoding_encode(s: &str) -> String {
    s.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
        _ => format!("%{:02X}", b),
    }).collect()
}

fn urlencoding_decode(s: &str) -> String {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i+1..i+3], 16) {
                out.push(v); i += 3; continue;
            }
        }
        out.push(bytes[i]); i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn open_browser(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    { Command::new("cmd").args(["/C", "start", "", url]).spawn().map_err(|e| e.to_string())?; }
    #[cfg(not(windows))]
    { Command::new("xdg-open").arg(url).spawn().map_err(|e| e.to_string())?; }
    Ok(())
}

pub fn discord_oauth_login() -> Result<DiscordSession, String> {
    let listener = TcpListener::bind(("127.0.0.1", OAUTH_PORT))
        .map_err(|e| format!("Port {} in use: {}", OAUTH_PORT, e))?;
    listener.set_nonblocking(true).ok();

    // User login only — identify + email + guilds. No bot, no applications.commands, no guilds.join.
    let auth = format!(
        "https://discord.com/api/oauth2/authorize?client_id={}&response_type=code&redirect_uri={}&scope=identify%20email%20guilds",
        DISCORD_CLIENT_ID, urlencoding_encode(OAUTH_REDIRECT)
    );
    open_browser(&auth)?;

    let start = std::time::Instant::now();
    loop {
        if start.elapsed() > Duration::from_secs(120) {
            return Err("Discord login timed out".into());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut buf = [0u8; 8192];
                stream.set_read_timeout(Some(Duration::from_secs(3))).ok();
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first = req.lines().next().unwrap_or("").to_string();
                let path = first.split_whitespace().nth(1).unwrap_or("").to_string();

                let mut token: Option<String> = None;
                let mut auth_code: Option<String> = None;
                if let Some(idx) = path.find("access_token=") {
                    let rest = &path[idx + 13..];
                    let t = rest.split('&').next().unwrap_or("").split('#').next().unwrap_or("");
                    if !t.is_empty() { token = Some(urlencoding_decode(t)); }
                }
                if let Some(idx) = path.find("code=") {
                    let rest = &path[idx + 5..];
                    let c = rest.split('&').next().unwrap_or("").split('#').next().unwrap_or("");
                    if !c.is_empty() { auth_code = Some(urlencoding_decode(c)); }
                }

                let html = if token.is_some() || auth_code.is_some() {
                    r#"<!DOCTYPE html><html><body style="background:#0b0b0f;color:#fff;font-family:system-ui;display:grid;place-items:center;height:100vh;margin:0"><div style="text-align:center"><h1 style="color:#00BFFF">You are in</h1><p>Return to Clipify.</p></div></body></html>"#
                } else {
                    r#"<!DOCTYPE html><html><body style="background:#0b0b0f;color:#fff;font-family:system-ui;display:grid;place-items:center;height:100vh;margin:0"><div><h1 style="color:#00BFFF">Clipify</h1><p>Finishing login…</p></div>
<script>(function(){var h=location.hash?location.hash.slice(1):'';var q=location.search?location.search.slice(1):'';var p=new URLSearchParams(h||q);var t=p.get('access_token');var c=p.get('code');if(t)location.replace('/callback?access_token='+encodeURIComponent(t));else if(c)location.replace('/callback?code='+encodeURIComponent(c));})();</script></body></html>"#
                };
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", html.len(), html);
                let _ = stream.write_all(resp.as_bytes());

                if token.is_none() {
                    if let Some(code) = auth_code {
                        match exchange_code(&code) {
                            Ok(tok) => token = Some(tok),
                            Err(e) => {
                                return Err(e);
                            }
                        }
                    }
                }
                if let Some(t) = token {
                    let session = fetch_me(&t)?;
                    save_session(&session);
                    return Ok(session);
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(50)),
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

pub fn friend_suggestions(token: &str) -> Result<Vec<FriendSuggestion>, String> {
    let client = reqwest::blocking::Client::new();
    let mut out = Vec::new();
    let res = client.get("https://discord.com/api/v10/users/@me/guilds")
        .header("Authorization", format!("Bearer {}", token)).send().map_err(|e| e.to_string())?;
    if res.status().is_success() {
        let guilds: Vec<serde_json::Value> = res.json().unwrap_or_default();
        for g in guilds.into_iter().take(12) {
            let id = g["id"].as_str().unwrap_or("").to_string();
            let name = g["name"].as_str().unwrap_or("Server").to_string();
            let icon = g["icon"].as_str().map(|h| format!("https://cdn.discordapp.com/icons/{}/{}.png?size=64", id, h));
            out.push(FriendSuggestion { id, username: name, global_name: Some("Discord server".into()), avatar: icon, source: "guild".into() });
        }
    }
    if let Ok(r) = client.get("https://discord.com/api/v10/users/@me/relationships")
        .header("Authorization", format!("Bearer {}", token)).send() {
        if r.status().is_success() {
            if let Ok(list) = r.json::<Vec<serde_json::Value>>() {
                for item in list.into_iter().filter(|i| i["type"].as_u64() == Some(1)).take(20) {
                    let u = &item["user"];
                    let id = u["id"].as_str().unwrap_or("").to_string();
                    let username = u["username"].as_str().unwrap_or("friend").to_string();
                    let global_name = u["global_name"].as_str().map(|s| s.to_string());
                    let avatar = u["avatar"].as_str().map(|s| s.to_string());
                    let disc_n = u["discriminator"].as_str().unwrap_or("0");
                    out.push(FriendSuggestion {
                        id: id.clone(), username, global_name,
                        avatar: avatar_url(&id, &avatar, disc_n), source: "friend".into(),
                    });
                }
            }
        }
    }
    Ok(out)
}
