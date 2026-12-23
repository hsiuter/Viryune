# 無驅動音訊分享實驗

2026-12-24，Windows 11（26300），Discord 桌面版 1.0.9275，分享單一視窗並開啟音訊。
觀眾端結果由使用者以實際收聽回報，本機結果為 Windows Process Loopback 讀回峰值（送出 32）。

| 模式 | 觀眾端 | 本機讀回 |
|---|---|---|
| A 本程式播放，工作階段靜音 | 聽不到 | 1 |
| B 本程式播放，未靜音（對照組） | 聽得到 | 33 |
| C 直接啟動的子程序播放 | 聽得到 | 33 |
| D 子程序由已結束的啟動器開啟 | 聽不到 | 1 |

四種結果都與「Discord 以 Process Loopback 擷取視窗所屬程序樹」相符。這是推論，並非 Discord 公開保證的行為，更新後可能改變。

- 靜音播放不可行。
- 由 Viryune 直接啟動、且中間程序持續存在的遊戲，理論上不需轉送。尚未用真實遊戲驗證。
- 轉送到另一個「整個裝置靜音」的實體輸出（Realtek，硬體靜音）：本機讀回 33，錄得到。使用者以 Viryune v0.8.2 手動靜音 Realtek 實測，觀眾端聽得到、喇叭無聲。已整合至 v0.8.5。軟體靜音的裝置未測。重跑指令 `target/v3/release/muted-share.exe --muted-endpoint Realtek`，會暫時靜音該裝置並還原。

建置：`cargo build --release --target-dir target/v3`。本機量測：`target/v3/release/muted-share.exe --self-test`（近乎無聲）。
