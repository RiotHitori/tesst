use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum DatabaseError {
    #[error("{0}")]
    Message(String),
    #[error("License key not found or invalid")]
    InvalidLicenseKey,
    #[error("License key expired")]
    ExpiredLicenseKey,
    #[error("HTTP error: {0}")]
    Http(String),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct KeyInventory {
    pub id: String,
    pub game_id: String,
    pub package_type: String,
    pub key_code: String,
    pub status: String,
    pub sold_at: Option<String>,
    pub expires_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LicenseApiResponse {
    ok: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    code: Option<String>,
    #[serde(rename = "keyCode")]
    key_code: Option<String>,
    #[serde(rename = "packageType")]
    package_type: Option<String>,
    #[serde(rename = "expiresAt")]
    expires_at: Option<String>,
    game: Option<LicenseGame>,
}

#[derive(Debug, Deserialize)]
struct LicenseGame {
    id: Option<String>,
    name: Option<String>,
}

/// License check qua HTTPS API (không nối MySQL trực tiếp — tránh timeout port 3306).
pub struct Database {
    api_base: String,
    client: reqwest::Client,
}

impl Database {
    pub async fn new() -> Result<Self, DatabaseError> {
        let api_base = std::env::var("LICENSE_API_URL")
            .or_else(|_| std::env::var("ROBLOX_BRIDGE_URL"))
            .unwrap_or_else(|_| "https://live.taphoado.com/api".to_string())
            .trim_end_matches('/')
            .to_string();

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .map_err(|e| DatabaseError::Http(e.to_string()))?;

        Ok(Self { api_base, client })
    }

    pub async fn validate_license_key(&self, key: &str) -> Result<KeyInventory, DatabaseError> {
        let url = format!("{}/license/verify", self.api_base);
        let body = serde_json::json!({ "key": key.trim() });

        let resp = self
            .client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| {
                DatabaseError::Http(format!(
                    "Không gọi được {} — kiểm tra mạng / API: {}",
                    url, e
                ))
            })?;

        let status = resp.status();
        let data: LicenseApiResponse = resp.json().await.map_err(|e| {
            DatabaseError::Http(format!("License API JSON lỗi (HTTP {}): {}", status, e))
        })?;

        if !data.ok {
            let code = data.code.unwrap_or_default();
            match code.as_str() {
                "EXPIRED" => return Err(DatabaseError::ExpiredLicenseKey),
                "NOT_FOUND" | "INVALID" | "NOT_SOLD" => {
                    return Err(DatabaseError::InvalidLicenseKey)
                }
                _ => {
                    return Err(DatabaseError::Message(
                        data.error
                            .unwrap_or_else(|| "License không hợp lệ".to_string()),
                    ))
                }
            }
        }

        let key_code = data
            .key_code
            .unwrap_or_else(|| key.trim().to_uppercase());
        let package_type = data.package_type.unwrap_or_else(|| "day".to_string());
        let game_id = data
            .game
            .as_ref()
            .and_then(|g| g.id.clone())
            .unwrap_or_default();

        Ok(KeyInventory {
            id: key_code.clone(),
            game_id,
            package_type,
            key_code,
            status: "sold".to_string(),
            sold_at: None,
            expires_at: data.expires_at,
        })
    }
}
