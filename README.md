# SunTap for Windows

This folder stands alone. Copy the entire folder to a writable location before installing. The React/Electron app uses the MIT-licensed Freefall Python engine in src/freefall. Keep LICENSE with the project. No parent checkout, parent .env or separate Freefall installation is needed.

## First launch

1. Install Node.js 22 or 24 with npm and Python 3.13 with the Windows py launcher. Check that py -3 --version selects Python 3.11 or newer.
2. Google login is planned for a future release. No OAuth file is required for this demo.
3. Double-click SunTap.exe. Keep it beside install.ps1. The launcher records setup errors in install.log. It runs install.ps1 on first use, downloads dependencies and builds release/SunTap.exe. Internet access is required for installation and Google sign-in. Keep release inside this folder. Run install.ps1 again after an interrupted installation. For development, npm start rebuilds and opens Electron after installation.
4. Use a sample email to log in or try the three-step registration form. Choose Google Gemini, OpenAI, Anthropic, OpenRouter or local Ollama. Enter a vision model ID available to your account. For Ollama, start the server and install the specified vision model locally. The default port is 11434.
5. Enter an optional expiry date. The date is the first blocked day in local time. SunTap checks at startup and every 30 seconds while running. Reminders start three calendar days before expiry. Select the model in Preferences to replace the key, switch providers or sign out.

## Controls

- Ctrl + Shift + Space switches between the floating bar and workspace while SunTap is open. If unavailable, use Floating bar in the sidebar and click the planet to return.
- Enter runs live without confirmation. Select Preview only in the workspace to review proposed steps first. Press Esc twice or click Stop to interrupt.
- Live and preview requests send screen captures to the selected provider. Google voice can send reply text to Google when using Gemini. Other providers use Windows speech.

## Data and testing

Demo login accepts any valid email. Name, role and hobbies are temporary. The encrypted local profile stores the demo email and provider settings. Signing out clears the profile. History in runs, task data in .suntap-data and output in SunTap Models remain on this PC and are shared across sign-ins under the same installation.

SunTap checks the provider with a generated blue image during setup and on each launch. A nonempty streamed reply passes the check. Cloud requests can incur charges. Expiry is user-supplied. A provider can revoke a key sooner.

Run npm test for credential, expiry, routing and simulated desktop gate tests. Run ./build.ps1 after editing the installed app. For manual verification, launch SunTap.exe, try the registration and demo login flows, test an invalid key, connect a working model, try the shortcut, restart and verify that the saved connection is checked before the workspace opens.

