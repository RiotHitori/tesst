use anyhow::{anyhow, Result};
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio_tungstenite::{connect_async, tungstenite::Message as WsMessage};
use url::form_urlencoded;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TikTokEvent {
    Connected,
    Comment {
        user: String,
        nickname: String,
        message: String,
    },
    Gift {
        user: String,
        nickname: String,
        gift_name: String,
        diamonds: u32,
        count: u32,
    },
    Like {
        user: String,
        count: u32,
    },
    Follow {
        user: String,
    },
    Share {
        user: String,
    },
    ViewerCount {
        count: u32,
    },
    Disconnected,
    Error {
        message: String,
    },
}

type WsStream = tokio_tungstenite::WebSocketStream<
    tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
>;

pub struct TikTokClient {
    username: String,
    api_key: String,
    write: Option<futures::stream::SplitSink<WsStream, WsMessage>>,
    read: Option<futures::stream::SplitStream<WsStream>>,
    pending: std::collections::VecDeque<TikTokEvent>,
    saw_connected: bool,
}

impl TikTokClient {
    pub fn new(username: &str, api_key: &str) -> Result<Self> {
        let clean_username = username.trim_start_matches('@').trim().to_string();
        if clean_username.is_empty() {
            return Err(anyhow!("TikTok username rong"));
        }
        if api_key.trim().is_empty() {
            return Err(anyhow!(
                "Thieu Euler API Key — lay tai https://www.eulerstream.com"
            ));
        }
        Ok(Self {
            username: clean_username,
            api_key: api_key.trim().to_string(),
            write: None,
            read: None,
            pending: std::collections::VecDeque::new(),
            saw_connected: false,
        })
    }

    pub async fn connect(&mut self) -> Result<()> {
        let query = form_urlencoded::Serializer::new(String::new())
            .append_pair("uniqueId", &self.username)
            .append_pair("apiKey", &self.api_key)
            .append_pair("features.normalizeUniqueId", "true")
            .append_pair("features.bundleEvents", "true")
            .finish();
        let url = format!("wss://ws.eulerstream.com?{query}");
        tracing::info!("Connecting EulerStream for @{}", self.username);

        let (ws, _) = connect_async(&url).await.map_err(|e| {
            anyhow!(
                "EulerStream WS failed: {} — kiem tra API key / @{} dang LIVE?",
                e,
                self.username
            )
        })?;
        let (write, read) = ws.split();
        self.write = Some(write);
        self.read = Some(read);
        self.saw_connected = false;
        self.pending.clear();
        // Connected khi nhan room info / event dau
        Ok(())
    }

    pub async fn next_event(&mut self) -> Result<Option<TikTokEvent>> {
        if let Some(evt) = self.pending.pop_front() {
            return Ok(Some(evt));
        }

        let read = self
            .read
            .as_mut()
            .ok_or_else(|| anyhow!("not connected — call connect() first"))?;

        loop {
            if let Some(evt) = self.pending.pop_front() {
                return Ok(Some(evt));
            }

            match read.next().await {
                Some(Ok(WsMessage::Text(text))) => {
                    let events = parse_euler_payload(&text);
                    if !events.is_empty() {
                        if !self.saw_connected {
                            self.saw_connected = true;
                            self.pending.push_back(TikTokEvent::Connected);
                        }
                        for e in events {
                            self.pending.push_back(e);
                        }
                        if let Some(evt) = self.pending.pop_front() {
                            return Ok(Some(evt));
                        }
                    } else if !self.saw_connected {
                        // Room info / heartbeat JSON
                        self.saw_connected = true;
                        return Ok(Some(TikTokEvent::Connected));
                    }
                }
                Some(Ok(WsMessage::Binary(bin))) => {
                    // Mot so ban Euler gui binary; thu decode UTF-8 JSON
                    if let Ok(text) = String::from_utf8(bin) {
                        let events = parse_euler_payload(&text);
                        if !events.is_empty() {
                            if !self.saw_connected {
                                self.saw_connected = true;
                                self.pending.push_back(TikTokEvent::Connected);
                            }
                            for e in events {
                                self.pending.push_back(e);
                            }
                            if let Some(evt) = self.pending.pop_front() {
                                return Ok(Some(evt));
                            }
                        } else if !self.saw_connected {
                            self.saw_connected = true;
                            return Ok(Some(TikTokEvent::Connected));
                        }
                    } else if !self.saw_connected {
                        self.saw_connected = true;
                        return Ok(Some(TikTokEvent::Connected));
                    }
                }
                Some(Ok(WsMessage::Ping(p))) => {
                    if let Some(w) = self.write.as_mut() {
                        let _ = w.send(WsMessage::Pong(p)).await;
                    }
                }
                Some(Ok(WsMessage::Close(_))) => {
                    return Ok(Some(TikTokEvent::Disconnected));
                }
                Some(Ok(_)) => continue,
                Some(Err(e)) => return Err(anyhow!("WS read error: {}", e)),
                None => return Ok(None),
            }
        }
    }

    pub fn username(&self) -> &str {
        &self.username
    }
}

fn parse_euler_payload(text: &str) -> Vec<TikTokEvent> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let mut out = Vec::new();

    if let Some(arr) = v.get("messages").and_then(|m| m.as_array()) {
        for msg in arr {
            if let Some(evt) = parse_one_message(msg) {
                out.push(evt);
            }
        }
        return out;
    }

    // Single event object
    if let Some(evt) = parse_one_message(&v) {
        out.push(evt);
    }
    out
}

fn parse_one_message(msg: &serde_json::Value) -> Option<TikTokEvent> {
    // type / method / __typename
    let ty = msg
        .get("type")
        .or_else(|| msg.get("method"))
        .or_else(|| msg.get("event"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Nested data
    let data = msg.get("data").unwrap_or(msg);

    // Object keyed by WebcastChatMessage etc.
    if let Some(obj) = msg.as_object() {
        for (k, inner) in obj {
            let kl = k.to_ascii_lowercase();
            if kl.contains("chat") {
                return parse_chat(inner);
            }
            if kl.contains("gift") {
                return parse_gift(inner);
            }
            if kl.contains("like") {
                return parse_like(inner);
            }
            if kl.contains("social") || kl.contains("follow") {
                return parse_follow(inner);
            }
            if kl.contains("member") || kl.contains("join") {
                return None;
            }
        }
    }

    if ty.contains("chat") || ty == "comment" || ty == "webcastchatmessage" {
        return parse_chat(data);
    }
    if ty.contains("gift") || ty == "webcastgiftmessage" {
        return parse_gift(data);
    }
    if ty.contains("like") || ty == "webcastlikemessage" {
        return parse_like(data);
    }
    if ty.contains("follow") || ty.contains("social") {
        return parse_follow(data);
    }
    if ty.contains("room") || ty.contains("viewer") {
        let count = data
            .get("viewerCount")
            .or_else(|| data.get("total"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0) as u32;
        if count > 0 {
            return Some(TikTokEvent::ViewerCount { count });
        }
    }
    None
}

fn user_fields(v: &serde_json::Value) -> (String, String) {
    let user = v.get("user").unwrap_or(v);
    let unique = user
        .get("uniqueId")
        .or_else(|| user.get("unique_id"))
        .or_else(|| v.get("uniqueId"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let nick = user
        .get("nickname")
        .or_else(|| user.get("nickName"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    (unique, nick)
}

fn parse_chat(v: &serde_json::Value) -> Option<TikTokEvent> {
    let (user, nickname) = user_fields(v);
    let message = v
        .get("comment")
        .or_else(|| v.get("message"))
        .or_else(|| v.get("content"))
        .and_then(|x| x.as_str())?
        .to_string();
    Some(TikTokEvent::Comment {
        user,
        nickname,
        message,
    })
}

fn parse_gift(v: &serde_json::Value) -> Option<TikTokEvent> {
    let (user, nickname) = user_fields(v);
    let details = v
        .get("giftDetails")
        .or_else(|| v.get("gift"))
        .or_else(|| v.get("extendedGiftInfo"))
        .unwrap_or(v);
    let gift_name = details
        .get("giftName")
        .or_else(|| details.get("name"))
        .or_else(|| v.get("giftName"))
        .and_then(|x| x.as_str())
        .unwrap_or("gift")
        .to_string();
    let diamonds = details
        .get("diamondCount")
        .or_else(|| details.get("diamond_count"))
        .or_else(|| v.get("diamondCount"))
        .or_else(|| v.get("diamonds"))
        .and_then(|x| x.as_u64())
        .unwrap_or(0) as u32;
    let count = v
        .get("repeatCount")
        .or_else(|| v.get("repeat_count"))
        .or_else(|| v.get("count"))
        .and_then(|x| x.as_u64())
        .unwrap_or(1) as u32;
    Some(TikTokEvent::Gift {
        user,
        nickname,
        gift_name,
        diamonds,
        count,
    })
}

fn parse_like(v: &serde_json::Value) -> Option<TikTokEvent> {
    let (user, _) = user_fields(v);
    let count = v
        .get("likeCount")
        .or_else(|| v.get("count"))
        .and_then(|x| x.as_u64())
        .unwrap_or(1) as u32;
    Some(TikTokEvent::Like { user, count })
}

fn parse_follow(v: &serde_json::Value) -> Option<TikTokEvent> {
    let (user, _) = user_fields(v);
    if user.is_empty() {
        return None;
    }
    // Social message co the la share/follow — mac dinh follow
    let action = v
        .get("displayType")
        .or_else(|| v.get("action"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if action.contains("share") {
        Some(TikTokEvent::Share { user })
    } else {
        Some(TikTokEvent::Follow { user })
    }
}
