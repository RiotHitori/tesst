use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RobloxUser {
    pub id: u64,
    pub name: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueCharacter {
    pub username: String,
    pub user_id: Option<u64>,
    pub tiktok_username: String,
    pub tiktok_nickname: String,
    pub diamonds: u32,
    pub is_donor: bool,
    pub gift_name: Option<String>,
}

pub struct RobloxClient {
    client: Client,
    bridge_base: String,
    session_key: String,
    place_id: String,
}

impl RobloxClient {
    pub async fn new() -> Result<Self> {
        // Production HTTPS (Roblox published không gọi được localhost)
        // Override: ROBLOX_BRIDGE_URL=http://127.0.0.1:3030
        let bridge_base = std::env::var("ROBLOX_BRIDGE_URL")
            .unwrap_or_else(|_| "https://live.taphoado.com/api".to_string())
            .trim_end_matches('/')
            .to_string();
        Ok(Self {
            client: Client::new(),
            bridge_base,
            session_key: String::new(),
            place_id: String::new(),
        })
    }

    pub fn set_session(&mut self, session_key: String, place_id: String) {
        self.session_key = session_key;
        self.place_id = place_id;
    }

    pub fn get_session_key(&self) -> &str {
        &self.session_key
    }

    pub fn get_place_id(&self) -> &str {
        &self.place_id
    }

    /// Resolve Roblox username → user id (best-effort; Roblox game can also resolve)
    pub async fn get_user_by_username(&self, username: &str) -> Result<RobloxUser> {
        let url = "https://users.roblox.com/v1/usernames/users";
        let body = json!({
            "usernames": [username],
            "excludeBannedUsers": true
        });

        let response = self
            .client
            .post(url)
            .json(&body)
            .send()
            .await?
            .json::<serde_json::Value>()
            .await?;

        let data = response
            .get("data")
            .and_then(|d| d.as_array())
            .ok_or_else(|| anyhow!("Invalid Roblox users response"))?;

        let first = data
            .first()
            .ok_or_else(|| anyhow!("User not found: {}", username))?;

        Ok(RobloxUser {
            id: first.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
            name: first
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(username)
                .to_string(),
            display_name: first
                .get("displayName")
                .and_then(|v| v.as_str())
                .unwrap_or(username)
                .to_string(),
        })
    }

    /// Push character into bridge queue — Roblox polls GET /roblox/pending
    pub async fn enqueue_character(&self, character: QueueCharacter) -> Result<()> {
        if self.session_key.is_empty() {
            return Err(anyhow!("session_key empty — connect Roblox with the same key"));
        }

        let payload = json!({
            "sessionKey": self.session_key,
            "character": {
                "username": character.username,
                "userId": character.user_id,
                "tiktokUsername": character.tiktok_username,
                "tiktokNickname": character.tiktok_nickname,
                "diamonds": character.diamonds,
                "isDonor": character.is_donor,
                "giftName": character.gift_name,
            }
        });

        let url = format!("{}/roblox/queue", self.bridge_base);
        let resp = self.client.post(&url).json(&payload).send().await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(anyhow!("queue failed {}: {}", status, text));
        }

        tracing::info!(
            "Queued {} for Roblox (donor={} diamonds={})",
            character.username,
            character.is_donor,
            character.diamonds
        );
        Ok(())
    }

    pub async fn ensure_registered(&self) -> Result<()> {
        if self.session_key.is_empty() {
            return Ok(());
        }
        let url = format!("{}/roblox/register", self.bridge_base);
        let body = json!({
            "sessionKey": self.session_key,
            "placeId": self.place_id,
            "action": "register_session",
        });
        let _ = self.client.post(&url).json(&body).send().await?;
        Ok(())
    }
}
