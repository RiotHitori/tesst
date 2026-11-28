mod database;
mod roblox;
mod tiktok;
mod username_parser;

use iced::{
    widget::{button, column, container, row, scrollable, text, text_input, Column},
    Alignment, Application, Command, Element, Length, Settings, Theme,
};
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;

pub fn main() -> iced::Result {
    tracing_subscriber::fmt::init();

    TikTokLiveApp::run(Settings {
        window: iced::window::Settings {
            size: iced::Size::new(900.0, 700.0),
            ..Default::default()
        },
        ..Default::default()
    })
}

#[derive(Debug, Clone)]
pub enum Message {
    UsernameChanged(String),
    KeyChanged(String),
    EulerApiKeyChanged(String),
    RobloxPlaceIdChanged(String),
    Connect,
    Disconnect,
    TikTokEvent(String),
    RobloxUpdate(String),
    StatusUpdate(String),
    CopySessionKey,
}

struct TikTokLiveApp {
    tiktok_username: String,
    license_key: String,
    euler_api_key: String,
    roblox_place_id: String,
    session_key: String,
    is_connected: bool,
    status_messages: Vec<String>,
    roblox_client: Option<Arc<Mutex<roblox::RobloxClient>>>,
}

impl Application for TikTokLiveApp {
    type Executor = iced::executor::Default;
    type Message = Message;
    type Theme = Theme;
    type Flags = ();

    fn new(_flags: Self::Flags) -> (Self, Command<Message>) {
        (
            Self {
                tiktok_username: String::new(),
                license_key: String::new(),
                euler_api_key: std::env::var("EULER_API_KEY").unwrap_or_default(),
                roblox_place_id: String::new(),
                session_key: String::new(),
                is_connected: false,
                status_messages: vec![
                    "Ready — EulerStream + live.taphoado.com".to_string(),
                ],
                roblox_client: None,
            },
            Command::none(),
        )
    }

    fn title(&self) -> String {
        String::from("TikTok Live → Roblox Connector")
    }

    fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::UsernameChanged(username) => {
                self.tiktok_username = username;
                Command::none()
            }
            Message::KeyChanged(key) => {
                self.license_key = key;
                Command::none()
            }
            Message::EulerApiKeyChanged(key) => {
                self.euler_api_key = key;
                Command::none()
            }
            Message::RobloxPlaceIdChanged(place_id) => {
                self.roblox_place_id = place_id;
                Command::none()
            }
            Message::Connect => {
                if self.tiktok_username.is_empty()
                    || self.license_key.is_empty()
                    || self.roblox_place_id.is_empty()
                    || self.euler_api_key.is_empty()
                {
                    self.status_messages.push(
                        "⚠️ Can: TikTok user + License + Euler API Key + Place ID".to_string(),
                    );
                    return Command::none();
                }

                self.session_key = Uuid::new_v4().to_string();
                self.is_connected = true;

                let username = self.tiktok_username.clone();
                let key = self.license_key.clone();
                let euler = self.euler_api_key.clone();
                let place_id = self.roblox_place_id.clone();
                let session_key = self.session_key.clone();

                self.status_messages
                    .push(format!("🔑 Session Key: {}", session_key));
                match copy_session_key_to_clipboard(&session_key) {
                    Ok(()) => self.status_messages.push(
                        "✅ Da copy session key — dan vao Roblox (Cmd/Ctrl+V)".to_string(),
                    ),
                    Err(_) => self.status_messages.push(
                        "📋 Bam Copy Session Key hoac boi den key roi Cmd/Ctrl+C".to_string(),
                    ),
                }

                Command::perform(
                    async move {
                        start_connection(username, key, euler, place_id, session_key).await
                    },
                    Message::StatusUpdate,
                )
            }
            Message::Disconnect => {
                self.is_connected = false;
                self.session_key.clear();
                self.status_messages.push("⚫ Disconnected".to_string());
                Command::none()
            }
            Message::CopySessionKey => {
                let key = self.session_key.clone();
                if key.is_empty() {
                    self.status_messages
                        .push("⚠️ Chưa có session key — bấm Connect trước".to_string());
                    return Command::none();
                }
                match copy_session_key_to_clipboard(&key) {
                    Ok(()) => {
                        self.status_messages.push(format!(
                            "✅ Đã copy session key vào clipboard:\n{}",
                            key
                        ));
                    }
                    Err(e) => {
                        self.status_messages.push(format!(
                            "❌ Copy thất bại: {} — hãy bôi đen key và Cmd+C",
                            e
                        ));
                    }
                }
                Command::none()
            }
            Message::TikTokEvent(event) => {
                self.status_messages.push(format!("TikTok: {}", event));
                Command::none()
            }
            Message::RobloxUpdate(update) => {
                self.status_messages.push(format!("Roblox: {}", update));
                Command::none()
            }
            Message::StatusUpdate(status) => {
                self.status_messages.push(status);
                Command::none()
            }
        }
    }

    fn view(&self) -> Element<Message> {
        let title = text("TikTok Live → Roblox")
            .size(28)
            .style(iced::theme::Text::Color(iced::Color::from_rgb(1.0, 0.0, 0.3)));

        let username_input = text_input("TikTok Username", &self.tiktok_username)
            .on_input(Message::UsernameChanged)
            .padding(12)
            .size(16);

        let key_input = text_input("License Key (taphoado)", &self.license_key)
            .on_input(Message::KeyChanged)
            .padding(12)
            .size(16)
            .secure(true);

        let euler_input = text_input("EulerStream API Key", &self.euler_api_key)
            .on_input(Message::EulerApiKeyChanged)
            .padding(12)
            .size(16)
            .secure(true);

        let place_id_input = text_input("Roblox Place / Experience ID", &self.roblox_place_id)
            .on_input(Message::RobloxPlaceIdChanged)
            .padding(12)
            .size(16);

        let connect_button = if self.is_connected {
            button("⚫ Disconnect")
                .on_press(Message::Disconnect)
                .padding(12)
        } else {
            button("🔴 Connect")
                .on_press(Message::Connect)
                .padding(12)
        };

        let status_text = text(if self.is_connected {
            "🟢 LIVE"
        } else {
            "⚫ Offline"
        })
        .size(20);

        // Session key display - BIG and CLEAR
        let session_display = if !self.session_key.is_empty() {
            column![
                text("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━").size(10),
                text("SESSION KEY - COPY VÀO ROBLOX:").size(16).style(iced::theme::Text::Color(iced::Color::from_rgb(1.0, 0.8, 0.0))),
                container(
                    text_input("", &self.session_key)
                        .padding(12)
                        .size(16)
                )
                .padding(8)
                .style(|_theme: &Theme| container::Appearance {
                    background: Some(iced::Background::Color(iced::Color::from_rgb(0.1, 0.1, 0.15))),
                    border: iced::Border {
                        color: iced::Color::from_rgb(0.0, 1.0, 0.5),
                        width: 2.0,
                        radius: 5.0.into(),
                    },
                    ..Default::default()
                }),
                button("📋 Copy Session Key")
                    .on_press(Message::CopySessionKey)
                    .padding(10),
                text("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━").size(10),
            ]
            .spacing(10)
            .align_items(Alignment::Center)
        } else {
            column![]
        };

        let messages: Element<_> = self
            .status_messages
            .iter()
            .rev()
            .take(10)
            .fold(Column::new().spacing(3), |column, msg| {
                column.push(text(msg).size(13))
            })
            .into();

        let content = column![
            title,
            username_input,
            key_input,
            euler_input,
            place_id_input,
            row![connect_button, status_text].spacing(20).align_items(Alignment::Center),
            session_display,
            text("Log:").size(14),
            scrollable(messages).height(Length::Fill)
        ]
        .spacing(15)
        .padding(25)
        .max_width(700);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x()
            .into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}

fn copy_session_key_to_clipboard(text: &str) -> Result<(), String> {
    // 1) arboard (cross-platform)
    if let Ok(mut clipboard) = arboard::Clipboard::new() {
        if clipboard.set_text(text.to_string()).is_ok() {
            return Ok(());
        }
    }

    // 2) OS clipboard CLI fallback
    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = Command::new("pbcopy")
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(stdin) = child.stdin.as_mut() {
            stdin
                .write_all(text.as_bytes())
                .map_err(|e| e.to_string())?;
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        if status.success() {
            return Ok(());
        }
        return Err(format!("pbcopy exit {}", status));
    }

    #[cfg(target_os = "windows")]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = Command::new("cmd")
            .args(["/C", "clip"])
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(stdin) = child.stdin.as_mut() {
            stdin
                .write_all(text.as_bytes())
                .map_err(|e| e.to_string())?;
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        if status.success() {
            return Ok(());
        }
        return Err(format!("clip exit {}", status));
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    Err("Clipboard khong kha dung tren he thong nay".to_string())
}

async fn start_connection(
    username: String,
    key: String,
    euler_api_key: String,
    place_id: String,
    session_key: String,
) -> String {
    match validate_key_and_start(&username, &key, &euler_api_key, &place_id, &session_key).await
    {
        Ok(_) => format!(
            "✅ Connected EulerStream @{} · Place {}",
            username, place_id
        ),
        Err(e) => format!("❌ Connection error: {}", e),
    }
}

async fn validate_key_and_start(
    username: &str,
    key: &str,
    euler_api_key: &str,
    place_id: &str,
    session_key: &str,
) -> Result<(), anyhow::Error> {
    let db = database::Database::new().await?;
    let key_data = db.validate_license_key(key).await?;

    tracing::info!("✅ License key validated: {}", key_data.key_code);
    tracing::info!("🔑 Session Key: {}", session_key);
    tracing::info!("🎮 Roblox Place ID: {}", place_id);

    let mut tiktok_client = tiktok::TikTokClient::new(username, euler_api_key)?;
    tiktok_client.connect().await?;

    let mut roblox_client = roblox::RobloxClient::new().await?;
    roblox_client.set_session(session_key.to_string(), place_id.to_string());
    roblox_client.ensure_registered().await?;

    run_event_loop(tiktok_client, roblox_client).await?;

    Ok(())
}

async fn queue_show(
    roblox: &roblox::RobloxClient,
    roblox_username: &str,
    tiktok_user: &str,
    tiktok_nick: &str,
    diamonds: u32,
    is_donor: bool,
    gift_name: Option<String>,
) -> Result<(), anyhow::Error> {
    let user_id = match roblox.get_user_by_username(roblox_username).await {
        Ok(u) => Some(u.id),
        Err(e) => {
            tracing::warn!("Resolve {}: {} — queue by name anyway", roblox_username, e);
            None
        }
    };

    roblox
        .enqueue_character(roblox::QueueCharacter {
            username: roblox_username.to_string(),
            user_id,
            tiktok_username: tiktok_user.to_string(),
            tiktok_nickname: tiktok_nick.to_string(),
            diamonds,
            is_donor,
            gift_name,
        })
        .await?;
    Ok(())
}

async fn run_event_loop(
    mut tiktok: tiktok::TikTokClient,
    roblox: roblox::RobloxClient,
) -> Result<(), anyhow::Error> {
    let tiktok_handle = tiktok.username().to_string();
    // Avoid spam: same Roblox name only once unless they donate
    let mut seen_comments: std::collections::HashSet<String> = std::collections::HashSet::new();

    loop {
        match tiktok.next_event().await {
            Ok(Some(event)) => {
                match event {
                    tiktok::TikTokEvent::Connected => {
                        tracing::info!("🔴 TikTok live connected");
                    }
                    tiktok::TikTokEvent::Comment {
                        user,
                        nickname,
                        message,
                    } => {
                        if let Some(rb_user) = username_parser::extract_roblox_username(&message) {
                            let key = rb_user.to_lowercase();
                            if seen_comments.insert(key) {
                                if let Err(e) = queue_show(
                                    &roblox,
                                    &rb_user,
                                    &user,
                                    &nickname,
                                    0,
                                    false,
                                    None,
                                )
                                .await
                                {
                                    tracing::warn!("queue comment failed: {}", e);
                                } else {
                                    tracing::info!("Queued {} from comment by @{}", rb_user, user);
                                }
                            }
                        }
                    }
                    tiktok::TikTokEvent::Gift {
                        user,
                        nickname,
                        gift_name,
                        diamonds,
                        count,
                    } => {
                        tracing::info!(
                            "💎 Gift {}x{} ({}💎) from @{}",
                            gift_name,
                            count,
                            diamonds,
                            user
                        );
                        // Donate ưu tiên: dùng TikTok uniqueId làm hint; nếu comment trước đó
                        // đã có roblox name thì vẫn queue donor entry theo nickname/user.
                        let rb_guess = username_parser::extract_roblox_username(&nickname)
                            .or_else(|| username_parser::extract_roblox_username(&user))
                            .unwrap_or_else(|| user.clone());

                        if let Err(e) = queue_show(
                            &roblox,
                            &rb_guess,
                            &user,
                            &nickname,
                            diamonds.saturating_mul(count.max(1)),
                            true,
                            Some(gift_name),
                        )
                        .await
                        {
                            tracing::warn!("queue gift failed: {}", e);
                        }
                    }
                    tiktok::TikTokEvent::Error { message } => {
                        tracing::error!("Bridge/TikTok: {}", message);
                    }
                    tiktok::TikTokEvent::Disconnected => {
                        tracing::warn!("TikTok disconnected");
                        break;
                    }
                    tiktok::TikTokEvent::Like { .. }
                    | tiktok::TikTokEvent::Follow { .. }
                    | tiktok::TikTokEvent::Share { .. }
                    | tiktok::TikTokEvent::ViewerCount { .. } => {}
                }
            }
            Ok(None) => break,
            Err(e) => {
                tracing::error!("TikTok event error: {} (tiktok=@{})", e, tiktok_handle);
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            }
        }
    }

    Ok(())
}
