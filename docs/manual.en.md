# Viryune manual

For v1.0. Viryune lets you share one window on Discord that carries your game, a transparent VTube Studio avatar and the game audio.

To change the language, press **EN / 中文** at the top of the panel. It takes effect at once and is remembered.

## 1. Install, update and remove

**What you need**

- Windows 11 (64-bit)
- The Discord desktop app
- For an avatar: VTube Studio with Spout2 output turned on

**Install**

1. Run `Viryune-Studio-…-x64-setup.exe`. Administrator rights are not needed.
2. The installer is **not code signed** yet, so Windows may show "Windows protected your PC". First make sure that the file comes from the Viryune release page and that its SHA-256 matches the one shown there. Then choose "More info → Run anyway". If you are not sure where the file came from, do not run it.

**Update**: run the new installer. A running copy of Viryune stops its output and closes first. Your settings are kept.

**Remove**: open "Settings → Apps → Installed apps" and uninstall Viryune Studio.

- Settings are **kept** by default, ready for a later install.
- Tick the option to delete application data to remove all game settings and shortcuts as well.

## 2. First use

1. In VTube Studio, turn on Spout2 output and a transparent background. Without an avatar, set "Avatar source" to "No avatar".
2. Start the game, preferably in borderless window mode.
3. In Viryune, choose the game window. If the game is not listed, press "Refresh sources".
4. Keep "Game audio" on "Automatic (recommended)". If that option is missing, see section 3.
5. Press "Start output". In the Viryune Output window, drag the avatar to move it and scroll to resize it.
6. On Discord, share the **window** named "Viryune Output" with sound on. Do not share your whole screen.
7. Before your first stream, go through the checks in section 6.

To see these steps again, press "Guide" in the panel.

### Games that open from a client (such as League of Legends)

1. Under "Game window", choose the **client** and keep "Follow the game window" ticked.
2. Press "Start output" and share "Viryune Output" on Discord.
3. When a match starts, picture and sound switch to it within a few seconds. They switch back when the match ends. While no window is available, viewers see "Waiting for the game".

- Viewers also see the client, including your friends list and chat. If you do not want that, wait for the match and choose the **match window** instead. Viryune then only comes back when the next match starts.
- Viryune only switches to games in the same installation folder, never to other apps. If the launcher and the game are installed in different folders, choose the game window itself.
- With the option off, the output stops when the chosen window closes.

### Avatar background

If your avatar app can output a transparent background, keep "Remove background color" off. The background may then be any color.

Only choose green, blue or a custom color when the app can output nothing but a solid background, then adjust "Strength". Similar colors on the avatar become transparent too, so avoid black if your avatar has black hair or clothes.

## 3. Which audio setup should I use?

Viryune plays the game audio to an **output device that you are not using**. That is how Discord can pick it up from Viryune.

| Your PC | Use | Extra software |
|---|---|---|
| Has unused motherboard audio or monitor audio (HDMI/DP) | "Automatic (recommended)" | No |
| Has an unused USB or other audio device | Choose that device yourself | No |
| Has only one output, or all are in use | Voicemeeter Banana (section 5) | Yes |

If you are not sure, open Viryune and check whether "Game audio" offers "Automatic (recommended)".

## 4. Using an unused device (no extra software)

1. In Viryune Studio, choose the game window.
2. Set "Game audio" to "Automatic (recommended)". It is preselected for new games. Games with saved settings keep their earlier choice, so change it once yourself.
3. Press "Start output".
4. On Discord, share the "Viryune Output" window with sound on.

**During output, Viryune mutes that whole device.** Speakers connected to it stay silent, while viewers still hear the game. The device is restored when you stop.

- Do not unmute the device while you are live. Viryune notices and stops the relay to keep your speakers silent. To resume, stop the output and start it again.
- Do not make it the Windows default output while you are live. The relay stops in that case too.
- If Viryune is forced to close, the device may stay muted. Open Viryune again to restore it, or unmute it in the Windows sound settings.

## 5. Using Voicemeeter (when no device is free)

[Voicemeeter](https://vb-audio.com/Voicemeeter/) is a virtual mixer by VB-Audio. It is donationware and is not included with Viryune. These steps use the **Banana** version because it has an extra input, `Voicemeeter AUX Input`, that can be reserved for Viryune.

### 5.1 Install

1. Download Voicemeeter Banana from the [VB-Audio site](https://vb-audio.com/Voicemeeter/banana.htm).
2. Right-click the installer, choose "Run as administrator" and finish the installation.
3. **Restart your PC.** The virtual audio devices are not ready until you do.

### 5.2 Check the Windows default devices

The installation may change your defaults. In Windows, open "Settings → System → Sound" and check that:

- **Output** is still your usual headphones or speakers.
- **Input** is still your microphone.

Voicemeeter does not have to be a default device when only Viryune uses it.

### 5.3 Set up Voicemeeter Banana

1. Open Voicemeeter Banana and keep it running while you stream.
2. Press **A1** at the top right and choose your headphones or speakers. The Voicemeeter audio engine needs a working device on A1.
3. Find the **Voicemeeter AUX** strip and turn **A1, A2, A3, B1 and B2 all off**.
   - With A1 to A3 on, you hear the game twice.
   - With B1 or B2 on, the game may leak into your microphone if Discord uses that output as its input.

### 5.4 Set up Viryune

1. In Viryune Studio, press "Refresh sources".
2. Set "Game audio" to **Voicemeeter AUX Input**.
3. Press "Test channels". Both channels should pass, and you should not hear the test tones.
4. Press "Start output", then share "Viryune Output" on Discord with sound on.

Viryune does not mute virtual devices, so the buttons in 5.3 must be off.

> `Voicemeeter In 1` to `In 5` belong to the VAIO Extension, which needs a separate licence. Most people will not see them and do not need them.

### 5.5 Remove

Run the installer again, press **Remove**, then restart your PC.

## 6. Checks before you go live

Watch the stream from another Discord account, for example on your phone, and check that:

- [ ] You can hear the game
- [ ] You cannot hear your YouTube tab or your friends' voices
- [ ] On your own PC, you hear the game only once
- [ ] Pressing `A` in the Viryune Output window mutes the stream, while your own game sound stays the same

## 7. Troubleshooting

| Problem | What to do |
|---|---|
| There is no "Automatic" option | No onboard or monitor audio is free. Choose another device, or use Voicemeeter |
| "The relay device was unmuted" | A person or an app unmuted it while you were live. Stop the output and start again |
| My speakers are silent while I stream | Viryune is using that device and has muted it. It is restored when you stop |
| I hear the game twice | With Voicemeeter, check that A1 to A3 are off on the AUX strip |
| The game picture is black or frozen | Do not minimize the game, and use borderless window mode |
| The picture does not switch when a match starts | Check that "Follow the game window" is ticked and that the game runs in borderless window mode. If it still does not work, choose the match window |
| The avatar has a solid background | Turn on a transparent background in your avatar app. If it has none, use "Remove background color" |
| The avatar is missing | Check that Spout2 is on in VTube Studio and that it uses the same graphics card as the game, then press "Refresh sources" |
| The avatar is upside down | Press "Flip". The setting is remembered |
| The stream is not smooth | Try 1080p at 30 FPS first, then 720p at 30 FPS |
| Viewers hear nothing although Viryune shows "Relaying" | Check that you share the "Viryune Output" window and that sound is on in Discord |

## 8. Shortcuts and the tray

| Action | Default shortcut |
|---|---|
| Start / stop output | Ctrl+Alt+F9 |
| Mute stream audio (only what viewers hear) | Ctrl+Alt+F10 |
| Show / hide avatar | Ctrl+Alt+F11 |

- To change one, press "Shortcuts" at the top of the panel, click the combination and press the new keys. If it says "Already used by another app", choose a different one.
- Starting with the shortcut uses the last game and its settings. If something needs a check, the panel opens and tells you why.
- The first time you press ✕ on the window, choose between hiding to the tray and quitting. You can change this later under "Shortcuts".
- A **red dot on the Viryune icon** at the right end of the taskbar means that the output is still running. The icon may be hidden behind "^". Right-click it to stop the output or quit.
- The shortcuts only control Viryune. Start and stop sharing in Discord itself.

## References

- [Voicemeeter virtual inputs and outputs](https://voicemeeter.com/quick-tips-voicemeeter-virtual-inputs-and-outputs-windows-10-and-up/)
- [Voicemeeter Banana user manual (PDF)](https://vb-audio.com/Voicemeeter/VoicemeeterBanana_UserManual.pdf)
