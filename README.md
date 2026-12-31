# Viryune Studio

**繁體中文** · [English](#english)

**在 Discord 分享一個視窗，就同時送出遊戲畫面、透明的 VTube Studio 角色和遊戲聲音。**

Viryune 是 Windows 上的免費開源工具，為 Discord 直播設計，不需要 OBS，多數情況也不需要另外安裝虛擬音訊軟體。

![Viryune Studio 控制面板](docs/images/studio.png)

> **免費開源測試版，徵求測試者！** 有 USB 音效卡、螢幕喇叭，或使用 Warudo 嗎？[花幾分鐘幫忙測相容性](#徵求測試者)，不需要會寫程式。

## 功能

- **角色疊在遊戲上：** 透過 Spout2 接收 VTube Studio 的透明角色，直接拖曳調整位置，用滾輪縮放。
- **只分享遊戲聲音：** 不會混入 YouTube 或好友的語音，麥克風仍由 Discord 處理。
- **多數情況不用虛擬音訊軟體：** 自動利用電腦上閒置的音訊輸出，並在輸出期間將它靜音。
- **最高 1440p／60 FPS：** 使用 DirectX 11 在顯示卡上合成。
- **自動跟隨遊戲：** 從大廳進入對局時自動切換，遊戲重開後接回來，輸出視窗不會關閉。
- **每個遊戲各自記住設定：** 角色位置、音訊、解析度與幀率。
- **中英文介面：** 預設跟隨 Windows 語言，可隨時切換。
- **遊戲中也能控制：** 系統匣與可自訂的全域快捷鍵。

## 下載

到 [Releases](../../releases) 下載 `x64-setup.exe` 並執行，不需要系統管理員權限。

| 需要 | 說明 |
|---|---|
| Windows 11（64 位元） | 不支援 Windows 10 |
| Discord 桌面版 | 網頁版未測試 |
| VTube Studio | 只在要顯示角色時需要 |
| 一個閒置的音訊輸出 | 主機板音效或螢幕音訊都可以。沒有的話可用 Voicemeeter，見[使用手冊](docs/使用手冊.md) |

安裝檔**尚未數位簽章**，Windows 可能顯示「已保護您的電腦」。請先核對發行頁面上的 SHA-256，相同再選「其他資訊 → 仍要執行」。

## 徵求測試者

目前只在 VTube Studio 和 Realtek 內建音效上實測過。以下組合**應該可以用，但還沒有人確認**，成功或失敗的結果都很有幫助：

| 你有 | 怎麼測 |
|---|---|
| **USB 音效卡、USB 耳機或 DAC** | 在「遊戲音訊」手動選它，並確認它不是你正在聽聲音的裝置 |
| **螢幕音訊（HDMI／DP）** | 在「遊戲音訊」選螢幕的音訊裝置，或「自動（建議）」 |
| **Warudo** | 在 Warudo 的攝影機設定開啟透明背景與 Spout 輸出，再到 Viryune 的「角色來源」選擇它 |

照[快速開始](#快速開始)分享到 Discord，請朋友或用另一個帳號確認：聽得到遊戲聲、角色背景透明、你選的裝置沒有發出聲音。

**[回報測試結果](../../issues/new?template=compatibility.md)**（需要 GitHub 帳號）

測試前請知道：

- 輸出期間，選中的實體音訊裝置會被靜音，停止後還原。如果沒有還原，重新開啟 Viryune 就會處理。
- 安裝檔還沒有數位簽章，所以 Windows 會跳出警告。原始碼全部公開，你可以核對 SHA-256，也可以[自行建置](CONTRIBUTING.md)。
- 請先用小群組或測試伺服器試，不要第一次就用在正式直播。

## 快速開始

1. 在 VTube Studio 開啟 Spout2 輸出與透明背景。
2. 開啟遊戲，在 Viryune 按「更新來源」並選擇遊戲視窗。
3. 「遊戲音訊」使用「自動（建議）」，按「開始輸出」。
4. 在 Discord 分享「Viryune Output」這個**視窗**，並開啟音訊。不要分享整個螢幕。

第一次直播前，請用另一個帳號確認觀眾看得到畫面、聽得到遊戲聲。

| 功能 | 預設快捷鍵 |
|---|---|
| 開始／停止輸出 | Ctrl+Alt+F9 |
| 直播靜音 | Ctrl+Alt+F10 |
| 顯示／隱藏角色 | Ctrl+Alt+F11 |

完整說明與疑難排解見[使用手冊](docs/使用手冊.md)。

## 已知限制

- 免驅動音訊只在 Realtek 內建音效上實測過，螢幕音訊、USB 裝置與 Warudo [徵求測試中](#徵求測試者)。
- 輸出期間，用來轉送的音訊裝置會被靜音，無法用它聽聲音，停止後會還原。
- 聲音能送到觀眾端，取決於 Discord 目前擷取視窗音訊的方式，Discord 更新後可能改變。
- 尚未完成長時間連續輸出測試。

## 隱私

設定只存在你的電腦上（`%LOCALAPPDATA%\Viryune`）。Viryune 不會錄影、錄音或上傳資料，畫面和聲音只透過你在 Discord 的分享送出。

## 參與開發

畫面合成與音訊以 Rust 撰寫，介面使用 Vue 3 與 Tauri 2。

[參與開發](CONTRIBUTING.md) · [開發路線圖](ROADMAP.md) · [更新紀錄](CHANGELOG.md) · [開發紀錄](docs/開發紀錄.md) · [免驅動音訊的實驗](experiments/muted-share/README.md)

## 授權

[MIT](LICENSE)。使用的第三方元件及其授權隨安裝檔附上。

Viryune 是獨立專案，與 Discord、VTube Studio、Warudo、VB-Audio 沒有從屬或合作關係。

---

## English

**Share one window on Discord with your game, a transparent VTuber avatar, and game audio together.**

Viryune is a free, open source Windows 11 app for VTubers who stream on Discord. It takes a transparent avatar from VTube Studio over Spout2, places it on top of your game, and sends only the game's audio. No OBS is needed, and most PCs need no virtual audio cable.

- Drag to move the avatar, scroll to resize it
- Up to 1440p at 60 FPS, composited on the GPU
- Follows a launcher into its game, and waits when the game closes
- Settings remembered for each game
- System tray and global hotkeys

From 1.0.0-rc.3, the app is available in English and Traditional Chinese. It follows your Windows language, and you can switch at the top of the panel. See the [English manual](docs/manual.en.md).

### Quick start

1. Download the `x64-setup.exe` from [Releases](../../releases).
2. In VTube Studio, turn on Spout2 output and a transparent background.
3. Start your game. In Viryune, press "Refresh sources", then choose the game under "Game window".
4. Keep "Game audio" on "Automatic (recommended)" and press "Start output".
5. In Discord, share the **window** named "Viryune Output" with sound on. Do not share your whole screen.

### Testers wanted

This is a beta, tested so far only with VTube Studio and Realtek onboard audio. If you have a **USB audio device**, **monitor audio (HDMI/DP)**, or use **Warudo**, please try it and [report your result](../../issues/new?template=compatibility.md). Success reports help too, and English is welcome.

- While output is running, Viryune mutes the audio device it uses and restores it when you stop. Pick a device you are not listening on. USB devices must be selected by hand.
- The installer is not code signed yet, so Windows SmartScreen may show a warning. Compare the SHA-256 on the release page first, or [build it yourself](CONTRIBUTING.md).

Licensed under [MIT](LICENSE). Not affiliated with Discord, VTube Studio, Warudo or VB-Audio.
