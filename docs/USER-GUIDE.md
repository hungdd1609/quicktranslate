# QuickTranslate User Guide / Hướng Dẫn Sử Dụng (`v0.6.0`)

---

## Part 1 — Hướng Dẫn Nhanh (Tiếng Việt)

### 1. Hai chế độ dịch hoàn toàn độc lập
QuickTranslate tách biệt rõ ràng 2 nhu cầu giao tiếp hàng ngày để không bao giờ bị lẫn ngôn ngữ:

1. **Dịch Chat / Soạn thảo (`Floating Translate Bar` — chiều viết ra):**
   - Dùng cặp **`Chat Input Language`** (ví dụ `Tiếng Việt`) → **`Chat Output Language`** (ví dụ `English`, `Bahasa Indonesia`, `Português`, `日本語`...).
   - **Khi bật `ON` (`ON • Auto-Insert`, phím tắt bật/tắt nhanh `Cmd + ;` / `Ctrl + ;`):**
     - Đặt con trỏ vào bất kỳ ô chat nào (Zalo, Teams, WhatsApp, Telegram, Slack, Gmail...) và gõ luôn bằng tiếng Việt.
     - Hộp dịch nổi tự bật lên sát con trỏ, dịch xem trước theo thời gian thực.
     - Nhấn **`Enter`** để chèn bản dịch thẳng vào ô chat (**không tự gửi tin nhắn**).
     - Nhấn **`Shift + Enter`** để xuống dòng; nhấn **`Esc`** để tạm bỏ qua ô hiện tại.
     - Gõ dấu `Space` ở đầu câu mới sẽ đi thẳng vào ô chat để 2 câu liên tiếp không bị dính liền nhau.
   - **Khi tắt `OFF` (`OFF • Manual Copy`):**
     - Không tự bắt bàn phím hệ thống; mở cửa sổ bằng `Cmd + Option + T` (`Ctrl + Alt + T`), gõ nội dung và nhấn `Enter` (hoặc `Copy`) để chép bản dịch vào Clipboard.

2. **Dịch Đọc khi bôi đen bằng chuột (`Mouse Selection Tooltip` — chiều đọc hiểu):**
   - **Đầu vào:** Luôn tự động nhận diện (`Auto`) bất kỳ ngoại ngữ nào bạn bôi đen.
   - **Đầu ra:** Dịch về **`Reading Language`** riêng của bạn (mặc định `Tiếng Việt`), hoàn toàn độc lập với ngôn ngữ đang dùng để Chat.
   - **Bôi đen 1 từ đơn (`📖 Dictionary`):** Hiện từ gốc, phiên âm IPA, nút nghe phát âm `🔊`, từ loại (`noun`, `verb`, `adjective`...), nghĩa chi tiết, ghi chú **Cách dùng**, và **Ví dụ song ngữ**.
   - **Bôi đen cụm từ / câu / đoạn (`💬 Sentence`):** Hiện rõ ý nghĩa bản dịch của cả câu/đoạn, có nút `Copy` 1 chạm và đổi nhanh ngôn ngữ đọc ngay trên góc phải Tooltip.

### 2. Ngôn ngữ Giao diện (`🌐 UI Language`) & Top 10 Ngôn ngữ Phổ biến (`★ Popular`)
- **Đổi ngôn ngữ giao diện (`0 giây`):** Mở **Settings** → góc dưới cùng thanh bên trái (`🌐 UI Language`) hoặc từ **Menu Bar → `UI Language`**. Mặc định là `English`, hỗ trợ đầy đủ 10 ngôn ngữ (`English`, `Tiếng Việt`, `中文`, `日本語`, `한국어`, `Español`, `Français`, `Português`, `Русский`, `Bahasa Indonesia`) + `Auto (System)`.
- **10 ngôn ngữ cộng đồng phổ biến (`★ Popular`):** Được ghim sẵn trên đầu bảng chọn ngôn ngữ, Menu Bar và danh sách gói Offline để chuyển đổi trong 1 cú nhấp chuột; hơn 100 ngôn ngữ khác luôn sẵn sàng qua ô tìm kiếm.

### 3. Dịch Offline & Tự động dự phòng (`Offline Languages`)
- Vào **`Settings → Offline Languages`** để tải các gói mô hình neural lượng tử hóa (~200 MB/gói, gồm cả Tiếng Việt, Trung, Nhật, Hàn, Tây Ban Nha, Pháp, Bồ Đào Nha, Nga, Indonesia...).
- Khi bật **`Automatic Offline Fallback`**, nếu mất Wi-Fi/mạng, QuickTranslate tự động chuyển sang dịch Offline trên máy (`⚡ Offline Fallback`) cho cả Dịch Chat lẫn Dịch Đọc bôi đen.

### 4. Cấp quyền trên macOS (`Accessibility`)
- Lần đầu mở (hoặc sau khi cài bản cập nhật chưa ký Apple Developer ID), vào **`System Settings → Privacy & Security → Accessibility`** và bật công tắc **QuickTranslate**. Ứng dụng sẽ tự nhận diện quyền ngay trong 1–2 giây mà không cần khởi động lại.

---

## Part 2 — Quick Reference (English)

### 1. Independent Workflows
- **Chat / Typing Translation (`Floating Bar`):** Translates what you type (`Chat Input Language` → `Chat Output Language`) and pastes via `Cmd+V` / `Ctrl+V` on `Enter` while preserving your original clipboard. Toggle `ON / OFF` anytime with `Cmd + ;` (macOS) or `Ctrl + ;` (Windows).
- **Mouse Selection Reading Tooltip:** Highlight any text with your mouse (drag or double-click). Single words render a full **Dictionary Card** (IPA, audio, parts of speech, usage notes, bilingual examples); multi-word selections render a **Sentence Meaning Card**. Always translates `Auto → Reading Language` independently of your Chat languages.

### 2. Local Data & Storage Locations
- **macOS:**
  - Settings & Opt-in History: `~/Library/Application Support/com.quicktranslate.desktop/settings.json` & `history.json`
  - Offline Neural Models: `~/Library/Application Support/com.quicktranslate.desktop/offline_models/`
  - API Keys: macOS Keychain (`com.quicktranslate.desktop`)
- **Windows:**
  - Settings & Opt-in History: `%APPDATA%\com.quicktranslate.desktop\settings.json` & `history.json`
  - Offline Neural Models: `%APPDATA%\com.quicktranslate.desktop\offline_models\`
  - API Keys: Windows Credential Manager (`com.quicktranslate.desktop`)
