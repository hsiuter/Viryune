// English for the Chinese source text. tests/i18n.test.mjs fails when an entry is missing or unused.
export const ui={
  // status
  '連線中斷':'Disconnected','等待角色':'Waiting for avatar','輸出中':'Live','準備中':'Starting','待機':'Idle',
  '已關閉':'Off','僅監看':'Meter only','等待輸出':'Waiting for output','音訊異常':'Audio problem','連線中':'Connecting','未轉送':'Not relayed','已靜音':'Muted','轉送中':'Relaying',
  // header
  'Viryune Studio 已結束，可以關閉此分頁。':'Viryune Studio has quit. You can close this tab.',
  'Viryune 主程序使用量，不含瀏覽器或遊戲':'Usage of the main Viryune process, without the browser or the game',
  '處理中':'Working','更新來源':'Refresh sources','使用教學':'Guide','快捷鍵':'Shortcuts','請先停止輸出':'Stop the output first','結束程式':'Quit',
  '本機輸出 {rate}':'Local output {rate}','測量中':'measuring','解析度':'Resolution','目標幀率':'Frame rate','停止輸出':'Stop output','開始輸出':'Start output',
  '連線中斷，正在重試。若主程式已關閉，請重新開啟 Viryune Studio。':'Disconnected, retrying. If the app was closed, open Viryune Studio again.',
  '等待 {name}，每秒自動重連。請確認 VTube Studio 已開啟 Spout2。':'Waiting for {name}, retrying every second. Check that Spout2 is turned on in VTube Studio.',
  // shortcuts
  '快捷鍵與關閉方式':'Shortcuts and closing','在遊戲中也有效。請搭配 Ctrl、Alt 或 Win，並避開遊戲本身的按鍵。':'These also work while you play. Include Ctrl, Alt or Win, and avoid keys that your game uses.',
  '請按組合鍵，Esc 取消':'Press keys, Esc to cancel','未設定':'Not set','清除':'Clear','清除{name}':'Clear {name}','{reason}，目前無效':'{reason}. Not active.',
  '按下視窗的 ✕ 時':'When you press ✕ on the window','第一次關閉時詢問':'Ask the first time','縮到系統匣，繼續輸出':'Hide to the tray and keep running','停止輸出並結束程式':'Stop the output and quit','完成':'Done',
  // guide
  '第一次使用 Viryune':'Getting started with Viryune','準備角色':'Prepare your avatar',
  '在 VTube Studio 開啟 Spout2 輸出與透明背景。不用角色的話，「角色來源」選「關閉角色」。':'Turn on Spout2 output and a transparent background in VTube Studio. Without an avatar, set "Avatar source" to "No avatar".',
  '選擇遊戲':'Choose your game','先開啟遊戲，建議用無邊框視窗，再按「更新來源」並選擇遊戲視窗。':'Start the game first, preferably in borderless window mode. Then press "Refresh sources" and pick the game window.',
  '選擇音訊':'Choose audio','用預設的「自動（建議）」即可。輸出時會把一個閒置裝置靜音，停止後還原。':'Keep "Automatic (recommended)". It mutes one unused device during output and restores it afterwards.',
  '這台電腦目前沒有可自動使用的閒置裝置。請看完整手冊的 Voicemeeter 設定。':'This PC has no unused device that can be picked automatically. See the Voicemeeter setup in the full manual.',
  '按「開始輸出」，在出現的 Viryune Output 視窗拖曳角色、用滾輪縮放。':'Press "Start output". In the Viryune Output window, drag the avatar to move it and scroll to resize it.',
  '在 Discord 分享':'Share on Discord','分享「Viryune Output」這個視窗並開啟音訊，不要分享整個螢幕。':'Share the window named "Viryune Output" with sound on. Do not share your whole screen.',
  '第一次直播前，請用另一個帳號確認觀眾聽得到遊戲聲。':'Before your first stream, use a second account to check that viewers hear the game.','開啟完整手冊':'Open the full manual','開始使用':'Get started',
  // closing
  '關閉視窗後要繼續執行嗎？':'Keep running after closing the window?',
  '縮到系統匣後，Viryune 會繼續輸出，快捷鍵也有效。可從工作列右側的圖示重新開啟或結束。':'In the tray, Viryune keeps the output and shortcuts running. Use the icon at the right end of the taskbar to reopen or quit it.',
  '目前正在輸出，結束程式會中斷直播畫面。':'You are live. Quitting interrupts your stream.','之後會記住這個選擇，可在「快捷鍵」中更改。':'Your choice is remembered. You can change it under "Shortcuts".','縮到系統匣':'Hide to tray',
  // reset
  '重設角色預覽設定？':'Reset the avatar preview settings?','重設此遊戲設定？':'Reset the settings for this game?','將清除角色位置、去背、視窗跟隨、音訊裝置、解析度與幀率設定。':'This clears the avatar position, background removal, window following, audio device, resolution and frame rate.','取消':'Cancel','確認重設':'Reset',
  // channel test
  'Viryune Audio · 聲道測試':'Viryune Audio · Channel test','已確認測試通道閒置且無回送':'I checked that this channel is unused and not looped back',
  '將以 48 kHz 先送左聲道，再送右聲道，各 0.25 秒。':'Plays the left channel, then the right, for 0.25 seconds each at 48 kHz.','測試期間會將此裝置靜音，結束後還原。':'The device is muted during the test and restored afterwards.',
  '若裝置有回送，你可能聽見兩聲測試音。請先確認虛擬通道閒置，且沒有回送到耳機、喇叭或麥克風。':'If the device is looped back, you may hear two test tones. First check that the virtual channel is unused and does not feed your headphones, speakers or microphone.',
  '正在比對 Viryune 的程序回讀…':'Checking what Viryune played…','左右聲道回讀通過':'Left and right channels passed','未能確認雙聲道回讀':'Could not confirm both channels',
  '這項測試不會建立新裝置。仍需在 Discord 確認觀眾收音，並檢查本機有沒有重複播放。':'This test does not create a device. Still check on Discord that viewers hear the game, and that you do not hear it twice.','關閉':'Close','重新測試':'Test again','確認並播放測試音':'Confirm and play test tones',
  '測試音未完整寫入，請確認裝置仍連線。':'The test tone was not fully written. Check that the device is still connected. ','每側至少需要 10 個有效區塊，請檢查音量及靜音設定。':'Each side needs at least 10 valid blocks. Check the volume and mute settings. ',
  '偵測到串音，請檢查左右聲道和混音器路由。':'Crosstalk was detected. Check the channels and mixer routing. ','超過 2 個區塊在預定時間外收到訊號，請確認通道閒置後重測。':'More than 2 blocks had signal outside the expected time. Check that the channel is unused, then test again. ',
  '左 {left}、右 {right} 個有效區塊，串音 {cross} 個，時窗外訊號 {noise} 個，寫入 {blocks}/120。':'Valid blocks: {left} left, {right} right. Crosstalk: {cross}. Outside the time window: {noise}. Written: {blocks}/120.','請更新來源後重新測試。':'Refresh sources and test again.',
  // sources
  '直播來源':'Sources','重設預覽':'Reset preview','重設此遊戲':'Reset this game','遊戲視窗':'Game window','選擇要分享的視窗':'Choose a window to share','僅預覽角色':'Avatar preview only',
  '角色來源':'Avatar source','已隱藏':'Hidden','已連線':'Connected','等待訊號':'Waiting for signal','關閉角色':'No avatar','等待 {name}':'Waiting for {name}',
  '遊戲音訊 · 48 kHz 雙聲道':'Game audio · 48 kHz stereo','測試聲道':'Test channels','音訊轉送':'Audio relay','上次的裝置尚未連接':'The last device is not connected','自動（建議）· {name}':'Automatic (recommended) · {name}','自動 · 目前沒有閒置裝置':'Automatic · no unused device right now','關閉音訊':'Audio off','僅監看遊戲音量':'Meter game volume only','轉送時靜音':'muted while relaying',
  '沒有閒置的內建音效或螢幕音訊。請手動選擇裝置，或使用 Voicemeeter 等虛擬通道。':'No unused onboard or monitor audio. Choose a device yourself, or use a virtual channel such as Voicemeeter.','原裝置不可用。請重新連接後更新來源，或手動選擇其他音訊模式。':'The previous device is unavailable. Reconnect it and refresh sources, or choose another audio mode.',
  '已確認沒有其他程式使用此裝置':'I checked that no other app uses this device','已確認此通道閒置，且未回送至耳機或麥克風':'I checked that this channel is unused and does not feed my headphones or microphone',
  '角色預覽不擷取遊戲音訊。':'The avatar preview does not capture game audio.','此模式只顯示音量，不會轉送遊戲聲音。':'This mode only shows the volume. Game audio is not relayed.','「{name}」已靜音，停止輸出後會還原。直播中請勿取消靜音。':'"{name}" is muted and will be restored when you stop. Do not unmute it while live.',
  '輸出期間會將「{name}」整個靜音，停止後還原。觀眾仍聽得到，但你無法用它聽聲音。':'"{name}" is fully muted during output and restored afterwards. Viewers still hear the game, but you cannot listen on this device.','請使用未回送的虛擬通道，避免遊戲聲音重複播放。':'Use a virtual channel that is not looped back, so the game is not heard twice.','若要分享遊戲聲，請選擇獨立音訊輸出裝置。':'To share game audio, choose a separate audio output device.',
  '自動跟隨遊戲視窗':'Follow the game window','大廳開啟遊戲時會自動切換，遊戲關閉後繼續等待。像英雄聯盟這類遊戲，請選大廳視窗。':'Switches when a launcher opens the game, and waits when the game closes. For games like League of Legends, choose the client window.',
  '目前畫面：{name}':'Now showing: {name}','正在等待遊戲重新開啟。輸出視窗會保持開啟，Discord 不用重新分享。':'Waiting for the game to open again. The output window stays open, so you do not have to share again on Discord.','已找到「{name}」，正在等待畫面。若一直沒出現，請將遊戲改為無邊框視窗。':'Found "{name}", waiting for a picture. If none appears, set the game to borderless window mode.',
  '去背顏色':'Remove background color','不使用（角色背景已透明）':'Off (background is already transparent)','綠色':'Green','藍色':'Blue','自訂顏色':'Custom color','去背強度':'Strength','角色身上相近的顏色也會變透明，請選角色沒有用到的顏色。':'Similar colors on the avatar become transparent too. Pick a color that your avatar does not use.',
  // avatar
  '角色位置':'Avatar position','重設':'Reset','輸出後點擊定位，或在輸出視窗拖曳角色。':'While live, click here to place the avatar, or drag it in the output window.','縮放':'Size','水平翻轉':'Mirror','上下翻轉':'Flip','隱藏':'Hide',
  // volume
  '直播音量':'Stream volume','解除靜音':'Unmute','靜音':'Mute','轉送增益':'Relay gain','遊戲輸入':'Game in','轉送寫入':'Relay out','程式回讀':'Readback',
  // lab
  'Viryune Audio 實驗室':'Viryune Audio lab','偵測到 {n} 個測試裝置':'Test devices found: {n}','未偵測到專用裝置':'No dedicated device found','尚未找到帶有 Viryune 標記的播放裝置。此版本不會安裝驅動，可繼續使用現有虛擬通道。':'No playback device with the Viryune mark was found. This version installs no driver. You can keep using your existing virtual channel.',
  '在此測試不會更改遊戲設定。確認回讀正常後，可在「遊戲音訊」手動選取裝置。':'Testing here does not change game settings. Once it passes, choose the device under "Game audio".','Windows 混音':'Windows mix','48 kHz 雙聲道 PCM16':'48 kHz stereo PCM16','測試此裝置':'Test this device',
  '支援原格式':'native format supported','需格式轉換':'needs conversion','尚未確認':'not confirmed','{rate} kHz · {n} 聲道':'{rate} kHz · {n} channels','混音格式未知':'unknown mix format',
  // footer
  '在 Discord 分享「Viryune Output」並開啟音訊。':'Share "Viryune Output" on Discord with sound on.','開始／停止':'Start / stop','關閉面板後仍會輸出，請用「結束程式」離開。':'The output continues after you close this panel. Use "Quit" to exit.','略過封包':'Skipped packets'
}

// Stored or sent by the native side, shown through say().
export const messages={
  '開始／停止輸出':'Start / stop output','直播靜音':'Mute stream audio','顯示／隱藏角色':'Show / hide avatar','，保留原設定。':'. The previous shortcut was kept.','本機程式連線失敗':'Could not reach the local app',
  '目前的音訊或角色設定需要確認，請檢查後按「開始輸出」。':'The audio or avatar settings need a check. Review them, then press "Start output".','找不到上次的遊戲，請先開啟遊戲或手動選擇視窗。':'The last game was not found. Start the game or choose a window.',
  '無法取得遊戲路徑，本次設定不會儲存。':'The game path is not readable, so these settings will not be saved.','已載入設定檔，變更會自動儲存。':'Saved settings loaded. Changes are saved automatically.','新設定檔，已自動選擇閒置的音訊裝置。':'New game. An unused audio device was selected automatically.','新設定檔，預設關閉音訊。':'New game. Audio is off by default.',
  // desktop.rs
  '不支援這個按鍵':'This key is not supported','只能包含一個主要按鍵':'Use only one main key','請加上一個主要按鍵':'Add a main key','請搭配 Ctrl、Alt 或 Win':'Include Ctrl, Alt or Win','已被其他程式使用':'Already used by another app','無法註冊：':'Could not register: ','快捷鍵服務沒有回應':'The shortcut service did not respond',
  '桌面設定檔損毀，暫用預設值':'The app settings file is damaged. Defaults are in use.','找不到使用者資料目錄':'The user data folder was not found','無法儲存設定：':'Could not save settings: ','無效操作':'Invalid action','已用於 Viryune 的另一個功能':'Already used by another Viryune shortcut','無效設定':'Invalid setting','無效指令':'Invalid command','找不到使用手冊檔案':'The manual file was not found','無法開啟使用手冊':'Could not open the manual',
  // audio
  '系統預設輸出':'system default output','已有音訊播放':'playing audio','無法檢查裝置':'could not be checked','閒置':'unused','轉送暫停，僅重試原裝置。若狀態不明，請停止輸出後重新確認。':'Relay paused, retrying the same device only. If this persists, stop the output and check the device. ','無法排除預設裝置':'Could not rule out the default device',
  '轉送裝置的靜音已被取消，為避免喇叭出聲，已停止轉送。請停止輸出後重新開始。':'The relay device was unmuted, so the relay stopped to keep your speakers silent. Stop the output and start again.','轉送裝置已成為 Windows 預設輸出，已停止轉送並還原靜音。請停止輸出後改選其他裝置。':'The relay device became the Windows default output, so the relay stopped and the device was unmuted. Stop the output and choose another device.',
  '獨立播放工作階段未靜音，停止轉送':'The separate playback session was not muted, relay stopped','無法排除系統預設裝置':'Could not rule out the system default device','音訊緩衝區太小':'The audio buffer is too small','裝置靜音已被取消，測試中止':'The device was unmuted, test stopped','音訊測試執行緒中斷':'The audio test stopped unexpectedly','無法記錄裝置靜音狀態：':'Could not record the mute state of the device: ','無法將裝置靜音，未轉送':'Could not mute the device, nothing was relayed',
  // output
  '請選擇 720p、1080p 或 1440p，搭配 30 或 60 FPS':'Choose 720p, 1080p or 1440p with 30 or 60 FPS','沒有收到遊戲畫面。請確認來源未最小化，並改用無邊框視窗模式。':'No picture was received from the game. Check that it is not minimized, and use borderless window mode.','已取消':'Cancelled','測試視窗提前關閉':'The test window closed early','請至少選擇一個來源':'Choose at least one source','無效編號':'Invalid number',
  '遊戲視窗已關閉，請重新整理':'The game window was closed. Refresh sources.','上次的遊戲尚未開啟。開啟後可按「更新來源」。':'Your last game is not running. Start it, then press "Refresh sources".','上次的遊戲有多個視窗，請手動選擇。':'Your last game has several windows. Choose one.','未啟動輸出':'The output is not running','輸出已停止':'The output has stopped','已有輸出視窗':'An output window is already open','角色預覽需要 Spout2，且不得啟用音訊':'The avatar preview needs Spout2 and must have audio off',
  '沒有閒置的內建音效或螢幕音訊，請手動選擇裝置':'No unused onboard or monitor audio. Choose a device yourself.','找不到音訊裝置':'The audio device was not found','裝置使用中或尚未確認路由':'The device is in use, or its routing is not confirmed','輸出執行緒中斷':'The output stopped unexpectedly','無效數值':'Invalid value','正在處理其他操作':'Another action is still running','請先停止輸出':'Stop the output first','找不到測試裝置':'The test device was not found','找不到 Viryune 測試裝置，請更新來源':'The Viryune test device was not found. Refresh sources.','裝置使用中或尚未確認閒置':'The device is in use, or not confirmed as unused','無法讀取遊戲路徑，僅限本次使用':'The game path is not readable. Settings apply to this session only.','無效方向':'Invalid direction',
  // profiles
  '設定檔版本較新':'The settings file is from a newer version','設定檔格式損毀':'The settings file is damaged','設定值超出範圍':'A saved setting is out of range','設定已由其他程式變更，請重新開啟面板':'Another program changed the settings. Reopen the panel.','無法讀取設定編碼':'The settings file encoding is not readable','，原檔已備份，暫用預設值':'. The original was backed up and defaults are in use.','，原檔保留，本次不寫入':'. The original was kept and nothing will be saved this time.','無法載入設定，本次不寫入：':'Settings could not be loaded and nothing will be saved this time: ','找不到使用者資料目錄，本次不寫入':'The user data folder was not found. Nothing will be saved this time.','無法儲存遊戲設定：':'Could not save game settings: '
}
