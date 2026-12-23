# Viryune Audio 可行性紀錄

2026-12-24，驅動原型 v0.8.4.0、桌面版 v0.8.2。**保留現有 WASAPI 轉送。自有驅動只進入隔離實驗，暫緩隨程式發行。** 目前沒有安裝驅動、修改系統預設裝置或附帶第三方混音器。

目標是新增一個只接收播放資料的 Viryune Audio 裝置。遊戲繼續在原耳機播放，Viryune 擷取指定程序樹並將複本寫入虛擬裝置，Discord 分享 Viryune Output 和它的程序音訊。無需虛擬麥克風。所有路徑均須獨立驗證觀眾實際收音。

## 選項與成本

| 方案 | 相容性證據 | 延遲及維護 |
|---|---|---|
| 既有獨立虛擬通道 | 使用者已在過往版本驗證 Voicemeeter In 5 及 Discord，v0.8 新增測試尚待實機驗收 | 現有轉送預填約 20 ms，緩衝請求 80 ms，均非實測端到端延遲。依賴外部路由設定。 |
| 靜音專用播放工作階段 | 本機測試無法辨識測試音，暫不採用 | 無需驅動，因無可辨認訊號，無法計算延遲。 |
| SysVAD 單一播放端點 | 須驗證 WaveRT 時鐘、程序回讀、Discord 及預設裝置變動 | 目標沿用相同轉送緩衝，尚無延遲數據。需維護 WDK、驅動套件、簽章、升級、卸載與 Windows 版本測試。 |
| 純記憶體環形緩衝區 | 可在程式內測試 PCM，不會自行出現 Windows 播放端點 | 不足以證明 Discord 能聽到，暫不作為獨立路徑。 |

### 實測與重現

- 以獨立 GUID 和 NOPERSIST 建立測試播放工作階段，透過 ISimpleAudioVolume 靜音後才寫入。48 kHz、雙聲道 PCM16，1 kHz，振幅 128。三段靜默與兩段訊號交替，程序回讀峰值依序為 1、1、1、1、1。這是單機負結果，未對同一裝置做有聲對照，不能推論所有 Windows 版本或 Discord 的行為。
- 重現指令為 `cargo test --manifest-path native/Cargo.toml --release --lib muted_probe -- --ignored --nocapture`。此為量測，測試執行成功僅表示取得讀值。
- 面板「測試聲道」在停止輸出時使用。選擇已確認未回送的獨立裝置，確認後才送出左 1 kHz、右 1.5 kHz，各 250 ms，約 −36 dBFS。若無法確認閒置就不要測試。預設或已偵測到占用的裝置禁止測試，無法查詢時需另勾選確認。
- 每塊 10 ms，分別比對兩個頻率與聲道。通過條件為寫入 120 塊、每側至少 10 塊符合、串音 0 塊且時窗以外異常不超過 2 塊。沒有錄音檔。程序回讀成功不保證硬體接線、混音器或觀眾端正確。
- v0.8 初測時本機 IAudioSessionManager2 查詢遭拒，因此沒有自動向使用者的虛擬通道送音。測試資料涵蓋正常衰減、靜默、聲道對調、單聲道和缺聲道。

### v0.8.1 聲道測試修正

將測試訊號偏移 20 個取樣幀後，正常雙聲道在 v0.8 演算法中出現左 26、右 26、串音 0，另有 4 個時窗外區塊。v0.8.1 僅忽略與正確測試音重疊、且沒有連續出現的單一時窗外命中。連續命中仍從第一塊計算。相同模擬資料通過，持續干擾、聲道對調、靜音與單聲道模擬均遭拒絕。實機結果須重測。

## v0.8.2 建置與辨識

面板只在停止輸出時顯示實驗室。程式讀取播放端點屬性 `{9D0EAEB3-1034-4272-A4A1-90BD3FB22482},2`，值須符合 `Viryune.Audio.Lab.1`。標記只供辨識，無法證明驅動簽章或實際路由安全。尚待實機確認 INF 的 EP 屬性是否傳入端點。若屬性不存在，請先檢查測試機的 INF、裝置狀態與屬性，不要用名稱猜測。

Windows 混音格式來自 GetMixFormat。IsFormatSupported 的 S_OK 表示接受指定的 PCM16 格式，S_FALSE 表示有替代格式，其餘顯示尚未確認。實驗室沿用 WASAPI 自動格式轉換與獨立測試音，再次列舉檢查 ID、標記、占用情形與預設裝置。只有遊戲音訊下拉選單會變更轉送路徑。

Microsoft [SysVAD 說明](https://github.com/microsoft/Windows-driver-samples/blob/main/audio/sysvad/README.md) 記載樣本的 loopback pin 使用模擬音調。不能用驅動自己的回讀推斷 WASAPI 程序回讀或 Discord 收音。須以測試音的左右頻率、時間順序與遠端實聽交叉確認。

## Hyper-V 測試機準備

主機端使用 Windows PowerShell 5.1，在專案根目錄執行。第一行只查詢狀態。若 HyperVTools 為 False 或 VMMS 未執行，先在 Windows 功能啟用 Hyper-V 平台及管理工具，依提示重新啟動。需要具備 Hyper-V 管理權限。

~~~powershell
.\driver\hyperv-lab.ps1 -Action Check
$iso = Read-Host 'Windows 11 x64 ISO 完整路徑（不加引號）'
.\driver\hyperv-lab.ps1 -Action Create -Iso $iso -WhatIf
.\driver\hyperv-lab.ps1 -Action Create -Iso $iso
~~~

Create 會在 driver/work/HyperV 下建立 Viryune-Audio-Lab。預設第 2 代、4 個虛擬處理器、8 GiB 記憶體、80 GiB 動態磁碟、vTPM 與安全開機，網卡未連線。請勿清除該目錄。遇到同名機器或資料夾會停止，建立途中失敗會保留現場。

從 Hyper-V 管理員連線並啟動 VM，從 ISO 安裝 Windows。若安裝需要網路，請先評估連線需求。完成安裝後關閉來賓系統，在主機執行下列指令建立測試前檢查點。

~~~powershell
.\driver\hyperv-lab.ps1 -Action Baseline
~~~

腳本只準備主機端資源。檢查點建立後，須另行確認 VM 內的驅動測試環境，再按 VM.md 驗收。離線時 Discord 項目維持待驗證。請勿將任何驅動測試設定套用到主機。

## v0.8.4 隔離測試套件

完成下方建置後，於專案根目錄使用 PowerShell 7.2 以上執行 `./driver/sign-lab.ps1 -Stage lab-時間戳`，以實際建置目錄名稱替換參數。輸出位於同一建置目錄的 test-隨機碼.zip。請另存終端列出的 SHA256，在測試機解壓之前核對。

腳本保留原始 unsigned-x64，複製 SYS 與 INF，再用 30 天自簽測試憑證簽署 SYS、重新產生 CAT 並簽署。暫存 PFX 在 finally 清除。ZIP 包含公開憑證、版本報告、授權、檔案雜湊、驗證腳本及 [VM 測試流程](VM.md)。封裝檢查只涵蓋 SHA256 和 CMS 簽章，尚未驗證 Windows 信任、核心載入或實際音訊。主機不需匯入憑證。VM.md 採 DevCon，與下方 DevGen 方法擇一，避免建立重複節點。

## 驅動編譯紀錄（自 v0.8.3 起）

準備 Node.js 22.17 以上、Visual Studio C++、相符的 WDK 與 Windows SDK、VS 驅動工具組。從 Viryune 專案根目錄執行下列檢查，代碼 2 代表未找到標準安裝的必要項目，不涵蓋 EWDK 或自訂工具路徑。

```powershell
node driver/build.mjs --check
```

在專案根目錄執行下列指令。已有上游工作樹時可略過第一行。透過 Microsoft 原始碼執行 MSBuild 前應先核對來源及版本。

```powershell
.\prepare-audio.cmd
node driver/build.mjs driver/upstream/Windows-driver-samples
npm test
```

- 實測環境為 VS 2022、MSVC 14.44、SDK 26100、WDK 26100.6584。SysVAD 版本為 bc620750290b6bd463a8168ade5e54255ab9cac7，WIL 為 3c00e7f1d8cf9930bbb8e5be3ef0df65c84e8928，對應上游 gitlink。
- 每次在 driver/work/lab-時間戳 建立獨立工作副本，保留 WIL 相對路徑。使用 x64 MSBuild，明確指定 WDKContentRoot，依序建置 EndpointsCommon 和 TabletAudioSample。此環境無法透過 MSPDB 產生連結符號，實驗版改用 /Z7 並關閉連結 PDB。做深入驅動除錯前應在完整建置環境恢復符號。
- 原型沿用 [SysVAD](https://github.com/microsoft/Windows-driver-samples/tree/main/audio/sysvad) 的 Speaker 音訊能力，限制靜態播放端點為一個，停止註冊擷取端點，關閉附屬裝置、測試音產生器及 WAV 寫入。縮減後的 INF 只登錄 Speaker 的 Wave/Topology 介面，服務名稱 ViryuneAudioLab，保留原有安全描述元，不裝範例的關鍵字偵測 DLL 或 APO。
- 產物在各次建置的 unsigned-x64 子目錄，包含 ViryuneAudioLab.sys、ViryuneAudioLab.inf 和 viryuneaudiolab.cat。上層另存 build-report.json、LICENSE-SysVAD.txt。本次通過 x64 原生 PE、安裝資訊、InfVerif /w、InfVerif /h、Inf2Cat 10_NI_X64 與 10_GE_X64。目錄檔尚未簽名，未在系統註冊任何裝置。

## 隔離測試清單

1. 審核上游授權與差異，保留版本及建置紀錄。
2. 確認套件及測試機可用的簽章方案，目前的未簽章輸出僅用於靜態驗證。
3. 準備可還原且未安裝原樣本的隔離 Windows x64 測試機。
4.審核實際 INF 與服務衝突後，在測試 VM 建快照，記錄既有裝置、預設角色與 OEM INF。以 [DevGen](https://learn.microsoft.com/windows-hardware/drivers/devtest/devgen) 建立唯一測試根節點 `ROOT\ViryuneAudioLab`，用 PnPUtil 安裝已正確簽署且匹配的基底 INF。不要在日常主機關閉安全機制或變更簽章原則。
5. 確認只多一個播放裝置，沒有新增麥克風、預設路由異動或 WAV 檔。測試雙聲道、暫停恢復、關閉重啟及裝置失效。若系統選為預設，停止實驗並還原 VM。
6. 卸載先停止 Viryune，核對新增的裝置執行個體 ID 及該機本次發佈的 oemNN.inf，再依 [Microsoft 移除流程](https://learn.microsoft.com/windows-hardware/drivers/install/how-devices-and-driver-packages-are-uninstalled) 僅移除該節點與套件，重新開機核對裝置及預設角色。識別不明即回復快照，禁止批次或強制刪除音訊驅動。

## 發行門檻

官方 [簽章選項](https://learn.microsoft.com/windows-hardware/drivers/dashboard/driver-signing-offerings) 將 attestation 定位於測試。正式發行預計評估 HLK、Hardware Dashboard、[帳戶與憑證要求](https://learn.microsoft.com/windows-hardware/drivers/dashboard/code-signing-reqs)，另列憑證、測試硬體與維護工時成本。開源免費定位不代表驅動簽章零成本。未解決前不捆綁驅動。

| 驗收 | 既有通道 v0.8.1 | SysVAD |
|---|---|---|
| 本機 48 kHz 雙聲道程序回讀 | Voicemeeter In 5 已通過 | 待建置 |
| 本機只聽到一份遊戲聲，YouTube 不混入 | 待測 | 待測 |
| Discord 觀眾收到遊戲聲，靜音只影響轉送 | 待測 | 待測 |
| 同一場景記錄 10 次畫面與短音的觀眾端時間差、中位數、最大值及 30 分鐘略過封包增量 | 待測 | 待測 |
| 卸載、重裝及重開機後預設裝置不變 | 外部軟體自行管理 | 待測 |

參考 [程序音訊回讀](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/)、[工作階段靜音](https://learn.microsoft.com/windows/win32/api/audioclient/nf-audioclient-isimpleaudiovolume-setmute) 與 [Windows 音訊驅動](https://learn.microsoft.com/windows-hardware/drivers/audio/audio-universal-drivers)。
