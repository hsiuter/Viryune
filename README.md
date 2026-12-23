# Viryune Studio

[使用手冊](docs/使用手冊.md) · [更新紀錄](CHANGELOG.md) · [開發路線圖](ROADMAP.md) · [參與開發](CONTRIBUTING.md)

Viryune 是為 Windows Discord 直播設計的免費開源軟體專案。目標是用同一個視窗分享遊戲畫面、透明角色和遊戲聲音。採用 [MIT 授權](LICENSE)。

## v1.0 安裝版（測試中）

`npm run installer` 會產生 `src-tauri/target/release/bundle/nsis` 下的安裝檔，內含使用手冊、授權與第三方元件聲明。安裝在目前使用者底下，不需要系統管理員權限，需要 Windows 11。

安裝檔尚未簽章，Windows 會顯示警告。更新或移除前，安裝程式會先請執行中的 Viryune 正常關閉，還原裝置靜音。

## v0.9.0 系統匣與全域快捷鍵

適用 Tauri 桌面版 `src-tauri\target\release\viryune-studio.exe`。單檔版沒有這些功能。

- 第一次按視窗 ✕ 時會詢問要縮到系統匣或結束程式，之後記住選擇。
- 系統匣圖示在輸出時顯示紅點。左鍵開啟面板，右鍵可開始／停止輸出、直播靜音、結束程式。
- 全域快捷鍵預設為 Ctrl+Alt+F9（開始／停止）、Ctrl+Alt+F10（直播靜音）、Ctrl+Alt+F11（顯示／隱藏角色），可在面板的「快捷鍵」更改或清除。被其他程式佔用時會標示。輸出視窗內的 A、H、M 等按鍵不變。
- 重複啟動會叫出已在執行的面板。結束程式會停止輸出、還原裝置靜音並釋放快捷鍵。
- 設定存於 `%LOCALAPPDATA%\Viryune\settings.toml`。

## v0.8.5 免驅動音訊轉送

「遊戲音訊」新增「自動（建議）」，會使用閒置的主機板音效或螢幕音訊，不需要 Voicemeeter 或驅動。

- 轉送到**實體裝置**時，輸出期間會將該裝置整個靜音，停止後還原。Discord 在裝置靜音之前取得聲音，因此觀眾仍聽得到。
- **虛擬裝置**（如 Voicemeeter、VB-CABLE）不會被靜音，行為與先前相同。
- 直播中若靜音被取消，或該裝置變成系統預設輸出，會立即停止轉送且不自動重試。
- 靜音前會在 `%LOCALAPPDATA%\Viryune\muted` 留下紀錄。程式異常結束後，下次啟動會據此還原。
- 新遊戲在找得到合適裝置時預設為「自動」，否則關閉音訊。既有設定檔不變。

原理與實測見[實驗紀錄](experiments/muted-share/README.md)。

## v0.8.4 Viryune Audio 驅動原型

已完成 x64 建置和靜態檢查，詳見[驅動紀錄](driver/README.md)。已產生隔離 VM 專用的測試簽章套件，尚未驗證載入，不會隨桌面版安裝。直播請繼續使用原有虛擬通道。

## v0.8.2 Viryune Audio 實驗室

啟動 `src-tauri\target\release\viryune-studio.exe`，停止輸出時展開面板底部的「Viryune Audio 實驗室」。未安裝測試驅動時會顯示「未偵測到專用裝置」，可照常使用 Voicemeeter In 5。

只有帶實驗標記的裝置才會出現在此區。可查看 Windows 混音格式、48 kHz 雙聲道 PCM16 共用模式格式查詢及目前是否閒置。「測試此裝置」需再次確認才會播放，既有遊戲設定不變。通過後如需切換，請在「遊戲音訊」選取該裝置。開發進度和限制見[建置與驗證紀錄](driver/README.md)。

## v0.8.1 Viryune Audio 測試版

修正聲道測試在音訊區塊交界處的誤判。結果會列出時窗外訊號數和未通過的原因。

執行 `src-tauri\target\release\viryune-studio.exe`。輸出停止時選擇遊戲及已確認閒置、未回送的獨立音訊裝置，按「測試聲道」再確認播放。左右聲道回讀通過後，仍須在 Discord 測試實際收音。這版沿用現有通道，沒有安裝新驅動。詳見[實驗紀錄](driver/README.md)。

## v0.7 桌面控制面板

| 版本 | 啟動方式 | 關閉行為 |
| --- | --- | --- |
| 單檔版（已建置） | 執行 `native\target\release\viryune-studio.exe`。優先嘗試 Edge 獨立視窗，加上 `--browser` 可改用預設瀏覽器 | 關閉面板仍會輸出，結束時請先停止輸出並按「結束程式」 |
| Tauri 2（已建置） | 直接執行 `src-tauri\target\release\viryune-studio.exe` | 縮到系統匣繼續輸出，或停止輸出並結束，由使用者選擇（v0.9 起） |

兩版共用遊戲設定檔，請一次執行一版。Tauri 建置指令 `npm run desktop:build` 依序執行 Vite 及 Cargo，啟用 custom-protocol 嵌入本機前端，開發環境需 Node.js、Rust MSVC、Windows SDK 與 WebView2。無需全域安裝 Tauri CLI。首次建置需能下載未快取的相依套件。

- 右上角每約 1.5 秒更新 Viryune 主程序的 CPU 和 RAM。CPU 按可用邏輯核心數換算，第二次取樣後顯示。RAM 為程序工作集，不含遊戲、瀏覽器及 WebView 子程序。
- 角色來源中斷時，面板顯示等待中的 Spout2 名稱。恢復同名發送端後會自動重試。音訊區分開顯示僅監看、轉送中、靜音及異常狀態。若裝置無法恢復，停止輸出並更新來源後重新選擇。
- 在 Discord 僅分享 Viryune Output，開啟音訊。控制面板、診斷資訊和終端機應留在分享畫面之外。
- 圖示來源為 `src/viryune.svg`，執行 `node icon.mjs` 重建多尺寸 ICO。

## v0.6 畫質與幀率

執行 `native\target\release\viryune-studio.exe`，選好遊戲後，從面板上方選擇解析度（720p、1080p、1440p）和目標幀率（30、60 FPS）。建議先試 1080p／60。需要更改時先停止輸出，再重新開始並確認 Discord 仍在分享 Viryune Output。

- 各遊戲獨立記住選擇。新遊戲和 v0.5 舊設定預設 720p／30。角色位置與大小按畫面比例換算，遊戲等比例置中，空白區域補黑。
- 「本機輸出」每秒統計一次成功提交的畫面，包含重複幀。遊戲停止更新時這個數字仍可能正常，請另看遊戲動作與 Discord 接收端。若持續低於目標或略過封包增加，先降低解析度，必要時改 30 FPS。
- 1440p 的內容區為 2560 × 1440，另有標題列及邊框，在同解析度螢幕上可能超出桌面。要完整看到視窗可改 1080p。
- 命令列版範例為 `native\target\release\viryune-live.exe --height=1080 --fps=60`。

## v0.5 遊戲設定檔

1. 開啟 Viryune Studio，選擇遊戲視窗、Spout2 發送端和音訊模式。新遊戲預設關閉音訊。要分享遊戲聲音，請指定獨立且未回送的裝置。
2. 開始輸出後，拖曳或縮放角色、調整方向與音量。面板和輸出視窗的快捷鍵共用同一份設定。正常停止輸出時會寫入最後一次調整，結束時請使用面板的「結束程式」。
3. 重開程式時，若只找到一個符合上次執行檔路徑的視窗，面板會自動選取。遊戲稍後才啟動時，按「更新來源」。遇到多個視窗請手動選擇。程式不會自行開始擷取或分享至 Discord。
4. 切換遊戲前按「停止輸出」，再選擇另一個遊戲。按「重設此遊戲」可單獨清除目前的設定。「角色位置」旁的「重設」只調整角色。僅預覽角色時使用獨立的預覽設定。

設定儲存在 `%LOCALAPPDATA%\Viryune\profiles.toml`，包含遊戲執行檔路徑、裝置識別碼、Spout2 名稱、相對座標、縮放、翻轉、顯示狀態、音量與靜音狀態。若無法取得遊戲路徑，該視窗只適用於當次操作。相同執行檔的多個視窗共用一份設定。回報問題時請勿直接上傳個人設定檔或控制連結。

調整停止約 350 毫秒後，背景執行緒會寫入暫存檔再替換原檔。損毀檔案會先備份為 `profiles.invalid-*.toml`。若備份失敗或遇到較新版本，程式保留原檔並停用本次寫入。v0.4 未建立原生遊戲設定檔，升級後首次使用需重新選擇來源。

若音訊輸出裝置在直播中斷線，程式會保留畫面並每隔約 3 秒重試同一個裝置。若裝置變成預設輸出、使用中或無法確認路由，程式會暫停轉送。必要時停止輸出、更新來源並重新確認，避免回音。

## 控制面板

執行 `native\target\release\viryune-studio.exe`。這個單檔版本內含 Vue 面板，啟動後優先嘗試 Edge 獨立視窗，無法啟動時改用預設瀏覽器，僅監聽本機 127.0.0.1。終端機內含當次控制連結，請勿公開。命令列版 viryune-live.exe 可獨立使用，切換前請先停止舊輸出。

1. 選遊戲視窗，確認角色來源為 VTubeStudioSpout。也可先選「僅預覽角色」。
2. 預設關閉遊戲聲音。要沿用已驗證的音訊設定，選 Voicemeeter In 5 並確認混音器未送回耳機或麥克風。
3. 按「開始輸出」，在 Discord 分享 Viryune Output。面板格線用來定位角色，實際合成畫面位於獨立輸出視窗。
4. 可按「停止輸出」切換來源。關閉單檔版面板會保留輸出，從終端機連結可重開控制面板。要關閉本機服務，先停止輸出後按「結束程式」，或關閉終端機。

執行 `npm run studio:build` 重建單檔版本。執行 `node tests/studio-smoke.mjs` 在允許本機連線的桌面測試瀏覽器通道。Tauri 2 入口使用相同的 Vue 面板與 Rust 控制指令，另以 `npm run tauri dev` 啟動。Tauri 入口不啟用本機 HTTP 服務。兩種入口都讓 Rust 負責 GPU 合成及 WASAPI 音訊，面板只收發設定與狀態。

目前未附帶音訊驅動。若開發自有虛擬音訊裝置，第一步可按 [Microsoft SysVAD](https://learn.microsoft.com/en-us/windows-hardware/drivers/samples/audio-driver-samples) 做單一播放端點，驗證程序回讀及 Discord 觀眾端收音後，再評估[驅動簽章](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/driver-signing)與散布。

Windows 用的 Discord 畫面合成原型。Vue 3 和 WebGL 負責合成。Rust 原生模組提供 Spout2 DX11 讀取及 WASAPI 程序音訊，桌面介面使用 Tauri 2。

## GPU 獨立輸出視窗

直接執行 `native\target\release\viryune-live.exe`，不需要 Node、Tauri 或 OBS。舊的 vskin-output.exe 只有畫面。

1. 開啟遊戲及 VTube Studio。開啟 Spout2，選透明黑色背景，讓兩者使用同一張顯示卡。
2. 第一個提示輸入遊戲左側的視窗編號，R 更新，0 只看角色。第二個提示按 Enter 使用 VTubeStudioSpout，或輸入 0 只看遊戲。
3. 點擊 Viryune Output，在視窗內拖曳調整角色位置，滾輪縮放。M 水平翻轉，F 垂直翻轉，H 顯示或隱藏，R 重設，Esc 結束。
4. 確認畫面後在 Discord 分享 Viryune Output。請保持來源和輸出視窗未最小化。只分享輸出視窗，終端機會顯示其他視窗標題。

選完遊戲和 Spout 後，音訊來源跟隨遊戲視窗 PID。輸入裝置編號才會轉送，直接 Enter 只看遊戲音量，0 完全關閉。請挑選獨立且未送回耳機、喇叭和 Discord 麥克風的虛擬通道。工具排除已識別的預設與使用中裝置。若裝置狀態無法檢查，僅在已自行確認閒置且沒有回送時輸入 YES。程式不修改 Windows 或混音器設定。若發生回音，聚焦輸出視窗後按 A 靜音或 Esc 結束。用 + / - 每次調整 5%，初始 80%。

終端機分別顯示遊戲輸入峰值、寫入音量、Windows 對本工具程序的音訊回讀，以及累計略過的封包。選擇 Discord 的應用程式分享並開啟音訊。讓觀眾確認遊戲有聲音，按 A 應只讓直播遊戲聲靜音，本機遊戲繼續播放，麥克風保持獨立。程式回讀只能驗證本機，無法表示 Discord 已收到聲音。

本版透過 Windows Graphics Capture 擷取指定視窗，用 D3D11 和 Direct2D 合成預乘 Alpha，預設輸出 1280 × 720，目標 30 FPS。若權限遭拒，不會自動擷取整個桌面。可使用 `native\target\release\viryune-live.exe --self-test` 測試程式自己建立的視窗。重建指令為 `cargo build --release --manifest-path native/Cargo.toml --bin viryune-live`。

## 獨立測試工具

執行 `native\target\release\viryune-check.exe`。測試工具不會修改 Windows 預設音訊設定或啟動 Discord 直播。

1. 選 1 測試透明度。在 VTube Studio 啟用 Spout2 輸出與透明背景，選擇發送端編號或手動輸入名稱。角色周圍留出空白，觀察透明像素比例是否大於零。若完全透明，請先確認模型在畫面內。
2. 選 2 測試音訊。輸入遊戲視窗對應的 PID，按 Enter 只看輸入音量。讓遊戲發聲，再讓遊戲靜音並播放其他程式的聲音，確認音量表只跟著遊戲變動。遊戲若另開音訊程序，可能需改選來源。
3. 要測試轉送，重新選 2 並指定另一個輸出裝置，例如未送回耳機的虛擬端點。測試工具以 80% 音量轉送，按 Enter 結束。請勿選與遊戲相同的耳機或會回送的混音通道。

桌面版中選「重新整理」後可選 Spout2 發送端，接收時自動略過綠幕去背。若方向顛倒可開啟上下翻轉，若髮絲邊緣過暗可試預乘 Alpha。變更發送端解析度後請重新連線。音訊程序和遊戲視窗需分別指定，轉送預設關閉。

## 瀏覽器預覽（僅視窗擷取和綠幕）

1. 在 VTube Studio 把背景改為純綠，隱藏 UI。建議縮窄視窗，讓角色填滿畫面。
2. 用 Edge 或 Chrome 在獨立視窗開啟 dist/preview.html。如果瀏覽器限制本機檔案擷取，執行 npm run dev 再開啟 http://127.0.0.1:1420 。
3. 分別選遊戲視窗和 VTube Studio 視窗。避免選到預覽本身。先測試視窗化或無邊框遊戲。
4. 拖曳角色圖層，調整大小和綠色門檻。提高門檻會保留更多綠色。設定存在當前瀏覽器或 WebView 的 localStorage，重新啟動需重新授權擷取。
5. 進入純畫面模式，手動在 Discord 分享這個視窗。保持視窗開啟。停止 Discord 分享後再按 Esc 或雙擊返回，以免控制介面出現在直播中。
6. 按「停止擷取」釋放兩個來源。這個按鈕無法停止 Discord 分享。

## 開發

安裝 Node.js、Rust MSVC、Visual Studio C++ Build Tools、WebView2。首次完整建置需要能存取 npm 與 crates.io。

```powershell
npm install
npm test
npm run preview:build
npm run tauri dev
```

使用 npm run tauri build -- --no-bundle 建置桌面執行檔。前端可用 npm run dev 獨立開發。

## Tauri / WebGL 版本驗證範圍

- 原生測試與建置可獨立執行 `cargo test --manifest-path native/Cargo.toml` 和 `cargo build --release --manifest-path native/Cargo.toml`。硬體測試需 Windows、D3D11 及程序回送音訊支援。
- 1280 × 720 畫布，目標 30 FPS。遊戲視窗使用 getDisplayMedia。Spout2 使用同顯示卡的傳統 DX11 共享控制代碼，支援 8 位元 RGBA/BGRA，未支援 keyed mutex。紋理會讀回 CPU 再通過 IPC 上傳 WebGL，建議先以 720p 測試。
- 音訊擷取指定 PID 與其子程序，使用 48 kHz 雙聲道 16-bit PCM。輸入音量表在轉送音量調整之前取樣。無麥克風輸入。轉送至其他裝置不代表 Discord 一定會收到該音訊。
- 原生測試使用自建共享紋理與本程序的靜音擷取。待完整桌面建置後，需實測 VTube Studio、WebView2、遊戲音訊隔離、Discord 觀眾端與效能。
