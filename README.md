# SunTap Beta

SunTap Beta is a Windows x64 desktop assistant. Give it a task by voice or text, follow its actions in Activity, and press Esc to stop the current task.

This Windows version is based on [BUA Dive by Ali Sharjeel](https://github.com/AliSharjeell/BUADive/tree/0d326406791dd83184c20e9ee8b09ca68a640bee). The [upstream README](https://github.com/AliSharjeell/BUADive/blob/0d326406791dd83184c20e9ee8b09ca68a640bee/README.md) documents the original architecture and benchmarks. The workspace declares MIT and retains its original author. The SunTap mark comes from the existing SunTap project. Inter font terms are in [assets/fonts/Inter-LICENSE.txt](assets/fonts/Inter-LICENSE.txt).

![SunTap Beta with amber screen edge glow](assets/edge-glow.png)

## Start here

1. Run `SunTap-Beta-Setup.exe` to install it for your Windows account, or run `suntapbeta.exe` directly. The installer and the portable app use the same executable under different filenames.
2. Open **Settings → Models**. Choose a provider on the left and a model on the right. Click the model name in the top navigation to return here from any page. The original default is Antigravity with Gemini Helium at low effort. You can also choose Codex or another supported provider. Use Refresh models to see the available choices.
3. Let the automatic requirements check finish. A first install needs internet access for local recognition. Setup can continue after the recognizer starts. The microphone stays off unless you enable it.
4. Toggle listening with **Ctrl+Alt+Shift+Space**. Change it in Settings → Controls. Press **Esc** to cancel a task. Exit other desktop agents before issuing commands to avoid competing for input and the same overlay position.

Speech recognition runs locally. Planning can send text, screen context and screenshots to your selected AI provider. Even direct launches can require a provider readiness check. The provider may charge for usage. Signing out of a default provider account can sign other applications out of the same CLI.

## Home and Activity

Home shows the date and greets you by your preferred name. A quick start fills in the command field. Typed and pasted text stays in the field until you press **Enter** or click **Run**, even during a running task. Activity shows the latest task, with the most recent steps first. Open Details to inspect technical events or copy an individual step.

## Using the floating bar

A smoky amber glow lights the primary screen when a task starts and fades as it finishes. Typing, listening and playing a reply leave the edges clear. You can still click through every edge. Go to **Settings → Controls → Screen edge glow** to turn it off, or use **Preview glow** for a four-second preview without starting the microphone.

- **Ctrl+Alt+Space** hides or shows the floating bar. Hiding it mutes the microphone and preserves your draft. Your current task continues. Showing the bar leaves the microphone off.
- Close the dashboard to keep the bar at the top of the screen. Reopen the dashboard with the SunTap logo or by right-clicking the tray icon. **Settings → Controls → Quit SunTap** exits completely and releases the shortcuts.
- Click the short text field. It expands on the first character or paste. **Enter** sends the task and collapses the field. **Esc** closes the editor and keeps the draft.
- Click the microphone on the right to listen. A warm ribbon moves gently while waiting, then responds to 16 frequency bands as you speak. Click the keyboard icon to stop listening and resume typing.
- The square stops the task, mutes the mic and dismisses the reply. The temporary cards near the lower right let clicks pass through. Check Activity for the current task's full details.

## Profile and preferences

Open **Getting started** to review the four setup steps. Enter any profile fields you want to keep. Type eight digits for the date of birth. SunTap inserts the separators in DD/MM/YYYY order. The profile is stored as plain text in `%APPDATA%\SunTapBeta\preferences.json`. The preferred name is the only profile field added to prompts. The model can use it when addressing you. Use **Memory → Edit profile** to change or clear the fields.

Each new desktop command starts a fresh task. Ongoing tasks still accept corrections. SunTap no longer appends completed requests and replies to the session log or injects old conversations. Existing Markdown notes, past logs, recent app and tab data, and the latest diagnostic trace are separate and remain on disk.

- Say “Remember that I prefer jazz” or “Forget that I prefer jazz”. Up to six preferences of 120 characters each can be included in model requests. You can also remove them in Memory.
- Use Memory to add a preference directly or say “I prefer shorter replies” or “From now on, use metric units”. A one-time action does not create a background routine.
- Under **Settings → Voice → Spoken replies**, choose whether to hear the published answer. Kokoro runs locally and stays silent during planning. Replies can include personal information, so turn this off when others can hear your speakers. SunTap skips code blocks and some likely secrets. The model can choose a short reaction that fits the answer.
- In voice mode, speak over a reply to interrupt the audio. SunTap compares the mic with its own local playback and waits for several frames of speech. During an interruption or an active task, a complete spoken instruction or an explicit stop can change the task. Background conversation can still be mistaken for a command, and loud speakers may mask your voice. Use headphones for the clearest results. Press **Esc** to stop both speech and the current task.

## What is separate

| Item | Location |
| --- | --- |
| Application | `%LOCALAPPDATA%\Programs\SunTap Beta\suntapbeta.exe` |
| Start menu | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\SunTap Beta.lnk` |
| Configuration, named accounts, memory and traces | `%APPDATA%\SunTapBeta` |
| Speech libraries and model | `%LOCALAPPDATA%\SunTapBeta\voice-0.6` |

Updates are manual. This build never installs the original BUA Dive release over itself. SunTap Beta uses its own data folders, while default CLI accounts belong to the provider and may be shared. The app stores API keys in its local configuration. Keep this folder private.

## Local narration pack

The local installer contains the Kokoro English model, its speaker data, tokenizer, phonemizer data and the Windows Sherpa ONNX 1.12.40 runtime. It extracts them to a versioned directory under %LOCALAPPDATA%\SunTapBeta. A separate process keeps its libraries isolated from speech recognition. Run `suntapbeta.exe test-tts --out sample.wav --text "Your next meeting starts at noon."` to render a short offline sample without playing audio.

For a fresh build, use a Visual Studio x64 developer shell with 64-bit Python 3.12 and pip. The packaging script downloads Sherpa ONNX 1.12.40 and checks the Kokoro archive against its pinned SHA-256 digest before extracting it into target/voice-source. For an offline build, set SUNTAP_VOICE_SOURCE to an existing folder containing .suntap-data/kokoro-int8-en-v0_19 and .venv/Lib/site-packages/sherpa_onnx with its headers, runtime libraries and package metadata.

## Build and check

Use an x64 Visual Studio developer shell with the Windows SDK and Rust installed. The repository includes a Rust toolchain pin. The first build fetches the exact Rune revision in `Cargo.lock`.

```powershell
python scripts/pack-voice.py
cargo build --locked --bin suntapbeta
cargo test --locked --workspace
.\target\debug\suntapbeta.exe --version
.\target\debug\suntapbeta.exe snap --tab welcome --out target\welcome.png
.\target\debug\suntapbeta.exe snap --tab glow --out target\glow.png
.\target\debug\suntapbeta.exe test-stt
.\scripts\package.ps1
```

The packaging script writes `target\release\SunTap-Beta-Setup.exe`. For a voice test without a microphone or desktop command, run `test-stt --wav sample.wav` with a 16-bit PCM WAV. For a local test window, run `test-suite --mode native`. This briefly takes focus and may move the pointer. The other test-suite modes can call a provider or operate desktop apps.

## Where to make changes

The library names retain the upstream `buadive-*` prefix so later source comparisons remain simple.

| Area | Starting point |
| --- | --- |
| Welcome screen, settings and timeline | [companion.rs](crates/buadive-app/src/companion.rs) |
| Screen edge lighting | [glow.rs](crates/buadive-app/src/notch/glow.rs) |
| Notch, tray, global shortcut | [notch.rs](crates/buadive-app/src/notch.rs) |
| Spoken replies | [feedback.rs](crates/buadive-app/src/feedback.rs) |
| Speech recognition and partial commands | [voice](crates/buadive-voice/src) |
| Task planning and execution | [harness.rs](crates/buadive-agent/src/harness.rs) and [executor.rs](crates/buadive-agent/src/executor.rs) |
| Model connections | [providers](crates/buadive-providers/src) |
| Self-window filtering and UI Automation | [engine.rs](crates/buadive-uia/src/engine.rs) |
| Profile defaults | [config.rs](crates/buadive-core/src/config.rs) |

## Optional BLA release audit

Use Node.js 24 and run these commands from the repository root after building the Windows installer.

    npm ci --prefix tools/bla --ignore-scripts --no-audit --no-fund
    node tools/bla/audit.mjs artifacts/SunTap-Beta-Setup.exe

The audit checks the native Windows PE format, file length and SHA-256 against the report and checks the file hash again after scanning. Keep tools/bla/report.json private. Move it before repeating the audit because the script refuses to overwrite it. BLA is a development tool only. It does not ship with SunTap or modify the installer. A successful audit confirms the file identity and report format, without certifying security.
