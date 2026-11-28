# TikTok Live → Roblox Connector

Desktop app (macOS + Windows) kết nối TikTok LIVE qua **EulerStream**, đẩy avatar vào game Roblox qua `https://live.taphoado.com/api`.

## Cách dùng

1. Lấy **Euler API Key** tại [eulerstream.com](https://www.eulerstream.com)
2. Mua/nhận **License Key** trên [live.taphoado.com](https://live.taphoado.com)
3. Mở app → điền:
   - TikTok username (đang LIVE)
   - License Key
   - EulerStream API Key
   - Roblox Place / Experience ID (vd. `137684466827594`)
4. **Connect** → session key tự copy → dán vào game Roblox

## Chạy local (dev)

```bash
export EULER_API_KEY=your_key
./start.sh
```

## Build GitHub Actions

Push tag `v1.0.0` hoặc chạy workflow **Build macOS + Windows** → tải artifact:
- `tiktok-live-gui-macos-arm64`
- `tiktok-live-gui-macos-x64`
- `tiktok-live-gui-windows-x64.exe`

## Stack

- TikTok: `wss://ws.eulerstream.com`
- License + Roblox queue: `https://live.taphoado.com/api`
- GUI: iced (Rust)
