# 參與開發

感謝你願意幫忙。送出的內容會以專案的 [MIT 授權](LICENSE)發布。

## 環境

Windows 11、Node.js 22.17 以上、Rust（MSVC）、Visual Studio C++ Build Tools、Windows SDK。

```powershell
npm install
npm test
npm run preview:build
npm run docs
cargo test --manifest-path native/Cargo.toml --features studio
npm run desktop:build   # 只建置執行檔
npm run installer       # 建置安裝檔並檢查，輸出到 release/<版本>
npm run soak            # 啟動 Viryune 並記錄長時間輸出的狀況
```

標示 `ignored` 的測試會用到真實音訊裝置，可能暫時將裝置靜音，請看過說明再執行。

## 送出修改前

- 上面的測試全部通過。
- 改到擷取、合成、音訊或設定時，照 [ROADMAP](ROADMAP.md) 的「Discord 回歸測試」用另一個帳號確認。
- 任何會將裝置靜音的修改，都要確認停止、失敗和異常結束後能還原。
- 介面文字以中文撰寫並放進 `t('…')`，英文加在 `src/locale/en.js`。漏翻時 `npm test` 會失敗。
- 新增相依套件時，確認授權相容並重新執行 `npm run docs`。
- 不要提交個人設定檔、錄影、視窗標題或控制連結。
