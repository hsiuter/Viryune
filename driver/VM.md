# Viryune Audio Lab v0.8.4 隔離測試

僅供可還原的 Windows 11 x64 測試 VM。不要在日常主機匯入憑證或安裝驅動。套件未取得正式簽章，不會自動安裝。

1. 從建置端另行核對 ZIP 的 SHA256，解壓後使用 PowerShell 7.2 以上執行 ./verify-lab.ps1。內附雜湊只用於發現傳輸損壞，CMS 檢查不代表 Windows 信任或可載入。
2. 建立 VM 檢查點，記錄 Windows 版本、播放及錄音裝置、預設通訊與預設音訊裝置。確認 VM 已配置好測試簽章環境，否則暫停。
3. 僅在上述 VM 內，確認測試憑證受信任後，使用 WDK 的 DevCon 以系統管理員執行一次 devcon.exe install .\driver\ViryuneAudioLab.inf "Root\ViryuneAudioLab"。若失敗，記錄錯誤以及 Windows\INF\setupapi.dev.log，停止重試。
4. 確認裝置管理員顯示版本 0.8.4.0 且無錯誤，播放端點只增加一個，錄音端點及預設裝置不變。重啟後再次核對。
5. 在 Viryune Studio 實驗室確認 48 kHz 雙聲道，執行左右聲道測試。記錄有效區塊、串音、寫入及回讀。另測 Discord 觀看端是否只有遊戲聲音，確認本機無重播。缺少 GPU 或 Discord 環境時記為未驗證。
6. 保存測試結果至 VM 外並還原檢查點，確認測試裝置和憑證已移除。
