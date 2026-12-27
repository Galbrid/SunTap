mod accounts;
use buadive_agent::{
    run_sandbox_deterministic_tests, run_test_case, AgentHarness, LiveStatus, TestCaseResult,
    TestMode,
};
use buadive_core::{
    AppConfig, ProviderKind, ReasoningEffort, RunTrace, SteerEvent,
    SteeringHub, TraceEventKind,
};
use buadive_providers::{
    discovery::fallback_models, probe_all_providers, test_byok_connection, ModelInfo, ProviderStatus,
};
use buadive_voice::{list_input_devices, VoiceEngine, VoiceUiState};
use parking_lot::RwLock;
use rune::{
    col, el, icon, row, text, App, AppHandle, AppSpec, Color, ColorScheme, Cx, El, Icon, Key,
    KeyEvent, ScrollSpec, TextEdit, TextStyle, Titlebar, Tx,
};
use rune_kit::{
    Button, ButtonSkin, ButtonVariant, ControlSize, Kit, SegmentedControl, Switch,
    TextInput,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

// Crisp 16x16 minimal Lucide-style vector icons
static ICON_HOME: Icon = Icon {
    name: "suntap-home", view: 16.,
    body: r#"<path d="M2 7L8 2L14 7V14H10V9H6V14H2Z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"#,
};
static ICON_SEARCH: Icon = Icon {
    name: "suntap-search", view: 16.,
    body: r#"<circle cx="6.7" cy="6.7" r="4.8" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M10.5 10.5L14 14" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
};
static ICON_TIMELINE: Icon = Icon {
    name: "suntapbeta-timeline",
    view: 16.0,
    body: r#"<path d="M3 4.5H13M3 8H10.5M3 11.5H12" stroke="currentColor" stroke-width="1.35" stroke-linecap="round"/>"#,
};
static ICON_MEMORY: Icon = Icon {
    name: "suntap-memory", view: 16.,
    body: r#"<path d="M4 2.5H12V14L8 11L4 14Z" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linejoin="round"/>"#,
};
static ICON_MODELS: Icon = Icon {
    name: "suntapbeta-models",
    view: 16.0,
    body: r#"<rect x="2.5" y="2.5" width="4.5" height="4.5" rx="1.2" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="9" y="2.5" width="4.5" height="4.5" rx="1.2" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="2.5" y="9" width="4.5" height="4.5" rx="1.2" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="9" y="9" width="4.5" height="4.5" rx="1.2" stroke="currentColor" stroke-width="1.25" fill="none"/>"#,
};
#[allow(dead_code)]
static ICON_TESTS: Icon = Icon {
    name: "suntapbeta-tests",
    view: 16.0,
    body: r#"<path d="M5.5 3H10.5M6.5 3V6.5L3.4 11.6C2.9 12.4 3.5 13.4 4.4 13.4H11.6C12.5 13.4 13.1 12.4 12.6 11.6L9.5 6.5V3" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
static ICON_MIC: Icon = Icon {
    name: "suntapbeta-mic",
    view: 16.0,
    body: r#"<rect x="6" y="2.2" width="4" height="6.8" rx="2" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M3.8 7.6A4.2 4.2 0 0 0 12.2 7.6M8 11.8V14M5.8 14H10.2" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" fill="none"/>"#,
};
static ICON_COPY: Icon = Icon {
    name: "suntapbeta-copy",
    view: 16.0,
    body: r#"<rect x="5.5" y="5.5" width="7.5" height="7.5" rx="1.5" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M3.5 10.5H3A1.2 1.2 0 0 1 1.8 9.3V3A1.2 1.2 0 0 1 3 1.8H9.3A1.2 1.2 0 0 1 10.5 3V3.5" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" fill="none"/>"#,
};
static ICON_STOP: Icon = Icon {
    name: "suntapbeta-stop",
    view: 16.0,
    body: r#"<rect x="4" y="4" width="8" height="8" rx="1.6" fill="currentColor"/>"#,
};
static ICON_WIN_MIN: Icon = Icon {
    name: "suntapbeta-win-min",
    view: 16.0,
    body: r#"<path d="M3.5 8.5H12.5" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/>"#,
};
static ICON_WIN_MAX: Icon = Icon {
    name: "suntapbeta-win-max",
    view: 16.0,
    body: r#"<rect x="4" y="4" width="8" height="8" rx="1.2" stroke="currentColor" stroke-width="1.2" fill="none"/>"#,
};
static ICON_WIN_CLOSE: Icon = Icon {
    name: "suntapbeta-win-close",
    view: 16.0,
    body: r#"<path d="M4.2 4.2L11.8 11.8M11.8 4.2L4.2 11.8" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
};

// Shared light palette across onboarding, controls and activity.
fn honey() -> Color {Color::srgb(0xFFB42E)}
fn selected_bg() -> Color {Color::srgb(0xFFE6AC)}
fn amber() -> Color {Color::srgb(0x924B05)}
fn bg_void() -> Color { Color::srgb(0xFFFCF5) }
fn bg_sidebar() -> Color { Color::srgb(0xFFF5E2) }
fn bg_surface() -> Color { Color::srgb(0xFFFFFF) }
fn bg_elevated() -> Color { Color::srgb(0xFFF5E5) }
fn bg_hover() -> Color { Color::srgb(0xFFE9BC) }
fn bg_code() -> Color { Color::srgb(0xFFFAF1) }
fn border_subtle() -> Color { Color::srgb(0xF0E4CF) }
fn border_strong() -> Color { Color::srgb(0xE7CC9F) }
fn text_primary() -> Color { Color::srgb(0x312516) }
fn text_muted() -> Color { Color::srgb(0x715F4A) }
fn text_dim() -> Color { Color::srgb(0x7D6952) }

fn logo(size: f32) -> El {
    static IMAGE: std::sync::OnceLock<rune::Pixels> = std::sync::OnceLock::new();
    let pixels = IMAGE.get_or_init(|| rune::Pixels::from_rgba(256, 256,
        include_bytes!(concat!(env!("OUT_DIR"), "/logo.rgba")).to_vec()));
    el().size(size,size).pixels(pixels)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Home,
    Timeline,
    Memory,
    Models,
    Tests,
}

pub struct AppDeps {
    pub harness: AgentHarness,
    pub voice: VoiceEngine,
    pub hub: SteeringHub,
    pub config: Arc<RwLock<AppConfig>>,
    pub runtime: tokio::runtime::Handle,
    pub open_companion_signal: Arc<AtomicBool>,
    pub new_session_signal: Arc<AtomicBool>,
}

pub struct CompanionState {
    deps: Option<Arc<AppDeps>>,
    app_handle: Option<AppHandle<CompanionState>>,

    tab: ActiveTab,
    profile_fields: [TextEdit;4],
    profile_error: Option<String>,
    goal_edit: TextEdit,
    custom_test_edit: TextEdit,
    model_edit: TextEdit,
    hotkey_edit: TextEdit,
    openai_key_edit: TextEdit,
    openai_url_edit: TextEdit,
    anthropic_key_edit: TextEdit,
    anthropic_url_edit: TextEdit,
    gemini_key_edit: TextEdit,
    gemini_url_edit: TextEdit,

    recording_hotkey: bool,
    hotkey_error: Option<String>,
    byok_testing: bool,
    byok_test_status: Option<(bool, String)>,
    dob_previous_len: usize,
    preference_input: TextEdit,

    selected_run_id: Option<String>,
    details: bool,
    settings_page: usize,
    connecting: Option<ProviderKind>,
    signout_confirm: Option<ProviderKind>,
    logging_out: bool,
    account_name: TextEdit,
    adding_account: Option<ProviderKind>,
    remove_confirm: bool,
    discovery_version: u64,
    connection_note: Option<String>,
    installing: Option<u8>,
    setup_error: Option<String>,
    setup_page: Option<usize>,

    toast: Option<String>,

    // Cached snapshots updated from background events / sync tick
    cfg_snapshot: AppConfig,
    live_status: LiveStatus,
    voice_ui: VoiceUiState,
    input_devices: Vec<String>,
    runs: Vec<RunTrace>,
    providers: Vec<ProviderStatus>,
    discovering_providers: bool,
    test_results: Vec<TestCaseResult>,
    test_running: bool,
}

impl CompanionState {
    fn from_deps(deps: Arc<AppDeps>, handle: Option<AppHandle<CompanionState>>) -> Self {
        let cfg = deps.config.read().clone();
        Self {
            tab: ActiveTab::Home,
            profile_fields: {
                let prefs = buadive_core::preferences::profile().read();
                let i=&prefs.identity;
                [&i.first,&i.last,&i.dob,&i.nickname].map(|s| TextEdit::new(s))
            },
            profile_error: None,
            goal_edit: TextEdit::new(""),
            custom_test_edit: TextEdit::new("Open Calculator and compute 57 * 8"),
            model_edit: TextEdit::new(&cfg.model),
            hotkey_edit: TextEdit::new(&cfg.hotkeys.toggle_notch),
            openai_key_edit: TextEdit::new(&cfg.api().openai_api_key),
            openai_url_edit: TextEdit::new(&cfg.api().openai_base_url),
            anthropic_key_edit: TextEdit::new(&cfg.api().anthropic_api_key),
            anthropic_url_edit: TextEdit::new(&cfg.api().anthropic_base_url),
            gemini_key_edit: TextEdit::new(&cfg.api().gemini_api_key),
            gemini_url_edit: TextEdit::new(&cfg.api().gemini_base_url),
            recording_hotkey: false,
            hotkey_error: None,
            byok_testing: false,
            byok_test_status: None,
            dob_previous_len: 0,
            preference_input: TextEdit::new(""),
            details: false,
            settings_page: 0,
            connecting: None,
            signout_confirm: None,
            logging_out: false,
            account_name: TextEdit::new(""),
            adding_account: None,
            remove_confirm: false,
            discovery_version: 0,
            connection_note: None,
            installing: None,
            setup_error: None,
            setup_page: (!welcome_marker().is_file()).then_some(0),

            selected_run_id: None,
            toast: None,
            live_status: deps.harness.status(),
            voice_ui: deps.voice.ui_state(),
            input_devices: list_input_devices(),
            runs: deps.harness.traces.latest_run().into_iter().collect(),
            providers: Vec::new(),
            discovering_providers: true,
            test_results: Vec::new(),
            test_running: false,
            cfg_snapshot: cfg,
            deps: Some(deps),
            app_handle: handle,
        }
    }

    /// Demo / preview state used for headless `--snap` visual verification.
    pub fn preview_demo() -> Self {
        let cfg = AppConfig::default();
        let mut demo_run = RunTrace::new(
            "open youtube and go to mrbeast",
            "antigravity",
            "gemini-helium",
            "low",
        );
        demo_run.events.push(
            buadive_core::TraceEvent::new(
                0,
                TraceEventKind::DomSnapshot,
                "Initial UIA DOM (42 nodes)",
                "WIN: \"Calculator\" (ApplicationFrameHost.exe)\ne8 text \"Display is 456\" @(1706,533)\ne19 btn \"Clear\" @(1784,727) [inv]",
            )
            .with_duration(64),
        );
        demo_run.events.push(buadive_core::TraceEvent::new(
            1,
            TraceEventKind::WordSteer,
            "Live 3-Word Steer (6 words)",
            "Full: \"open youtube and go to mrbeast\" | New: \"go to mrbeast\"",
        ));
        demo_run.events.push(
            buadive_core::TraceEvent::new(
                1,
                TraceEventKind::ModelThought,
                "Plan Thought",
                "Open MrBeast channel videos directly via fast-path URL.",
            )
            .with_duration(1820),
        );
        demo_run.events.push(
            buadive_core::TraceEvent::new(1, TraceEventKind::ToolCall, "Tool: open_url", "")
                .with_tool(
                    "open_url",
                    serde_json::json!({ "url": "https://www.youtube.com/@MrBeast/videos" }),
                ),
        );
        demo_run.events.push(
            buadive_core::TraceEvent::new(
                1,
                TraceEventKind::ToolResult,
                "Opening youtube.com/@MrBeast (485ms)",
                "Opened URL https://www.youtube.com/@MrBeast/videos",
            )
            .with_duration(485),
        );
        demo_run.events.push(
            buadive_core::TraceEvent::new(
                2,
                TraceEventKind::DomChangeSteer,
                "Live UIA DOM Change",
                "~ window changed: \"Main: MrBeast - YouTube\" (Dia.exe)\n+ e25 text \"MrBeast, verified\"\n+ e26 text \"@MrBeast\"",
            )
            .with_duration(88),
        );
        demo_run.events.push(
            buadive_core::TraceEvent::new(
                2,
                TraceEventKind::RunCompleted,
                "Done",
                "Opened YouTube and navigated to MrBeast's channel videos.",
            )
            .with_duration(6420),
        );
        demo_run.total_ms = Some(6420);
        demo_run.success = Some(true);
        let rid = demo_run.run_id.clone();

        Self {
            deps: None,
            app_handle: None,
            tab: ActiveTab::Timeline,
            profile_fields: std::array::from_fn(|_| TextEdit::new("")),
            profile_error: None,
            goal_edit: TextEdit::new(""),
            custom_test_edit: TextEdit::new("Open Calculator and compute 57 * 8"),
            model_edit: TextEdit::new(&cfg.model),
            hotkey_edit: TextEdit::new(&cfg.hotkeys.toggle_notch),
            openai_key_edit: TextEdit::new(""),
            openai_url_edit: TextEdit::new(""),
            anthropic_key_edit: TextEdit::new(""),
            anthropic_url_edit: TextEdit::new(""),
            gemini_key_edit: TextEdit::new(""),
            gemini_url_edit: TextEdit::new(""),
            recording_hotkey: false,
            hotkey_error: None,
            byok_testing: false,
            byok_test_status: None,
            dob_previous_len: 0,
            preference_input: TextEdit::new(""),
            details: false,
            settings_page: 0,
            connecting: None,
            signout_confirm: None,
            logging_out: false,
            account_name: TextEdit::new(""),
            adding_account: None,
            remove_confirm: false,
            discovery_version: 0,
            connection_note: None,
            installing: None,
            setup_error: None,
            setup_page: None,

            selected_run_id: Some(rid.clone()),
            toast: None,
            live_status: LiveStatus {
                running: false,
                step: 2,
                goal: "open youtube and go to mrbeast".into(),
                status_text: "Ready · Ctrl+Alt+Shift+Space".into(),
                last_run_id: None,
                thinking_text: "Open MrBeast channel videos directly via fast-path URL.".into(),
                tool_text: "Opening youtube.com/@MrBeast (485ms)".into(),
                tool_history: vec!["Opening youtube.com/@MrBeast (485ms)".into()],
                output_text: "Opened YouTube and navigated to MrBeast's channel videos.".into(),
                output_updated_at: None,
                ..LiveStatus::default()
            },
            voice_ui: VoiceUiState {
                ready: true,
                listening: true,
                mic_name: "Microphone (Brio 105)".into(),
                backend_label: "Local recognition".into(),
                partial_transcript: String::new(),
                last_heard: "open youtube and go to mrbeast".into(),
                rms_level: 0.012,
                waveform: [0.0; 16],
                last_error: None,
            },
            input_devices: vec![
                "Microphone (Brio 105)".into(),
                "Microphone Array (Intel Smart Sound Technology)".into(),
            ],
            runs: vec![demo_run],
            providers: vec![
                ProviderStatus {
                    kind: ProviderKind::Antigravity,
                    id: "antigravity".into(),
                    label: "Antigravity (agy acp)".into(),
                    short_label: "Antigravity".into(),
                    command: "agy".into(),
                    installed: true,
                    signed_in: Some(true),
                    account_email: None,
                    executable_path: Some(r"%LOCALAPPDATA%\agy\bin\agy.EXE".into()),
                    protocol: "acp-stdio (warm)".into(),
                    login_command: "agy login".into(),
                    supports_effort: true,
                    effort_levels: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
                    supports_vision: true,
                    models: vec![
                        ModelInfo {
                            id: "gemini-helium".into(),
                            name: "Gemini Helium".into(),
                            description: "Ultra-fast default".into(),
                            supported_efforts: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
                        },
                        ModelInfo {
                            id: "gemini-4-neon".into(),
                            name: "Gemini Neon".into(),
                            description: "Balanced reasoning".into(),
                            supported_efforts: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
                        },
                        ModelInfo {
                            id: "gemini-4-carbon".into(),
                            name: "Gemini Carbon".into(),
                            description: "Deep reasoning".into(),
                            supported_efforts: vec!["low".into(), "medium".into(), "high".into()],
                        },
                    ],
                    source: "live-acp".into(),
                },
                ProviderStatus {
                    kind: ProviderKind::Codex,
                    id: "codex".into(),
                    label: "OpenAI Codex".into(),
                    short_label: "Codex".into(),
                    command: "codex".into(),
                    installed: true,
                    signed_in: Some(true),
                    account_email: None,
                    executable_path: Some(r"%APPDATA%\npm\codex.cmd".into()),
                    protocol: "codex exec".into(),
                    login_command: "codex login".into(),
                    supports_effort: true,
                    effort_levels: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
                    supports_vision: true,
                    models: vec![ModelInfo {
                        id: "gpt-6.3-astra".into(),
                        name: "GPT-6.3-Astra".into(),
                        description: "OpenAI Codex flagship".into(),
                        supported_efforts: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
                    }],
                    source: "live-rpc".into(),
                },
                ProviderStatus {
                    kind: ProviderKind::Claude,
                    id: "claude".into(),
                    label: "Claude Code".into(),
                    short_label: "Claude".into(),
                    command: "claude".into(),
                    installed: true,
                    signed_in: Some(true),
                    account_email: None,
                    executable_path: Some(r"%APPDATA%\npm\claude.cmd".into()),
                    protocol: "stream-json".into(),
                    login_command: "claude auth login".into(),
                    supports_effort: true,
                    effort_levels: vec!["low".into(), "medium".into(), "high".into()],
                    supports_vision: true,
                    models: vec![ModelInfo {
                        id: "sonnet".into(),
                        name: "Claude Sonnet".into(),
                        description: "Fast Claude model".into(),
                        supported_efforts: vec!["low".into(), "medium".into(), "high".into()],
                    }],
                    source: "catalog".into(),
                },
            ],
            discovering_providers: false,
            test_results: vec![
                TestCaseResult {
                    name: "Live Calculator (57 * 8 = 456)".into(),
                    mode: TestMode::Live,
                    passed: true,
                    steps: 2,
                    duration_ms: 11720,
                    details: "Batched Clear + 57*8 + Enter, verified Display is 456 via UIA DOM.".into(),
                    run_id: Some(rid.clone()),
                },
                TestCaseResult {
                    name: "3-Word Mid-Flight Voice Steer (YouTube -> MrBeast)".into(),
                    mode: TestMode::Live,
                    passed: true,
                    steps: 3,
                    duration_ms: 16610,
                    details: "Steered mid-flight after 1.2s; Chromium UIA woke Dia.exe and navigated to @MrBeast/videos.".into(),
                    run_id: Some(rid.clone()),
                },
            ],
            test_running: false,
            cfg_snapshot: cfg,
        }
    }

    fn sync_from_live(&mut self) {
        let Some(ref deps) = self.deps else { return };
        let prior = self.runs.last().map(|r| r.run_id.clone());
        self.live_status = deps.harness.status();
        self.voice_ui = deps.voice.ui_state();
        self.runs = deps.harness.traces.latest_run().into_iter().collect();
        if self.selected_run_id.is_none() || self.live_status.running || self.runs.last().map(|r| &r.run_id) != prior.as_ref() {
            if let Some(last) = self.runs.last() {
                self.selected_run_id = Some(last.run_id.clone());
            }
        }
    }

    fn copy_text(&mut self, payload: &str, label: &str) {
        match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(payload.to_string())) {
            Ok(_) => self.toast = Some(format!("Copied {} to clipboard", label)),
            Err(e) => self.toast = Some(format!("Clipboard error: {}", e)),
        }
    }

    // Only Enter and Run commit the local draft. Edits and quick starts never steer a task.
    fn submit_goal(&mut self) {
        let Some(event) = self.take_goal() else { return };
        if let Some(deps) = &self.deps {
            deps.hub.send(event);
        }
        self.tab = ActiveTab::Timeline;
    }

    fn take_goal(&mut self) -> Option<SteerEvent> {
        let raw = self.goal_edit.text.trim();
        if raw.is_empty() {
            return None;
        }
        let event = SteerEvent::text_final(raw, raw.split_whitespace().count())
            .in_session(buadive_voice::next_session());
        self.goal_edit = TextEdit::new("");
        Some(event)
    }

    fn save_profile(&mut self) {
        use buadive_core::preferences::{Identity,Edit,update};
        let [first,last,dob,nickname]=self.profile_fields.each_ref().map(|e|e.text.trim().to_owned());
        let profile=Identity{first,last,dob,nickname};
        if let Err(msg)=profile.validate(){self.profile_error=Some(msg.into());return;}
        let result=update(Edit::Profile(profile));
        if result!="Profile saved." {self.profile_error=Some(result.to_owned());return;}
        self.profile_error=None;
        self.setup_page=Some(2);
    }

    fn requirements_ready(&self) -> bool {
        self.voice_ui.ready && self.installing.is_none() && self.setup_error.is_none()
    }

    fn finish_setup(&mut self, settings: bool) {
        if !self.requirements_ready() { self.setup_page=Some(2);return; }
        let path = welcome_marker();
        if let Err(err) = std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(path, "1")) {
            self.toast = Some(format!("Could not remember setup: {err}"));
        }
        self.setup_page = None;
        self.tab = if settings { ActiveTab::Models } else { ActiveTab::Home };
        self.settings_page = 0;
    }

    fn connect_provider(&mut self, kind: ProviderKind, installed: bool, logout: bool) {
        let (Some(deps), Some(handle)) = (self.deps.clone(), self.app_handle.clone()) else { return };
        if self.connecting.is_some() || deps.harness.status().running { return; }
        if logout && self.signout_confirm.as_ref() != Some(&kind) {
            self.signout_confirm = Some(kind.clone());
            self.connection_note = Some(if self.cfg_snapshot.account(&kind).is_none() {
                format!("Sign out of the shared {} CLI? This affects other apps using it.", kind.short_name())
            } else {
                format!("Sign out of this {} account?", kind.short_name())
            });
            return;
        }
        self.signout_confirm = None;
        self.logging_out = logout;
        self.discovery_version += 1;
        self.discovering_providers = false;
        self.connection_note = if kind == ProviderKind::Pi {
            Some("Use /login or /logout in Pi, then close the terminal.".into())
        } else { None };
        let id = self.cfg_snapshot.account_id(&kind);
        let engine = deps.harness.providers.for_account(id);
        self.connecting = Some(kind.clone());
        let onboarding = self.setup_page.is_some();
        deps.runtime.spawn(async move {
            engine.disconnect(&kind).await;
            let result = crate::dependencies::setup(&kind, installed, id, logout).await;
            engine.disconnect(&kind).await;
            let list = probe_all_providers(false).await;
            handle.update(move |s, _| {
                s.connecting = None;
                s.logging_out = false;
                s.providers = list;
                if result.is_ok() && installed { s.reset_session(); }
                if onboarding && result.is_ok() && s.setup_page.is_some() {
                    if s.providers.iter().any(|p| p.kind == kind && p.installed) {
                        s.choose_account(kind, id);
                    }
                }
                s.connection_note = match result {
                    Ok(_) if installed && !logout => {
                        s.prewarm_selected_provider();
                        s.trigger_provider_discovery(true);
                        None
                    }
                    other => Some(other.unwrap_or_else(|e| format!("{e:#}"))),
                };
            });
        });
    }

    fn install_voice(&mut self) {
        let (Some(deps),Some(handle))=(self.deps.clone(),self.app_handle.clone()) else{return};
        if self.installing.is_some(){return;}
        self.installing=Some(0);
        self.setup_error=None;
        let mut cfg=self.cfg_snapshot.voice.clone();
        let retry=self.voice_ui.last_error.is_some();
        deps.runtime.spawn(async move {
            let result=async {
                crate::dependencies::speech_runtime().await?;
                let progress=|percent| {handle.update(move |s,_| s.installing=Some(percent));};
                if let Some(dir)=crate::install::existing_runtime(){
                    crate::install::configure(&mut cfg,&dir);
                    let model=match buadive_core::find_moonshine_medium(){
                        Some(path) if !retry && std::fs::metadata(&path).is_ok_and(|m|m.len()>200_000_000)=>path,
                        _=>crate::install::download_moonshine_only(progress).await?.to_string_lossy().into_owned()
                    };
                    cfg.stt_model_path=model;
                }else{
                    let dir=crate::install::folder()?;
                    crate::install::download(&dir,progress).await?;
                    crate::install::configure(&mut cfg,&dir);
                }
                Ok::<_,anyhow::Error>(cfg)
            }.await;
            handle.update(move |s,_| {
                s.installing=None;
                match result {
                    Ok(cfg)=>{
                        s.cfg_snapshot.voice=cfg;
                        s.commit_config(true);
                        if let Some(d)=&s.deps{
                            s.voice_ui.ready=false;
                            s.voice_ui.last_error=None;
                            d.voice.reload(s.cfg_snapshot.voice.clone());
                        }
                    }
                    Err(e)=>{
                        tracing::warn!("Requirements failed: {e:#}");
                        s.setup_error=Some("Installation paused. Check your connection and available disk space, then retry.".into());
                    }
                }
            });
        });
    }

    fn store_note(&mut self) {
        use buadive_core::preferences::{update, Edit,profile};
        let value=self.preference_input.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if value.is_empty(){return;}
        self.toast=Some(update(Edit::Remember(value.clone())).into());
        if profile().read().notes.contains(&value) {self.preference_input=TextEdit::new("");}
    }

    fn test_current_byok(&mut self) {
        let (Some(deps), Some(handle)) = (self.deps.clone(), self.app_handle.clone()) else { return };
        if self.byok_testing { return; }
        self.commit_config(true);
        let kind = self.cfg_snapshot.provider.clone();
        let byok = self.cfg_snapshot.api().clone();
        let model = self.cfg_snapshot.model.clone();
        self.byok_testing = true;
        self.byok_test_status = None;
        deps.runtime.spawn(async move {
            let res = test_byok_connection(&kind, &byok, &model).await;
            handle.update(move |s, _| {
                s.byok_testing = false;
                match res {
                    Ok(msg) => {
                        s.byok_test_status = Some((true, msg.clone()));
                        s.toast = Some(msg);
                    }
                    Err(e) => {
                        let emsg = format!("{e:#}");
                        s.byok_test_status = Some((false, emsg.clone()));
                        s.toast = Some(emsg);
                    }
                }
            });
        });
    }

    fn start_recording_hotkey(&mut self) {
        self.recording_hotkey = !self.recording_hotkey;
        self.hotkey_error = None;
        if self.recording_hotkey {
            self.toast = Some("Press your new shortcut combination (Esc to cancel)".into());
        }
    }

    fn apply_recorded_hotkey(&mut self, chord: String) {
        self.recording_hotkey = false;
        self.hotkey_error = None;
        if self.deps.is_some() {
            if let Err(e) = crate::notch::rebind(&self.cfg_snapshot.hotkeys.toggle_notch, &chord) {
                let msg = e.to_string();
                self.hotkey_error = Some(msg.clone());
                self.toast = Some(msg);
                return;
            }
        }
        self.cfg_snapshot.hotkeys.toggle_notch = chord.clone();
        self.hotkey_edit = TextEdit::new(&chord);
        self.commit_config(true);
        self.toast = Some(format!("Shortcut updated · {}", chord));
    }

    fn prewarm_selected_provider(&self) {
        let Some(ref deps) = self.deps else { return };
        let providers = deps.harness.providers.for_account(self.cfg_snapshot.account_id(&self.cfg_snapshot.provider));
        let kind = self.cfg_snapshot.provider.clone();
        let model = self.cfg_snapshot.model.clone();
        let effort = self.cfg_snapshot.reasoning_effort;
        deps.runtime.spawn(async move {
            let _ = providers
                .warm_up_session(kind, &model, effort, buadive_agent::SYSTEM_PROMPT)
                .await;
        });
    }

    fn toggle_voice(&mut self) {
        if !self.voice_ui.ready {
            self.tab = ActiveTab::Models;
            self.settings_page = 1;
            return;
        }
        if let Some(ref deps) = self.deps {
            crate::notch::show_bar();
            deps.voice.toggle_listening();
            crate::notch::wake();
            self.voice_ui = deps.voice.ui_state();
        }
    }

    fn select_microphone(&mut self, device: Option<String>) {
        self.cfg_snapshot.voice.input_device = device.clone();
        if let Some(ref deps) = self.deps {
            deps.voice.set_input_device(device.clone());
            crate::notch::wake();
            self.voice_ui = deps.voice.ui_state();
        }
        self.commit_config(true);
        self.toast = Some(format!(
            "Microphone · {}",
            device.as_deref().unwrap_or("System default")
        ));
    }

    fn refresh_microphones(&mut self) {
        self.input_devices = list_input_devices();
        self.toast = Some(format!("Found {} microphone(s)", self.input_devices.len()));
    }

    fn stop_active(&mut self) {
        if let Some(ref deps) = self.deps {
            deps.hub.request_cancel();
            self.toast = Some("Stopped active task (mic still listening)".into());
        }
    }

    fn commit_config(&mut self, save_to_disk: bool) {
        self.cfg_snapshot.model = self.model_edit.text.trim().to_string();
        self.cfg_snapshot.normalize_model_variant();
        self.model_edit = TextEdit::new(&self.cfg_snapshot.model);
        self.cfg_snapshot.save_model();
        let api = self.cfg_snapshot.accounts.iter_mut()
            .find(|a| a.kind.is_byok() && a.kind == self.cfg_snapshot.provider && a.selected)
            .map_or(&mut self.cfg_snapshot.byok, |a| &mut a.api);
        api.openai_api_key = self.openai_key_edit.text.trim().to_string();
        api.openai_base_url = self.openai_url_edit.text.trim().to_string();
        api.anthropic_api_key = self.anthropic_key_edit.text.trim().to_string();
        api.anthropic_base_url = self.anthropic_url_edit.text.trim().to_string();
        api.gemini_api_key = self.gemini_key_edit.text.trim().to_string();
        api.gemini_base_url = self.gemini_url_edit.text.trim().to_string();

        if let Some(ref deps) = self.deps {
            *deps.config.write() = self.cfg_snapshot.clone();
        }
        if save_to_disk {
            match self.cfg_snapshot.save() {
                Ok(_) => self.toast = Some("Saved settings".into()),
                Err(e) => self.toast = Some(format!("Save error: {}", e)),
            }
        }
    }

    fn trigger_provider_discovery(&mut self, live: bool) {
        let Some(deps) = self.deps.clone() else { return };
        let Some(handle) = self.app_handle.clone() else { return };
        self.discovery_version += 1;
        let version = self.discovery_version;
        self.discovering_providers = true;
        if live {
            self.toast = Some("Probing installed CLIs via ACP / app-server...".into());
        }
        deps.runtime.spawn(async move {
            let list = probe_all_providers(live).await;
            handle.update(move |s, _| {
                if version != s.discovery_version { return; }
                s.providers = list;
                s.connection_note = None;
                s.discovering_providers = false;
                if live {
                    s.toast = Some("Discovered live subscription models".into());
                }
            });
        });
    }

    fn run_deterministic_sandbox(&mut self) {
        let Some(deps) = self.deps.clone() else { return };
        let Some(handle) = self.app_handle.clone() else { return };
        if self.test_running {
            return;
        }
        self.test_running = true;
        let cfg = deps.config.read().clone();
        let rt = deps.runtime.clone();
        rt.spawn(async move {
            let res = run_sandbox_deterministic_tests(&deps.harness, &cfg).await;
            handle.update(move |s, _| {
                s.test_results.extend(res);
                s.test_running = false;
            });
        });
    }

    fn run_single_test(&mut self, name: &'static str, goal: String, mode: TestMode) {
        let Some(deps) = self.deps.clone() else { return };
        let Some(handle) = self.app_handle.clone() else { return };
        if self.test_running {
            return;
        }
        self.test_running = true;
        let cfg = deps.config.read().clone();
        let rt = deps.runtime.clone();
        rt.spawn(async move {
            let res = run_test_case(&deps.harness, &cfg, name, goal, mode).await;
            handle.update(move |s, _| {
                s.test_results.push(res);
                s.test_running = false;
                s.sync_from_live();
            });
        });
    }
}

fn inter_style(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).tracking(size * buadive_cursor::typography::TRACKING)
}

fn suntap_kit() -> Kit {
    let mut k = rune_theme_opencode::kit(false).clone();
    let ty = &mut k.ty;
    for style in [&mut ty.ui, &mut ty.ui_medium, &mut ty.ui_compact, &mut ty.small,
        &mut ty.small_medium, &mut ty.body, &mut ty.body_medium, &mut ty.text_small,
        &mut ty.text_small_medium, &mut ty.text_xsmall, &mut ty.text_xsmall_medium, &mut ty.mono] {
        *style = inter_style(style.size, style.weight).lh(style.line_height);
    }
    k.c.page = bg_void();
    k.c.bg_base = bg_surface();
    k.c.bg_deep = bg_code();
    k.c.layer_01 = bg_surface();
    k.c.layer_02 = bg_elevated();
    k.c.layer_03 = bg_hover();
    k.c.layer_04 = Color::srgb(0xFFDD98);
    k.c.bg_button_neutral = bg_elevated();
    k.c.bg_contrast = honey();
    k.c.text_contrast = Color::srgb(0x35260F);
    k.c.icon_contrast = Color::srgb(0x35260F);
    k.c.border_muted = Color::srgb(0xECDDCA);
    k.c.border_base = border_subtle();
    k.c.border_strong = border_strong();
    k.c.border_focus = honey();
    k.c.text_base = text_primary();
    k.c.text_muted = text_muted();
    k.c.text_faint = text_dim();
    k.c.bg_accent = honey();
    k.c.text_accent = amber();
    k.c.icon_base = text_primary();
    k.c.icon_muted = text_muted();
    k.c.icon_accent = amber();
    k
}

fn welcome_marker() -> std::path::PathBuf {
    AppConfig::config_path().with_file_name("welcome-v3")
}

fn format_dob(edit:&mut TextEdit, last_len:&mut usize) {
    let digits:String=edit.text.chars().filter(char::is_ascii_digit).take(8).collect();
    let before=edit.text.bytes().take(edit.focus).filter(u8::is_ascii_digit).count().min(8);
    let deleting=edit.text.len()<*last_len;
    let mut display=String::new();
    let mut caret=0;
    for (i,ch) in digits.chars().enumerate() {
        display.push(ch);
        if (i==1 || i==3) && (i+1<digits.len() || !deleting) {display.push('/');}
        if i+1==before {caret=display.len();}
    }
    *last_len=display.len();
    if display!=edit.text {
        edit.amend_text(display);
        edit.anchor=caret;
        edit.focus=caret;
    }
}

#[test]
fn date_entry_inserts_separators_and_allows_backspacing(){
    let mut e=TextEdit::new("");
    let mut len=0;
    for (raw,want) in [("23","23/"),("23/11","23/11/"),("23/11","23/11"),("23/1","23/1"),
        ("23072002","23/07/2002"),("23-07-2002","23/07/2002"),("","")] {
        e.replace_text(raw);
        e.focus=raw.len();
        format_dob(&mut e,&mut len);
        assert_eq!(e.text,want);
        assert_eq!(e.focus,want.len());
    }
}

fn welcome(s: &CompanionState, page: usize) -> El {
    let mut theme = suntap_kit();
    let ink = Color::srgb(0x312516);
    let muted = Color::srgb(0x71634F);
    let honey = Color::srgb(0xFFB42E);
    let ivory = Color::srgb(0xFFFCF5);
    theme.c.text_base = ink;
    theme.c.text_muted = muted;
    theme.c.bg_contrast = honey;
    theme.c.text_contrast = ink;
    theme.c.bg_button_neutral = Color::srgb(0xFFF0D5);
    let k = &theme;
    let title = |t: &str| text(t.to_owned()).font(inter_style(40.,660.).lh(49.)).color(ink);
    let note = |t: &str| text(t.to_owned()).font(inter_style(15.,430.).lh(23.)).color(muted).w(410.).wrap();
    let tip = |t: &str| text(t.to_owned()).font(inter_style(12.,480.).lh(18.)).color(muted).w(410.).wrap();
    let next = |t: &'static str, key: &'static str, step| row().key(key).h(46.).px(22.).center()
        .radius(23.).fill(honey).hover(Color::srgb(0xFFA819)).role("button").label(t)
        .on_press(move |s: &mut CompanionState| if step == 4 {s.finish_setup(false)} else if step==2 {s.save_profile()} else {s.setup_page=Some(step)})
        .child(text(t).font(inter_style(15.,620.)).color(ink));
    let mut steps = row().items_center().gap(10.);
    for (i, name) in ["Welcome","Profile","Voice","Model"].iter().enumerate() {
        if i!=0 {steps=steps.child(el().size(28.,1.).fill(Color::srgb(0xEEDBB9)));}
        steps=steps.child(row().gap(7.).items_center()
            .child(row().size(24.,24.).radius(12.).center().fill(if page==i {honey} else {Color::srgb(0xF6ECD8)})
                .child(text((i+1).to_string()).font(inter_style(12.,600.)).color(ink)))
            .child(text(*name).font(inter_style(13.,540.)).color(if page==i {ink} else {muted})));
    }
    let mut content = col().w(428.).gap(18.);
    let key = &s.cfg_snapshot.hotkeys.toggle_notch;
    match page {
        0 => {
            let example = |label: &'static str, txt: &str| row().gap(12.).items_center()
                .child(row().size(64.,28.).radius(8.).center().fill(Color::srgb(0xFFF0D0))
                    .child(text(label).font(inter_style(12.,600.)).color(Color::srgb(0x874108))))
                .child(text(txt.to_owned()).font(inter_style(14.,490.)).color(ink));
            content=content.child(col().gap(1.).child(title("Meet SunTap Beta.")).child(title("Just say the word.")))
                .child(note("Click Mic to speak or Type to write a command. Click the SunTap logo to open the app anytime."))
                .child(col().gap(10.).child(example("Press",key)).child(example("Say","“Open Calculator.”"))
                    .child(example("Teach","“Remember that I prefer jazz.”")))
                .child(row().child(next("Get started    →","intro-go",1)));
        }
        1 => {
            let field=|i:usize,label:&'static str,hint:&'static str,width:f32| col().w(width).gap(5.)
                .child(text(label).font(inter_style(13.,560.)).color(ink))
                .child(TextInput::new(&s.profile_fields[i]).width(Some(width)).height(37.)
                    .placeholder(hint).on_edit(move |s:&mut CompanionState| &mut s.profile_fields[i])
                    .on_change(move |s:&mut CompanionState,_| {
                        s.profile_error=None;
                        if i==2 { format_dob(&mut s.profile_fields[2],&mut s.dob_previous_len); }
                    }).build(k).label(label).key(format!("profile-{i}")));
            content=content.child(title("A little about you."))
                .child(row().gap(14.).child(field(0,"First name","First name",198.)).child(field(1,"Last name","Last name",198.)))
                .child(field(2,"Date of birth","DD/MM/YYYY",410.))
                .child(field(3,"What should I call you?","Your preferred name",410.))
                .child(tip("All fields are optional. Your profile is stored locally. Only your preferred name is included in model requests."));
            if let Some(err)=&s.profile_error {
                content=content.child(text(err.clone()).color(Color::srgb(0xA63012)).font(inter_style(13.,500.)).wrap().w(410.));
            }
            content=content.child(row().child(next("Save and continue    →","save-profile",2)));
        }
        2 => {
            content=content.child(title("Find your voice."))
                .child(note(&format!("Press {key} to turn your mic on or off. Your speech is transcribed on this PC.")))
                .child(voice_setup(s,k))
                .child(tip("Commands, saved preferences and screen context can go to your selected model. SunTap speaks short updates locally. You can turn them off in Voice settings."))
                .child(if s.requirements_ready() {row().child(next("Continue    →","voice-next",3))} else {el()});
        }
        _ => {
            let mut choices = row().gap(10.).items_center();
            for provider in s.providers.iter().filter(|p| matches!(p.kind, ProviderKind::Antigravity | ProviderKind::Codex)) {
                choices = choices.child(provider_button(s, provider, k, "welcome"));
            }
            content=content.child(title("Pick your model."))
                .child(note("Sign in with a provider or choose a different model in Settings. Use Stop on the bar to end a task."))
                .child(tip(&format!("Selected   /   {}", s.cfg_snapshot.model_pill_label())))
                .child(choices)
                .child(tip(s.connection_note.as_deref().unwrap_or("Install sets up the provider’s command line tools. Sign in with your own account.")))
                .child(row().gap(12.).items_center().child(next("Open SunTap Beta    →","finish",4))
                    .child(Button::new("Choose model").variant(ButtonVariant::GhostMuted).control_size(ControlSize::Large)
                        .on_press(|s: &mut CompanionState| s.finish_setup(true)).build(k).key("choose-model")));
        }
    }
    col().w_full().h_full().fill(ivory)
        .child(row().w_full().h(76.).px(36.).justify_between().items_center()
            .child(Button::new("Back").variant(ButtonVariant::GhostMuted).disabled(page==0)
                .on_press(move |s: &mut CompanionState| s.setup_page=Some(page.saturating_sub(1))).build(k).key("intro-back").opacity(if page==0 {0.} else {1.}))
            .child(steps)
            .child(Button::new("Skip setup").disabled(!s.requirements_ready()).variant(ButtonVariant::GhostMuted)
                .on_press(|s: &mut CompanionState| s.finish_setup(false)).build(k).key("intro-skip")))
        .child(row().grow(1.).w_full().gap(60.).pb(44.).center().child(content)
            .child(el().size(400.,460.).clip_rounded(32.).child(crate::art::sunrise()))
            .scroll(ScrollSpec::default()))
}

fn build_custom_titlebar(s: &CompanionState) -> El {
    let light = s.setup_page.is_some();
    let chrome = if light { Color::srgb(0xFFFCF5) } else { bg_void() };
    let ink = if light { Color::srgb(0x554123) } else { text_muted() };
    let hover = if light { Color::srgb(0xFFF0D5) } else { bg_hover() };
    let win_btn = |key: &'static str, ic: &'static Icon, hover_bg: Color, label: &'static str| {
        row()
            .key(key)
            .w(42.0)
            .h(34.0)
            .center()
            .fill(Color::TRANSPARENT)
            .hover(hover_bg)
            .role("button")
            .label(label)
            .child(icon(ic, 12.5).color(ink))
    };

    let status_pill = if s.recording_hotkey {
        row()
            .px(8.0)
            .py(2.0)
            .radius(5.0)
            .fill(selected_bg())
            .border(1.0, honey())
            .child(
                text("Recording shortcut · Press keys (Esc to cancel)")
                    .font(inter_style(10.5, 500.0).lh(13.0))
                    .color(text_primary()),
            )
    } else {
        el()
    };

    row()
        .key("custom-titlebar")
        .w_full()
        .h(34.0)
        .fill(chrome)
        .border_sides([0.0, 0.0, 1.0, 0.0], if light {chrome} else {border_subtle()})
        .items_center()
        .child(
            row()
                .grow(1.0)
                .h_full()
                .px(12.0)
                .gap(8.0)
                .items_center()
                .window_drag()
                .child(logo(16.0))
                .child(
                    text("SunTap Beta")
                        .font(inter_style(11.5, 550.0).lh(14.0))
                        .color(ink),
                )
                .child(el().w(8.0))
                .child(status_pill)
                .child(el().grow(1.0)),
        )
        .child(
            win_btn("win-min", &ICON_WIN_MIN, hover, "Minimize")
                .on_press(|_: &mut CompanionState, tx: &mut Tx| tx.minimize()),
        )
        .child(
            win_btn("win-max", &ICON_WIN_MAX, hover, "Maximize")
                .on_press(|_: &mut CompanionState, tx: &mut Tx| tx.toggle_maximized()),
        )
        .child(
            win_btn("win-close", &ICON_WIN_CLOSE, Color::srgb(0xB91C1C), "Close to floating bar")
                .on_press(|_: &mut CompanionState, tx: &mut Tx| tx.close_window()),
        )
}

pub fn view(s: &CompanionState, _cx: &mut Cx<CompanionState>) -> El {
    let k = suntap_kit();

    let inner = if let Some(page) = s.setup_page {
        welcome(s, page)
    } else if !s.requirements_ready() {
        col()
            .w_full()
            .grow(1.)
            .center()
            .gap(16.)
            .child(logo(68.))
            .child(voice_setup(s, &k))
    } else {
        let page = match s.tab {
            ActiveTab::Home => dashboard(s, &k),
            ActiveTab::Timeline | ActiveTab::Tests => build_timeline_pane(s, &k),
            ActiveTab::Memory => memory_pane(s, &k),
            ActiveTab::Models => build_models_pane(s, &k),
        };
        col()
            .w_full()
            .grow(1.)
            .min_h(0.)
            .shrink()
            .child(navigation(s))
            .child(page.grow(1.).min_h(0.).shrink())
    };

    col()
        .w_full()
        .h_full()
        .fill(bg_void())
        .child(build_custom_titlebar(s))
        .child(inner.grow(1.0).shrink().min_h(0.0))
}

fn navigation(s: &CompanionState) -> El {
    let mut nav = row()
        .w_full()
        .items_center()
        .px(26.)
        .py(12.)
        .gap(5.)
        .fill(bg_surface())
        .border_sides([0., 0., 1., 0.], border_subtle());
    for (id, title, ic, tab) in [
        ("nav-home", "Home", &ICON_HOME, ActiveTab::Home),
        ("nav-timeline", "Activity", &ICON_TIMELINE, ActiveTab::Timeline),
        ("nav-memory", "Memory", &ICON_MEMORY, ActiveTab::Memory),
        ("nav-models", "Settings", &ICON_MODELS, ActiveTab::Models),
    ] {
        let selected = s.tab == tab;
        let ink = if selected { text_primary() } else { text_muted() };
        nav = nav.child(
            row()
                .key(id)
                .role("button")
                .label(title)
                .items_center()
                .gap(8.)
                .px(14.)
                .h(36.)
                .radius(18.)
                .fill(if selected {
                    selected_bg()
                } else {
                    Color::TRANSPARENT
                })
                .hover(bg_hover())
                .on_press(move |s: &mut CompanionState| s.tab = tab)
                .child(icon(ic, 16.).color(ink))
                .child(
                    text(title)
                        .font(inter_style(13.5, if selected { 650. } else { 510. }))
                        .color(ink),
                ),
        );
    }
    nav.child(el().grow(1.))
        .child(
            row()
                .key("model-link")
                .role("button")
                .label("Choose model")
                .items_center()
                .gap(9.)
                .px(12.)
                .h(34.)
                .min_w(0.)
                .shrink()
                .radius(10.)
                .hover(bg_hover())
                .on_press(|s: &mut CompanionState| {
                    s.tab = ActiveTab::Models;
                    s.settings_page = 0;
                })
                .child(el().size(7., 7.).radius(4.).fill(honey()))
                .child(
                    text(s.cfg_snapshot.model_effort_label())
                        .truncate()
                        .min_w(0.)
                        .shrink()
                        .font(inter_style(12., 550.))
                        .color(text_muted()),
                ),
        )
        .child(
            row()
                .key("footer-hotkey-recorder")
                .role("button")
                .label("Change voice shortcut")
                .px(12.)
                .h(34.)
                .gap(7.)
                .radius(11.)
                .fill(bg_code())
                .border(1., border_subtle())
                .hover(bg_hover())
                .items_center()
                .on_press(|s: &mut CompanionState| s.start_recording_hotkey())
                .child(icon(&ICON_MIC, 15.).color(amber()))
                .child(
                    text(if s.recording_hotkey {
                        "Press keys…".to_owned()
                    } else {
                        s.cfg_snapshot.hotkeys.toggle_notch.clone()
                    })
                    .font(inter_style(12., 535.))
                    .color(text_primary()),
                ),
        )
}

fn dashboard(s: &CompanionState, k: &Kit) -> El {
    use chrono::{Local, Timelike};
    let now = Local::now();
    let period = match now.hour() {
        5..=11 => "morning",
        12..=16 => "afternoon",
        _ => "evening",
    };
    let nick = if s.deps.is_some() {
        buadive_core::preferences::profile()
            .read()
            .identity
            .nickname
            .clone()
    } else {
        String::new()
    };
    let greeting = if nick.trim().is_empty() {
        format!("Good {period}.")
    } else {
        format!("Good {period}, {nick}.")
    };
    let hero = el().w_full().clip_rounded(24.).child(
        crate::art::daybreak().child(
            col()
                .px(36.)
                .h_full()
                .justify_center()
                .gap(10.)
                .w(500.)
                .shrink()
                .min_w(0.)
                .child(
                    text(now.format("%A  ·  %B %-d").to_string().to_uppercase())
                        .font(inter_style(12., 680.).lh(18.))
                        .color(amber()),
                )
                .child(
                    text(greeting)
                        .truncate()
                        .font(inter_style(36., 665.).lh(48.))
                        .color(text_primary()),
                )
                .child(
                    text("Give SunTap a task by voice or text.")
                        .font(inter_style(16., 465.).lh(22.))
                        .color(text_muted()),
                ),
        ),
    );
    let mut actions = row().w_full().gap(16.);
    for (id, label, task, ic, tint, ink) in [
        (
            "open",
            "Launch an app",
            "Open Calculator",
            &ICON_MODELS,
            0xFFF0CB,
            0x984D02,
        ),
        (
            "search",
            "Find something online",
            "Search the web for ",
            &ICON_SEARCH,
            0xFEE2D5,
            0xAC4525,
        ),
        (
            "teach",
            "Teach a preference",
            "Remember that ",
            &ICON_MEMORY,
            0xDDEFE4,
            0x28624A,
        ),
    ] {
        actions = actions.child(
            col()
                .key(id)
                .role("button")
                .label(label)
                .grow(1.)
                .shrink()
                .min_w(0.)
                .px(19.)
                .py(17.)
                .gap(10.)
                .radius(18.)
                .fill(bg_surface())
                .border(1., border_subtle())
                .hover(bg_hover())
                .on_press(move |s: &mut CompanionState| {
                    s.goal_edit = TextEdit::new(task);
                    s.goal_edit.focus = task.len();
                    s.goal_edit.anchor = task.len();
                })
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            row()
                                .size(35., 35.)
                                .center()
                                .radius(11.)
                                .fill(Color::srgb(tint))
                                .child(icon(ic, 18.).color(Color::srgb(ink))),
                        )
                        .child(text("↗").font(inter_style(19., 500.)).color(text_dim())),
                )
                .child(
                    text(label)
                        .font(inter_style(16., 610.))
                        .color(text_primary())
                        .truncate(),
                )
                .child(
                    text(format!("{}{}", task, if id == "open" { "" } else { "…" }))
                        .truncate()
                        .font(inter_style(13., 450.))
                        .color(text_muted()),
                ),
        );
    }
    col()
        .w_full()
        .px(38.)
        .py(26.)
        .gap(19.)
        .scroll(ScrollSpec::default())
        .child(hero)
        .child(build_top_composer(s, k))
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    text("Quick starts")
                        .font(inter_style(20., 620.))
                        .color(text_primary()),
                )
                .child(
                    Button::new("Getting started")
                        .variant(ButtonVariant::GhostMuted)
                        .on_press(|s: &mut CompanionState| s.setup_page = Some(0))
                        .build(k)
                        .key("show-setup"),
                ),
        )
        .child(actions)
}

fn memory_pane(s: &CompanionState, k: &Kit) -> El {
    use buadive_core::preferences::{profile, update, Edit};
    let prefs = if s.deps.is_some() { profile().read().clone() } else { Default::default() };
    let editor=TextInput::new(&s.preference_input).width(None).height(40.)
        .placeholder("I prefer short, simple answers")
        .on_edit(|s:&mut CompanionState| &mut s.preference_input)
        .on_submit(|s:&mut CompanionState,_|s.store_note()).build(k).label("New preference").key("new-preference");
    let mut notes = col().w_full().gap(14.)
        .child(row().w_full().items_center().gap(10.)
            .child(el().grow(1.).shrink().min_w(0.).child(editor))
            .child(Button::new("Save preference").variant(ButtonVariant::Contrast).control_size(ControlSize::Large)
                .disabled(s.preference_input.text.trim().is_empty()).on_press(|s:&mut CompanionState|s.store_note()).build(k).key("save-pref")))
        .child(field_label("You can also say “I prefer…” or “From now on…” to teach SunTap a preference."));
    if prefs.notes.is_empty() {
        notes = notes.child(row().w_full().h(90.).radius(14.).fill(bg_code()).center().gap(12.)
            .child(icon(&ICON_MEMORY,20.).color(amber()))
            .child(text("Your saved preferences will appear here.").font(inter_style(14.,480.)).color(text_muted())));
    }
    for (i,note) in prefs.notes.into_iter().enumerate() {
        notes = notes.child(row().w_full().gap(12.).items_center()
            .child(text(note.clone()).grow(1.).min_w(0.).shrink().wrap().font(inter_style(14.,490.)).color(text_primary()))
            .child(Button::new("Forget").variant(ButtonVariant::Neutral)
                .on_press(move |s: &mut CompanionState| s.toast=Some(update(Edit::Forget(note.clone())).into()))
                .build(k).key(format!("forget-{i}"))));
    }
    let name=if prefs.identity.nickname.is_empty() {"Your profile".to_string()} else {prefs.identity.nickname};
    let mut body=col().w_full().gap(20.).px(32.).py(28.)
        .child(col().gap(6.).child(text("Memory").font(inter_style(29.,655.)).color(text_primary()))
            .child(text("Choose what SunTap remembers across tasks.").font(inter_style(14.,450.)).color(text_muted())))
        .child(row().w_full().items_center().gap(16.).px(20.).py(17.).radius(20.).fill(Color::srgb(0xFFF0CD))
            .child(row().size(54.,54.).radius(27.).center().fill(bg_void()).child(logo(38.)))
            .child(col().grow(1.).min_w(0.).shrink().gap(4.)
                .child(text(name).font(inter_style(18.,610.)).color(text_primary()).truncate())
                .child(field_label("Only your preferred name is shared from this profile.")))
            .child(Button::new("Edit profile").variant(ButtonVariant::Neutral).control_size(ControlSize::Large)
                .on_press(|s:&mut CompanionState| s.setup_page=Some(1)).build(k).key("edit-profile")))
        .child(section_card("Preferences",notes))
        .child(field_label("Saved on this PC and shared with your selected model when you give it a task. Keep secrets out."));
    if let Some(msg)=&s.toast {body=body.child(field_label(msg));}
    body.grow(1.).min_h(0.).shrink().scroll(ScrollSpec::default())
}

fn build_top_composer(s: &CompanionState, k: &Kit) -> El {
    let run_skin = ButtonSkin::for_variant(k, ButtonVariant::Contrast)
        .fill(honey())
        .ink(Color::srgb(0x35260F))
        .icon(Color::srgb(0x35260F));

    let mic_skin = if s.voice_ui.listening {
        ButtonSkin::for_variant(k, ButtonVariant::Contrast)
            .fill(selected_bg())
            .ink(text_primary())
            .icon(text_primary())
            .ring(Some((1.0, text_primary())))
    } else {
        ButtonSkin::for_variant(k, ButtonVariant::Neutral)
            .fill(bg_elevated())
            .ink(text_primary())
            .icon(text_muted())
            .ring(Some((1.0, border_subtle())))
    };

    let input = TextInput::new(&s.goal_edit)
        .width(None)
        .height(36.0)
        .placeholder("Type a task, then press Enter or Run…")
        .on_edit(|s: &mut CompanionState| &mut s.goal_edit)
        .on_submit(|s: &mut CompanionState, _| s.submit_goal())
        .build(k)
        .label("Command prompt");

    let run_btn = Button::new("Run")
        .control_size(ControlSize::Large)
        .skin(run_skin)
        .on_press(|s: &mut CompanionState| s.submit_goal())
        .build(k)
        .key("btn-run");

    let mic_btn = Button::new(if s.voice_ui.listening { "Listening" } else { "Voice" })
        .icon(&ICON_MIC)
        .control_size(ControlSize::Large)
        .skin(mic_skin)
        .on_press(|s: &mut CompanionState| s.toggle_voice())
        .build(k)
        .key("btn-voice");

    let mut top_row = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(el().grow(1.0).shrink().min_w(0.0).child(input))
        .child(mic_btn)
        .child(run_btn);

    if s.live_status.running {
        let stop_btn = Button::new("Stop")
            .icon(&ICON_STOP)
            .variant(ButtonVariant::Contrast)
            .control_size(ControlSize::Large)
            .on_press(|s: &mut CompanionState| s.stop_active())
            .build(k)
            .key("btn-stop");
        top_row = top_row.child(stop_btn);
    }

    let message = if s.live_status.running { Some(&s.live_status.status_text) }
        else if !s.voice_ui.partial_transcript.is_empty() { Some(&s.voice_ui.partial_transcript) }
        else { s.toast.as_ref() };
    let mut panel = col().w_full().gap(8.);
    if s.live_status.running && !s.live_status.thinking_text.is_empty() {
        panel = panel.child(text(format!("Thinking  ·  {}", s.live_status.thinking_text))
            .font(inter_style(13., 500.)).color(text_primary()).truncate());
    }
    if let Some(msg) = message {
        panel = panel.child(text(msg.clone()).font(inter_style(12., 450.)).color(text_muted()).truncate());
    }
    panel.child(top_row.px(12.).py(12.).fill(bg_surface()).radius(18.).border(1.,border_strong()))
}

fn build_timeline_pane(s: &CompanionState, k: &Kit) -> El {
    let selected = s
        .selected_run_id
        .as_deref()
        .and_then(|id| s.runs.iter().find(|r| r.run_id == id))
        .or_else(|| s.runs.last());

    let page = col()
        .w_full()
        .px(34.)
        .py(22.)
        .gap(16.)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    text("Activity")
                        .font(inter_style(27., 655.))
                        .color(text_primary()),
                )
                .child(field_label("Latest task")),
        )
        .child(build_top_composer(s, k));
    let Some(run) = selected else {
        return page.child(
            col()
                .grow(1.)
                .center()
                .gap(12.)
                .child(icon(&ICON_TIMELINE, 28.).color(amber()))
                .child(
                    text("No activity yet")
                        .font(inter_style(21., 610.))
                        .color(text_primary()),
                )
                .child(field_label("Start a task to follow its steps here.")),
        );
    };

    let run_id = run.run_id.clone();
    let json_id = run_id.clone();
    let state = match run.success {
        Some(true) => "Completed",
        Some(false) => "Stopped",
        None => "Running",
    };
    let is_latest = s.runs.last().is_some_and(|l| l.run_id == run.run_id);
    let shown_model = if !is_latest {
        run.model.clone()
    } else if run.model != s.cfg_snapshot.model {
        format!(
            "{} (next: {})",
            short_model(&run.model),
            s.cfg_snapshot.model_display_name()
        )
    } else {
        s.cfg_snapshot.model_display_name()
    };
    let header = row()
        .w_full()
        .px(21.)
        .py(17.)
        .gap(8.)
        .items_center()
        .radius(18.)
        .fill(bg_sidebar())
        .child(
            col()
                .grow(1.)
                .shrink()
                .min_w(0.)
                .gap(6.)
                .child(
                    text(run.goal.clone())
                        .font(inter_style(20., 600.).lh(26.))
                        .color(text_primary())
                        .truncate(),
                )
                .child(
                    text(format!(
                        "{}   ·   {}   ·   {:.2} s",
                        state,
                        shown_model,
                        run.total_ms.unwrap_or(0) as f64 / 1000.
                    ))
                    .font(inter_style(12., 450.))
                    .color(text_dim()),
                ),
        )
        .child(
            Button::new(if s.details { "Summary" } else { "Details" })
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut CompanionState| s.details = !s.details)
                .build(k)
                .key("details"),
        )
        .child(
            Button::new("Copy")
                .icon(&ICON_COPY)
                .variant(ButtonVariant::GhostMuted)
                .on_press(move |s: &mut CompanionState| {
                    if let Some(r) = s.runs.iter().find(|r| r.run_id == run_id) {
                        s.copy_text(&r.to_markdown(), "Markdown");
                    }
                })
                .build(k)
                .key("copy-md"),
        )
        .child(
            Button::new("JSON")
                .variant(ButtonVariant::GhostMuted)
                .on_press(move |s: &mut CompanionState| {
                    if let Some(r) = s.runs.iter().find(|r| r.run_id == json_id) {
                        s.copy_text(&r.to_json_pretty(), "JSON");
                    }
                })
                .build(k)
                .key("copy-json"),
        );

    let mut feed = col().w_full().gap(10.);
    for (idx, ev) in run.events.iter().enumerate().rev() {
        if !s.details {
            let (label, body) = match ev.kind {
                TraceEventKind::RunStarted => ("You", ev.content.trim_start_matches("Goal: ")),
                TraceEventKind::ContextHandoff => ("Handoff", ev.content.as_str()),
                TraceEventKind::WordSteer => (
                    "Update",
                    ev.content
                        .split(" | New:")
                        .next()
                        .unwrap_or_default()
                        .trim_start_matches("Full: ")
                        .trim_matches('"'),
                ),
                TraceEventKind::ModelThought if ev.title == "Plan Thought" => {
                    ("Thinking", ev.content.as_str())
                }
                TraceEventKind::ToolResult if ev.content.starts_with("Screenshot captured (") => {
                    ("Screen", "Captured the screen to check the current window.")
                }
                TraceEventKind::ToolResult
                    if ev.content.starts_with("Monitored screen for new message/change") =>
                {
                    ("Screen", "Watched for changes in the window.")
                }
                TraceEventKind::ToolResult => ("Action", ev.content.as_str()),
                TraceEventKind::Error => ("Error", ev.content.as_str()),
                TraceEventKind::RunCompleted => ("Done", ev.content.as_str()),
                TraceEventKind::RunCancelled => ("Stopped", ev.content.as_str()),
                _ => continue,
            };
            let (tint, ink) = match label {
                "Done" => (0xE2F3E7, 0x235A3D),
                "Error" | "Stopped" => (0xFFE6DB, 0x993314),
                "Thinking" => (0xE9E9FF, 0x524591),
                "Action" => (0xFFF0C7, 0x8C4905),
                _ => (0xF4EEE4, 0x59452B),
            };
            let mut item = row()
                .w_full()
                .gap(16.)
                .px(18.)
                .py(15.)
                .radius(15.)
                .fill(bg_surface())
                .border(1., border_subtle())
                .child(
                    row()
                        .w(84.)
                        .h(27.)
                        .center()
                        .radius(9.)
                        .fill(Color::srgb(tint))
                        .child(text(label).font(inter_style(12., 610.)).color(Color::srgb(ink))),
                )
                .child(
                    text(body.to_owned())
                        .grow(1.)
                        .shrink()
                        .min_w(0.)
                        .wrap()
                        .font(inter_style(14., 450.).lh(23.))
                        .color(text_primary()),
                );
            if let Some(ms) = ev.duration_ms.filter(|_| label != "Done") {
                item = item.child(
                    text(if ms >= 1000 {
                        format!("{:.1} s", ms as f64 / 1000.)
                    } else {
                        format!("{ms} ms")
                    })
                    .font(inter_style(11., 450.).lh(21.))
                    .color(text_dim()),
                );
            }
            feed = feed.child(item);
            continue;
        }
        let (accent, tag) = match ev.kind {
            TraceEventKind::ContextHandoff => (text_primary(), "HANDOFF"),
            TraceEventKind::WordSteer | TraceEventKind::UserUtterance => (text_primary(), "3-WORD STEER"),
            TraceEventKind::DomChangeSteer => (text_primary(), "DOM EVENT"),
            TraceEventKind::DomSnapshot => (text_muted(), "UIA DOM"),
            TraceEventKind::ModelThought => (text_primary(), "THOUGHT"),
            TraceEventKind::ToolCall => (text_primary(), "TOOL CALL"),
            TraceEventKind::ToolResult => (text_primary(), "RESULT"),
            TraceEventKind::Error => (text_primary(), "ERROR"),
            TraceEventKind::RunCompleted => (text_primary(), "COMPLETED"),
            TraceEventKind::RunCancelled => (text_primary(), "CANCELLED"),
            _ => (text_muted(), "INFO"),
        };

        let event_id = ev.id.clone();
        let copy_lbl = format!("Step {} {}", ev.step, tag);
        let time_str = ev.timestamp.format("%H:%M:%S%.3f").to_string();

        let mut card_inner = col()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .px(14.0)
            .py(11.0)
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .child(pill_badge(&format!("S{} · {}", ev.step, tag), accent))
                    .child(
                        text(ev.title.clone())
                            .font(inter_style(13.0, 600.0).lh(17.0))
                            .color(text_primary())
                            .truncate()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0),
                    )
                    .child(
                        text(match ev.duration_ms {
                            Some(ms) => format!("{}ms · {}", ms, time_str),
                            None => time_str,
                        })
                        .font(inter_style(11.0, 400.0).lh(14.0))
                        .color(text_dim()),
                    )
                    .child(
                        Button::new("Copy")
                            .variant(ButtonVariant::GhostMuted)
                            .control_size(ControlSize::Small)
                            .on_press(move |s: &mut CompanionState| {
                                if let Some(ev) = s.runs.iter().flat_map(|r| &r.events).find(|e| e.id == event_id) {
                                    s.copy_text(&ev.to_markdown(), &copy_lbl);
                                }
                            })
                            .build(k)
                            .key(format!("copy-ev-{idx}")),
                    ),
            );

        if let Some(ref args) = ev.tool_args {
            let pretty = serde_json::to_string_pretty(args).unwrap_or_default();
            card_inner = card_inner.child(code_block(&pretty, text_primary()));
        }

        if !ev.content.trim().is_empty() {
            let is_code = matches!(
                ev.kind,
                TraceEventKind::DomSnapshot | TraceEventKind::DomChangeSteer
            );
            if is_code {
                card_inner = card_inner.child(code_block(ev.content.trim(), text_muted()));
            } else {
                card_inner = card_inner.child(
                    text(ev.content.trim().to_string())
                        .font(inter_style(12.5, 400.0).lh(18.0))
                        .color(text_primary().alpha(0.9))
                        .wrap(),
                );
            }
        }

        let card = row()
            .key(format!("ev-card-{}", ev.id))
            .w_full()
            .radius(9.0)
            .fill(bg_surface())
            .border(1.0, border_subtle())
            .clip_rounded(9.0)
            .child(card_inner);

        feed = feed.child(card);
    }

    page
        .child(header)
        .child(
            feed.grow(1.0)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec::default()),
        )
}

fn provider_button(s: &CompanionState, p: &ProviderStatus, k: &Kit, prefix: &str) -> El {
    let kind = p.kind.clone();
    if kind.is_byok() {
        let pk = kind.clone();
        return Button::new("Configure API")
            .variant(ButtonVariant::Neutral)
            .on_press(move |s: &mut CompanionState| {
                let id = s.cfg_snapshot.account_id(&pk);
                s.choose_account(pk.clone(), id);
                s.settings_page = 0;
            })
            .build(k)
            .key(format!("{prefix}-{}", p.id));
    }
    let installed = p.installed;
    let is_signed_in = p.signed_in == Some(true);
    let verb = if s.connecting.as_ref() == Some(&kind) {
        if s.logging_out { "Signing out…" } else if installed { "Signing in…" } else { "Installing…" }
    } else if is_signed_in {
        "Signed in"
    } else if installed {
        "Sign in"
    } else if crate::dependencies::package(&kind).is_some() {
        "Install"
    } else {
        "Setup guide"
    };
    let label = if prefix == "welcome" {
        format!("{verb}  ·  {}", kind.short_name())
    } else {
        verb.to_string()
    };
    Button::new(label)
        .variant(if is_signed_in { ButtonVariant::GhostMuted } else { ButtonVariant::Neutral })
        .disabled(is_signed_in || s.connecting.is_some() || s.discovering_providers || s.live_status.running)
        .on_press(move |s: &mut CompanionState| s.connect_provider(kind.clone(), installed, false))
        .build(k)
        .key(format!("{prefix}-{}", p.id))
}

fn voice_setup(s:&CompanionState,k:&Kit)->El {
    let label=|message:&str| text(message.to_owned()).font(inter_style(14.,530.).lh(21.)).color(text_primary()).w(390.).wrap();
    let panel=col().w(412.).gap(10.).px(10.).py(8.);
    if s.requirements_ready(){
        return panel.child(row().items_center().gap(9.)
            .child(el().size(9.,9.).radius(5.).fill(Color::srgb(0x418753)))
            .child(label("Voice recognition is ready on this PC.")));
    }
    if s.installing.is_none() && (s.setup_error.is_some() || s.voice_ui.last_error.is_some()){
        return panel.child(label(s.setup_error.as_deref().unwrap_or("Voice setup couldn't finish. Please retry.")))
            .child(Button::new("Retry installation").variant(ButtonVariant::Contrast)
                .on_press(|s:&mut CompanionState|s.install_voice()).build(k).key("install-voice"));
    }
    let percent=s.installing.unwrap_or(0);
    panel.child(label("Installing requirements…"))
        .child(row().w(380.).h(6.).radius(3.).fill(Color::srgb(0xF6E5C9))
            .child(el().w(3.8*percent.max(2) as f32).h(6.).radius(3.).fill(Color::srgb(0xFFAC20))))
}

fn build_models_pane(s: &CompanionState, k: &Kit) -> El {
    let active_provider = s.providers.iter().find(|p| p.kind == s.cfg_snapshot.provider);
    let provider_models: Vec<ModelInfo> = active_provider
        .map(|p| p.models.clone())
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| fallback_models(&s.cfg_snapshot.provider));
    let supported_efforts: Vec<ReasoningEffort> = if s.cfg_snapshot.provider.is_byok() {
        Vec::new()
    } else {
        provider_models
            .iter()
            .find(|m| m.id == s.cfg_snapshot.model)
            .map(|m| {
                m.supported_efforts
                    .iter()
                    .filter_map(|e| ReasoningEffort::from_str_loose(e))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|| {
                active_provider
                    .map(|p| {
                        p.effort_levels
                            .iter()
                            .filter_map(|e| ReasoningEffort::from_str_loose(e))
                            .collect()
                    })
                    .unwrap_or_else(|| {
                        vec![
                            ReasoningEffort::Low,
                            ReasoningEffort::Medium,
                            ReasoningEffort::High,
                            ReasoningEffort::XHigh,
                        ]
                    })
            })
    };
    let effort_labels: Vec<&'static str> = supported_efforts.iter().map(|e| e.label()).collect();
    let effort_idx = supported_efforts
        .iter()
        .position(|e| *e == s.cfg_snapshot.reasoning_effort)
        .unwrap_or(0);

    let mut sections = row().gap(6.).items_center().flex_wrap();
    for (page, name) in ["Models", "Voice", "Controls", "Providers", "About"]
        .into_iter()
        .enumerate()
    {
        let active = s.settings_page == page;
        sections = sections.child(
            row()
                .key(format!("settings-{page}"))
                .role("button")
                .label(name)
                .px(15.)
                .h(40.)
                .items_center()
                .radius(9.)
                .fill(if active {
                    text_primary()
                } else {
                    Color::TRANSPARENT
                })
                .hover(if active { text_primary() } else { bg_hover() })
                .on_press(move |s: &mut CompanionState| s.settings_page = page)
                .child(text(name).font(inter_style(14., 585.)).color(if active {
                    bg_surface()
                } else {
                    text_muted()
                })),
        );
    }
    let header = row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(12.)
        .flex_wrap()
        .child(sections)
        .child(
            row()
                .gap(8.)
                .child(
                    Button::new(if s.discovering_providers {
                        "Discovering..."
                    } else {
                        "Refresh models"
                    })
                    .disabled(s.discovering_providers)
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Regular)
                    .on_press(|s: &mut CompanionState| s.trigger_provider_discovery(true))
                    .build(k)
                    .key("btn-discover"),
                )
                .child(
                    Button::new("Save")
                        .variant(ButtonVariant::Contrast)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut CompanionState| s.commit_config(true))
                        .build(k)
                        .key("btn-save"),
                ),
        );

    let mut providers = col()
        .w(204.)
        .px(12.)
        .py(13.)
        .gap(3.)
        .fill(bg_surface())
        .radius(18.)
        .border(1., border_subtle())
        .child(
            row().px(10.).py(6.).child(
                text("Provider")
                    .font(inter_style(16., 635.))
                    .color(text_primary()),
            ),
        );
    for p in ProviderKind::all() {
        let active = s.cfg_snapshot.provider == *p;
        let pk = p.clone();
        providers = providers.child(
            row()
                .key(format!("prov-{}", p.id()))
                .label(p.short_name())
                .role("button")
                .w_full()
                .items_center()
                .gap(10.)
                .px(11.)
                .h(34.)
                .radius(10.)
                .fill(if active { selected_bg() } else { Color::TRANSPARENT })
                .hover(bg_hover())
                .on_press(move |s: &mut CompanionState| {
                    let id = s.cfg_snapshot.account_id(&pk);
                    s.choose_account(pk.clone(), id);
                })
                .child(
                    text(p.short_name())
                        .grow(1.)
                        .font(inter_style(13.5, if active { 630. } else { 485. }))
                        .color(if active { text_primary() } else { text_muted() }),
                )
                .child(
                    text(if active {
                        "›"
                    } else if p.is_byok() {
                        "API"
                    } else {
                        ""
                    })
                    .font(inter_style(if active { 18. } else { 10. }, 630.))
                    .color(amber()),
                ),
        );
    }

    let mut catalog = col().w_full().gap(8.);
    for group in provider_models[..provider_models.len().min(14)].chunks(3) {
        let mut tiles = row().w_full().gap(8.);
        for m in group {
            let selected = s.cfg_snapshot.model == m.id;
            let mid = m.id.clone();
            let sup_effs = m.supported_efforts.clone();
            tiles = tiles.child(
                row()
                    .key(format!("mod-{}", m.id))
                    .role("button")
                    .label(m.name.clone())
                    .w(0.)
                    .grow(1.)
                    .shrink()
                    .min_w(0.)
                    .px(12.)
                    .h(54.)
                    .gap(10.)
                    .items_center()
                    .radius(13.)
                    .fill(if selected { bg_sidebar() } else { bg_surface() })
                    .border(1., if selected { honey() } else { border_subtle() })
                    .hover(bg_hover())
                    .on_press(move |s: &mut CompanionState| {
                        s.cfg_snapshot.model = mid.clone();
                        s.model_edit = TextEdit::new(&mid);
                        if !sup_effs.is_empty()
                            && !sup_effs
                                .iter()
                                .any(|e| e.eq_ignore_ascii_case(s.cfg_snapshot.reasoning_effort.as_str()))
                        {
                            if let Some(first) =
                                sup_effs.first().and_then(|e| ReasoningEffort::from_str_loose(e))
                            {
                                s.cfg_snapshot.reasoning_effort = first;
                            }
                        }
                        s.commit_config(true);
                        s.prewarm_selected_provider();
                    })
                    .child(
                        row()
                            .size(15., 15.)
                            .radius(8.)
                            .center()
                            .border(1.5, if selected { amber() } else { border_strong() })
                            .child(el().size(7., 7.).radius(4.).fill(if selected {
                                amber()
                            } else {
                                Color::TRANSPARENT
                            })),
                    )
                    .child(
                        text(m.name.clone())
                            .min_w(0.)
                            .shrink()
                            .truncate()
                            .font(inter_style(13., if selected { 625. } else { 495. }))
                            .color(text_primary()),
                    ),
            );
        }
        for _ in group.len()..3 {
            tiles = tiles.child(el().w(0.).grow(1.));
        }
        catalog = catalog.child(tiles);
    }

    let selection = col()
        .grow(1.)
        .shrink()
        .min_w(0.)
        .gap(12.)
        .child(
            row()
                .w_full()
                .px(21.)
                .py(16.)
                .gap(15.)
                .items_center()
                .radius(18.)
                .fill(Color::srgb(0xFFEBBE))
                .child(
                    row()
                        .size(44., 44.)
                        .center()
                        .radius(15.)
                        .fill(bg_void())
                        .child(icon(&ICON_MODELS, 22.).color(amber())),
                )
                .child(
                    col()
                        .grow(1.)
                        .min_w(0.)
                        .shrink()
                        .gap(3.)
                        .child(field_label(s.cfg_snapshot.provider.short_name()))
                        .child(
                            text(s.cfg_snapshot.model_effort_label())
                                .truncate()
                                .font(inter_style(21., 640.))
                                .color(text_primary()),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(12.)
                .px(18.)
                .py(16.)
                .radius(18.)
                .fill(bg_surface())
                .border(1., border_subtle())
                .child(accounts::picker(s, k, &s.cfg_snapshot.provider, "model"))
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .items_center()
                        .child(
                            col()
                                .grow(1.0)
                                .shrink()
                                .min_w(0.0)
                                .gap(4.0)
                                .child(field_label("Model ID"))
                                .child(
                                    TextInput::new(&s.model_edit)
                                        .width(None)
                                        .on_edit(|s: &mut CompanionState| &mut s.model_edit)
                                        .on_blur(|s: &mut CompanionState, _| {
                                            s.commit_config(true);
                                            s.prewarm_selected_provider();
                                        })
                                        .build(k)
                                        .label("Model ID"),
                                ),
                        )
                        .child(if !effort_labels.is_empty() {
                            let choices = supported_efforts.clone();
                            col().gap(4.0).child(field_label("Reasoning Effort")).child(
                                SegmentedControl::new(&effort_labels, Some(effort_idx))
                                    .key("seg-effort")
                                    .fit()
                                    .on_pick(move |s: &mut CompanionState, idx: usize, _| {
                                        if let Some(&eff) = choices.get(idx) {
                                            s.cfg_snapshot.reasoning_effort = eff;
                                            s.commit_config(true);
                                            s.prewarm_selected_provider();
                                        }
                                    })
                                    .build(k),
                            )
                        } else {
                            el()
                        }),
                )
                .child(if s.cfg_snapshot.provider.is_byok() {
                    build_byok_config_section(s, k)
                } else if let Some(p) = s.providers.iter().find(|p| p.kind == s.cfg_snapshot.provider) {
                    row()
                        .w_full()
                        .gap(12.)
                        .items_center()
                        .flex_wrap()
                        .child(accounts::controls(s, p, k, "selected"))
                        .child(field_label(s.connection_note.as_deref().unwrap_or(
                            if p.signed_in == Some(true) {
                                p.account_email
                                    .as_deref()
                                    .unwrap_or("Signed in and ready on this PC.")
                            } else if p.signed_in == Some(false) {
                                "Sign in to connect your account."
                            } else if p.installed {
                                "Installed. Manage access in the provider window."
                            } else if crate::dependencies::package(&p.kind).is_some() {
                                "Windows Package Manager will install the CLI and dependencies."
                            } else {
                                "Follow the setup guide, then refresh models."
                            },
                        )))
                } else {
                    el()
                }),
        )
        .child(catalog);
    let active_card = row().w_full().gap(18.).child(providers).child(selection);

    // Subscription CLI roster table (aligned fixed columns, zero overlap)
    let mut roster = col().w_full().gap(6.0);
    for p in &s.providers {
        let badge_color = if p.installed { text_primary() } else { text_dim() };
        roster = roster.child(
            row()
                .key(format!("roster-{}", p.id))
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(7.0)
                .fill(bg_code())
                .border(1.0, border_subtle())
                .items_center()
                .gap(12.0)
                .child(
                    text(s.cfg_snapshot.account(&p.kind)
                        .map(|a| format!("{} · {}", p.short_label, a.name))
                        .unwrap_or_else(|| p.label.clone()))
                        .font(inter_style(12.5, 500.0).lh(16.0))
                        .color(text_primary())
                        .w(168.0)
                        .truncate(),
                )
                .child(
                    row()
                        .w(86.0)
                        .child(pill_badge(
                            if p.kind.is_byok() {
                                "Built in"
                            } else if p.signed_in == Some(true) {
                                "Signed in"
                            } else if p.installed {
                                "Installed"
                            } else {
                                "Optional"
                            },
                            badge_color,
                        )),
                )
                .child(text(format!("{}  ·  {} model{}", p.protocol, p.models.len(), if p.models.len() == 1 { "" } else { "s" }))
                    .font(inter_style(11.5, 400.).lh(15.)).color(text_muted())
                    .truncate().grow(1.).shrink().min_w(0.))
                .child(accounts::controls(s, p, k, "roster")),
        );
    }
    let roster_card = col().w_full().gap(14.)
        .child(accounts::panel(s, k))
        .child(section_card("Provider availability", col().w_full().gap(10.)
            .child(field_label(s.connection_note.as_deref().unwrap_or("Access applies to the selected account for each provider.")))
            .child(roster)));

    // Microphone & Always-On Voice selector card
    let mut mic_chips = row().w_full().flex_wrap().gap(6.0);
    let default_selected = self_mic_matches(&s.cfg_snapshot.voice.input_device, None);
    mic_chips = mic_chips.child(
        row()
            .key("mic-default")
            .px(11.0)
            .py(6.0)
            .radius(7.0)
            .fill(if default_selected {
                selected_bg()
            } else {
                bg_elevated()
            })
            .border(
                1.0,
                if default_selected {
                    honey()
                } else {
                    border_subtle()
                },
            )
            .hover(bg_hover())
            .on_press(|s: &mut CompanionState| s.select_microphone(None))
            .child(
                text("System default")
                    .font(inter_style(12.0, if default_selected { 600.0 } else { 400.0 }).lh(15.0))
                    .color(if default_selected { text_primary() } else { text_muted() }),
            ),
    );
    for (idx, dev) in s.input_devices.iter().enumerate() {
        let selected = self_mic_matches(&s.cfg_snapshot.voice.input_device, Some(dev.as_str()));
        let dev_clone = dev.clone();
        mic_chips = mic_chips.child(
            row()
                .key(format!("mic-dev-{idx}"))
                .px(11.0)
                .py(6.0)
                .radius(7.0)
                .fill(if selected {
                    selected_bg()
                } else {
                    bg_elevated()
                })
                .border(
                    1.0,
                    if selected {
                        honey()
                    } else {
                        border_subtle()
                    },
                )
                .hover(bg_hover())
                .on_press(move |s: &mut CompanionState| s.select_microphone(Some(dev_clone.clone())))
                .child(
                    text(dev.clone())
                        .font(inter_style(12.0, if selected { 600.0 } else { 400.0 }).lh(15.0))
                        .color(if selected { text_primary() } else { text_muted() }),
                ),
        );
    }

    let mic_level_pct = (s.voice_ui.rms_level * 1800.0).clamp(4.0, 140.0);
    let voice_card = section_card(
        "Microphone",
        col()
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(10.0)
                    .child(
                        row()
                            .gap(8.0)
                            .items_center()
                            .child(pill_badge(
                                if s.voice_ui.listening { "ALWAYS ON" } else { "MUTED" },
                                if s.voice_ui.listening { text_primary() } else { text_primary() },
                            ))
                            .child(
                                text(if s.voice_ui.mic_name.is_empty() {
                                    "Waiting for microphone...".to_string()
                                } else {
                                    format!("Active: {}", s.voice_ui.mic_name)
                                })
                                .font(inter_style(12.0, 500.0).lh(15.0))
                                .color(text_primary())
                                .truncate(),
                            )
                            .child(
                                row()
                                    .w(140.0)
                                    .h(6.0)
                                    .radius(3.0)
                                    .fill(bg_code())
                                    .border(1.0, border_subtle())
                                    .clip_rounded(3.0)
                                    .child(el().w(mic_level_pct).h_full().fill(honey())),
                            ),
                    )
                    .child(
                        Button::new("Refresh")
                            .variant(ButtonVariant::GhostMuted)
                            .control_size(ControlSize::Small)
                            .on_press(|s: &mut CompanionState| s.refresh_microphones())
                            .build(k)
                            .key("btn-refresh-mics"),
                    ),
            )
            .child(mic_chips)
            .child(toggle_row(
                "Listen on startup",
                "The shortcut toggles listening. Stop cancels the task.",
                s.cfg_snapshot.voice.always_listening,
                "sw-always-listen",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.voice.always_listening = !s.cfg_snapshot.voice.always_listening;
                    if s.cfg_snapshot.voice.always_listening {
                        if let Some(ref deps) = s.deps {
                            crate::notch::show_bar();
                            deps.voice.start_listening();
                        }
                    } else if let Some(ref deps) = s.deps {
                        deps.voice.stop_listening();
                    }
                    s.commit_config(true);
                },
                k,
            )),
    );

    // Clean Controls card (NO BYOK keys here — BYOK lives in OpenAI / Anthropic / Gemini under Model!)
    let toggles_card = section_card(
        "Controls",
        col()
            .w_full()
            .gap(10.0)
            .child(field_label(if s.deps.is_some() && !crate::notch::bar_registered() {
                "Ctrl+Alt+Space is unavailable. Close the dashboard to bring back the bar."
            } else {
                "Ctrl+Alt+Space shows or hides the floating bar. Hiding it mutes the mic."
            }))
            .child(row().w_full().items_center().justify_between()
                .child(field_label("Closing the dashboard keeps SunTap running."))
                .child(Button::new("Quit SunTap").variant(ButtonVariant::Neutral)
                    .on_press(|_: &mut CompanionState, tx: &mut Tx| tx.quit())
                    .build(k).key("quit-suntap")))
            .child(toggle_row(
                "Screen edge glow",
                "Amber light appears when a task starts and fades when it ends.",
                s.cfg_snapshot.edge_glow,
                "sw-edge-glow",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.edge_glow = !s.cfg_snapshot.edge_glow;
                    s.commit_config(true);
                    if s.cfg_snapshot.edge_glow { crate::notch::preview_edge_glow(); }
                    else { crate::notch::wake(); }
                },
                k,
            ))
            .child(row().w_full().child(Button::new("Preview glow")
                .variant(ButtonVariant::Neutral)
                .disabled(!s.cfg_snapshot.edge_glow)
                .on_press(|_: &mut CompanionState| crate::notch::preview_edge_glow())
                .build(k).key("preview-edge-glow")))
            .child(toggle_row(
                "Show agent cursor",
                "Show the current action beside the agent pointer.",
                s.cfg_snapshot.animate_cursor,
                "sw-cursor",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.animate_cursor = !s.cfg_snapshot.animate_cursor;
                    s.commit_config(true);
                },
                k,
            ))
            .child(toggle_row(
                "Follow screen changes",
                "Watch for changes during a task.",
                s.cfg_snapshot.dom_event_steering,
                "sw-dom",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.dom_event_steering = !s.cfg_snapshot.dom_event_steering;
                    s.commit_config(true);
                },
                k,
            ))
            .child(toggle_row(
                "Mouse override",
                "Cancel when you move the mouse quickly during a glide.",
                s.cfg_snapshot.human_override_enabled,
                "sw-override",
                |s: &mut CompanionState| {
                    s.cfg_snapshot.human_override_enabled = !s.cfg_snapshot.human_override_enabled;
                    s.commit_config(true);
                },
                k,
            ))
            .child(
                row()
                    .w_full()
                    .pt(8.0)
                    .items_center()
                    .justify_between()
                    .gap(12.0)
                    .child(
                        col()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text("Microphone shortcut")
                                    .font(inter_style(13.0, 500.0).lh(16.0))
                                    .color(text_primary()),
                            )
                            .child(
                                text(
                                    s.hotkey_error
                                        .clone()
                                        .unwrap_or_else(|| {
                                            if s.recording_hotkey {
                                                "Press Ctrl/Alt/Shift + key now (Esc to cancel)".into()
                                            } else if s.deps.is_some() && !crate::notch::registered() {
                                                "Current shortcut unavailable — record a new one".into()
                                            } else {
                                                "Click Record or click the bottom-left shortcut badge anytime".into()
                                            }
                                        }),
                                )
                                .font(inter_style(11.5, 400.0).lh(15.0))
                                .color(text_dim()),
                            ),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .items_center()
                            .child(pill_badge(
                                if s.recording_hotkey {
                                    "Listening for keys…"
                                } else {
                                    &s.cfg_snapshot.hotkeys.toggle_notch
                                },
                                text_primary(),
                            ))
                            .child(
                                Button::new(if s.recording_hotkey { "Cancel" } else { "Record shortcut" })
                                    .variant(if s.recording_hotkey {
                                        ButtonVariant::Contrast
                                    } else {
                                        ButtonVariant::Neutral
                                    })
                                    .control_size(ControlSize::Regular)
                                    .on_press(|s: &mut CompanionState| s.start_recording_hotkey())
                                    .build(k)
                                    .key("btn-record-hotkey"),
                            ),
                    ),
            ),
    );

    col()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .w_full()
        .px(24.0)
        .py(20.0)
        .gap(16.0)
        .scroll(ScrollSpec::default())
        .child(header)
        .child(match s.settings_page {
            1 => col().w_full().gap(16.).child(voice_card)
                .child(section_card("Spoken replies",toggle_row("Kokoro · Local voice",
                    "Speak over an answer in voice mode to interrupt playback. Headphones help prevent echo.",
                    if s.deps.is_none(){true}else{buadive_core::preferences::profile().read().speak},"narrate",
                    |s| {
                        use buadive_core::preferences::{profile,update,Edit};
                        let enabled=profile().read().speak;
                        s.toast=Some(update(Edit::Speak(!enabled)).into());
                    },k)))
                .child(voice_setup(s,k))
                .child(Button::new("Review setup").variant(ButtonVariant::GhostMuted)
                    .on_press(|s: &mut CompanionState| {s.setup_page = Some(0);})
                    .build(k).key("review-setup")),
            2 => toggles_card,
            3 => roster_card,
            4 => section_card(concat!("SunTap Beta  ·  ", env!("CARGO_PKG_VERSION")), col().gap(14.)
                .child(field_label("Local Windows build based on BUA Dive by Ali Sharjeel."))
                .child(field_label("Updates are manual. SunTap Beta keeps its own settings and history."))),
            _ => active_card,
        })
        .child(field_label(s.toast.as_deref().unwrap_or("")))
}

#[allow(dead_code)]
fn build_tests_pane(s: &CompanionState, k: &Kit) -> El {
    let busy = s.test_running;
    let header = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(
            col()
                .gap(2.0)
                .child(
                    text("Tests")
                        .font(inter_style(17.0, 600.0).lh(22.0))
                        .color(text_primary()),
                )
                .child(
                    text("Sandbox tests use a temporary window. Live tests control your desktop.")
                        .font(inter_style(12.5, 400.0).lh(17.0))
                        .color(text_muted()),
                ),
        )
        .child(
            Button::new("Clear Results")
                .variant(ButtonVariant::GhostMuted)
                .control_size(ControlSize::Regular)
                .on_press(|s: &mut CompanionState| s.test_results.clear())
                .build(k)
                .key("btn-clear-tests"),
        );

    let suite_row = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .child(
            Button::new("Sandbox controls")
                .disabled(busy)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Large)
                .on_press(|s: &mut CompanionState| s.run_deterministic_sandbox())
                .build(k)
                .key("btn-t1"),
        )
        .child(
            Button::new("Sandbox agent")
                .disabled(busy)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Large)
                .on_press(|s: &mut CompanionState| {
                    s.run_single_test(
                        "Sandbox End-to-End (LLM)",
                        "In the SunTapBeta Sandbox Target window, type 'Hello Rune' into the text box, click Submit Query, toggle Enable Turbo, and click Increment Counter, then call done.".into(),
                        TestMode::Sandbox,
                    );
                })
                .build(k)
                .key("btn-t2"),
        )
        .child(
            Button::new("Live calculator")
                .disabled(busy)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Large)
                .on_press(|s: &mut CompanionState| {
                    s.run_single_test(
                        "Live Calculator 57*8",
                        "Open Calculator and compute 57 * 8, then report the result.".into(),
                        TestMode::Live,
                    );
                })
                .build(k)
                .key("btn-t3"),
        )
        .child(
            Button::new("Live YouTube")
                .disabled(busy)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Large)
                .on_press(|s: &mut CompanionState| {
                    s.run_single_test(
                        "Live YouTube MrBeast",
                        "Open YouTube and go directly to MrBeast's channel videos.".into(),
                        TestMode::Live,
                    );
                })
                .build(k)
                .key("btn-t4"),
        );

    let custom_bar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            el().grow(1.0).shrink().min_w(0.0).child(
                TextInput::new(&s.custom_test_edit)
                    .width(None)
                    .placeholder("Enter a desktop task")
                    .on_edit(|s: &mut CompanionState| &mut s.custom_test_edit)
                    .build(k)
                    .label("Custom benchmark prompt"),
            ),
        )
        .child(
            Button::new("Run on desktop")
                .disabled(busy)
                .variant(ButtonVariant::Contrast)
                .control_size(ControlSize::Regular)
                .on_press(|s: &mut CompanionState| {
                    let p = s.custom_test_edit.text.trim().to_string();
                    if !p.is_empty() {
                        s.run_single_test("Desktop task", p, TestMode::Live);
                    }
                })
                .build(k)
                .key("btn-custom-test"),
        );

    let mut results_col = col().w_full().gap(8.0);
    if s.test_results.is_empty() {
        results_col = results_col.child(
            text("Your results will appear here.")
                .font(inter_style(12.5, 400.0).lh(17.0))
                .color(text_dim())
                .py(10.0),
        );
    } else {
        for (i, r) in s.test_results.iter().rev().enumerate() {
            let accent = if r.passed { text_primary() } else { text_primary() };
            let mut row_top = row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(pill_badge(if r.passed { "PASS" } else { "FAIL" }, accent))
                .child(
                    text(r.name.clone())
                        .font(inter_style(13.0, 600.0).lh(17.0))
                        .color(text_primary())
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0),
                )
                .child(
                    text(format!("{:?} · {} steps · {} ms", r.mode, r.steps, r.duration_ms))
                        .font(inter_style(11.0, 400.0).lh(14.0))
                        .color(text_muted()),
                );
            if let Some(ref rid) = r.run_id {
                let rid = rid.clone();
                row_top = row_top.child(
                    Button::new("Inspect Trace")
                        .variant(ButtonVariant::GhostMuted)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut CompanionState| {
                            s.selected_run_id = Some(rid.clone());
                            s.tab = ActiveTab::Timeline;
                        })
                        .build(k)
                        .key(format!("btn-tr-{i}")),
                );
            }
            results_col = results_col.child(
                col()
                    .key(format!("res-{i}"))
                    .w_full()
                    .px(14.0)
                    .py(11.0)
                    .gap(5.0)
                    .radius(8.0)
                    .fill(bg_code())
                    .border(1.0, border_subtle())
                    .child(row_top)
                    .child(
                        text(r.details.clone())
                            .font(inter_style(11.5, 400.0).lh(16.0))
                            .color(text_muted())
                            .wrap(),
                    ),
            );
        }
    }

    col()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .w_full()
        .px(24.0)
        .py(20.0)
        .gap(16.0)
        .scroll(ScrollSpec::default())
        .child(header)
        .child(section_card("Choose a test", col().w_full().gap(10.0).child(suite_row).child(custom_bar)))
        .child(section_card("Results", results_col))
}

fn section_card(title: &str, content: El) -> El {
    col()
        .w_full()
        .px(20.0)
        .py(20.0)
        .gap(16.0)
        .radius(18.0)
        .fill(bg_surface())
        .border(1.0, border_subtle())
        .child(
            text(title.to_string())
                .font(inter_style(16.0, 610.0).lh(21.0))
                .color(text_primary()),
        )
        .child(content)
}

fn field_label(label: &str) -> El {
    text(label.to_string())
        .font(inter_style(12.5, 450.0).lh(17.0))
        .color(text_muted())
}

fn pill_badge(label: &str, color: Color) -> El {
    row()
        .px(7.0)
        .py(2.0)
        .radius(5.0)
        .fill(bg_elevated())
        .border(1.0, border_subtle())
        .child(
            text(label.to_string())
                .font(inter_style(10.5, 600.0).lh(13.0))
                .color(color),
        )
}

fn code_block(content: &str, color: Color) -> El {
    el()
        .w_full()
        .px(10.0)
        .py(8.0)
        .radius(6.0)
        .fill(bg_code())
        .border(1.0, border_subtle())
        .child(
            text(content.to_string())
                .font(inter_style(11.5, 400.0).lh(16.0))
                .color(color)
                .wrap(),
        )
}

fn toggle_row(
    title: &str,
    subtitle: &str,
    checked: bool,
    key: &'static str,
    on_toggle: impl Fn(&mut CompanionState) + 'static,
    k: &Kit,
) -> El {
    row()
        .w_full()
        .py(4.0)
        .items_center()
        .justify_between()
        .gap(12.0)
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title.to_string())
                        .font(inter_style(13.0, 500.0).lh(16.0))
                        .color(text_primary()),
                )
                .child(
                    text(subtitle.to_string())
                        .font(inter_style(11.5, 400.0).lh(15.0))
                        .color(text_dim()),
                ),
        )
        .child(
            Switch::new(checked)
                .key(key)
                .label(title)
                .hide_label()
                .track_on_color(text_primary())
                .on_toggle(on_toggle)
                .build(k),
        )
}

fn self_mic_matches(configured: &Option<String>, candidate: Option<&str>) -> bool {
    match (configured.as_deref().map(str::trim).filter(|s| !s.is_empty()), candidate) {
        (None, None) => true,
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

fn short_model(m: &str) -> String {
    m.replace("gemini-4-", "").replace("gemini-", "")
}

/// Inline BYOK API Key + Base URL override + live "Test API" card rendered right inside
/// the OpenAI / Anthropic / Gemini provider area in Settings → Model.
fn build_byok_config_section(s: &CompanionState, k: &Kit) -> El {
    let (key_label, key_placeholder, url_placeholder, key_edit, url_edit, kind) =
        match s.cfg_snapshot.provider {
            ProviderKind::OpenAiByok => (
                "OpenAI API Key",
                "sk-...",
                "https://api.openai.com/v1 (optional proxy/compatible endpoint)",
                &s.openai_key_edit,
                &s.openai_url_edit,
                ProviderKind::OpenAiByok,
            ),
            ProviderKind::AnthropicByok => (
                "Anthropic API Key",
                "sk-ant-...",
                "https://api.anthropic.com (optional proxy/gateway URL)",
                &s.anthropic_key_edit,
                &s.anthropic_url_edit,
                ProviderKind::AnthropicByok,
            ),
            _ => (
                "Gemini API Key",
                "AIza...",
                "https://generativelanguage.googleapis.com (optional URL override)",
                &s.gemini_key_edit,
                &s.gemini_url_edit,
                ProviderKind::GeminiByok,
            ),
        };

    let key_input = match kind {
        ProviderKind::OpenAiByok => TextInput::new(key_edit)
            .secure()
            .width(None)
            .placeholder(key_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.openai_key_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label(key_label),
        ProviderKind::AnthropicByok => TextInput::new(key_edit)
            .secure()
            .width(None)
            .placeholder(key_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.anthropic_key_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label(key_label),
        _ => TextInput::new(key_edit)
            .secure()
            .width(None)
            .placeholder(key_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.gemini_key_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label(key_label),
    };

    let url_input = match kind {
        ProviderKind::OpenAiByok => TextInput::new(url_edit)
            .width(None)
            .placeholder(url_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.openai_url_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label("Base URL override"),
        ProviderKind::AnthropicByok => TextInput::new(url_edit)
            .width(None)
            .placeholder(url_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.anthropic_url_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label("Base URL override"),
        _ => TextInput::new(url_edit)
            .width(None)
            .placeholder(url_placeholder)
            .on_edit(|s: &mut CompanionState| &mut s.gemini_url_edit)
            .on_blur(|s: &mut CompanionState, _| s.commit_config(true))
            .build(k)
            .label("Base URL override"),
    };

    let status_el = if let Some((ok, ref msg)) = s.byok_test_status {
        text(msg.clone())
            .font(inter_style(11.5, 500.0).lh(15.0))
            .color(if ok { Color::srgb(0x297942) } else { Color::srgb(0xBB452C) })
            .truncate()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
    } else {
        field_label("Keys and URL overrides save automatically on blur or Save.")
    };

    col()
        .w_full()
        .mt(4.0)
        .px(12.0)
        .py(12.0)
        .gap(10.0)
        .radius(8.0)
        .fill(bg_code())
        .border(1.0, border_subtle())
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(4.0)
                        .child(field_label(key_label))
                        .child(key_input),
                )
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(4.0)
                        .child(field_label("Base URL Override (Optional)"))
                        .child(url_input),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(
                    Button::new(if s.byok_testing { "Testing…" } else { "Test API" })
                        .disabled(s.byok_testing)
                        .variant(ButtonVariant::Contrast)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut CompanionState| s.test_current_byok())
                        .build(k)
                        .key("btn-test-byok"),
                )
                .child(status_el),
        )
}

/// Captures a live key chord when interactive shortcut recording is active.
fn handle_key_capture(s: &mut CompanionState, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if !s.recording_hotkey {
        return false;
    }
    if ev.key == Key::Escape {
        s.recording_hotkey = false;
        s.hotkey_error = None;
        s.toast = Some("Shortcut recording cancelled".into());
        return true;
    }
    if matches!(ev.key, Key::Modifier { .. }) {
        return true;
    }

    let key_part = match &ev.key {
        Key::Text(t) if t == " " => Some("Space".to_string()),
        Key::Text(t) if t.len() == 1 && t.as_bytes()[0].is_ascii_alphanumeric() => {
            Some(t.to_ascii_uppercase())
        }
        Key::Command(' ') => Some("Space".to_string()),
        Key::Command(c) if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase().to_string()),
        Key::Function(n) if (1..=24).contains(n) && *n != 12 => Some(format!("F{}", n)),
        _ => None,
    };

    let Some(key_name) = key_part else {
        s.hotkey_error = Some("Use Ctrl, Alt, or Shift + Space, letter, digit, or F1–F11".into());
        return true;
    };

    let mut parts = Vec::new();
    if ev.mods.ctrl || ev.mods.cmd {
        parts.push("Ctrl".to_string());
    }
    if ev.mods.alt {
        parts.push("Alt".to_string());
    }
    if ev.mods.shift {
        parts.push("Shift".to_string());
    }
    if parts.is_empty() {
        s.hotkey_error = Some("Hold at least one modifier (Ctrl, Alt, or Shift) with the key".into());
        return true;
    }
    parts.push(key_name);
    let chord = parts.join("+");
    s.apply_recorded_hotkey(chord);
    true
}

/// Applies the executable's embedded SunTap PNG icon (`suntapbeta.ico` resource #1) to our Win32 window
/// so the Windows taskbar and Alt-Tab switcher show the crisp SunTap Beta logo instead of a generic exe icon.
#[cfg(windows)]
fn apply_window_icon_from_exe() {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR,
        WM_SETICON,
    };
    unsafe {
        let hwnd = FindWindowW(PCWSTR::null(), w!("SunTap Beta")).unwrap_or_default();
        if hwnd.0.is_null() {
            return;
        }
        let Ok(hmod) = GetModuleHandleW(None) else { return };
        let res_id = PCWSTR(1usize as *const u16);
        if let Ok(sm) = LoadImageW(hmod, res_id, IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR) {
            if !sm.is_invalid() {
                let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(sm.0 as isize));
            }
        }
        if let Ok(lg) = LoadImageW(hmod, res_id, IMAGE_ICON, 64, 64, LR_DEFAULTCOLOR) {
            if !lg.is_invalid() {
                let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(lg.0 as isize));
            }
        }
    }
}

/// Rune's show() makes a hidden window visible. Restore the minimized
/// state too, without interfering with another instance or its zoom state.
fn restore_companion() {
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let Ok(hwnd)=FindWindowW(windows::core::PCWSTR::null(),windows::core::w!("SunTap Beta")) else {return};
        let mut pid=0;
        GetWindowThreadProcessId(hwnd,Some(&mut pid));
        if pid!=std::process::id() {return;}
        if IsIconic(hwnd).as_bool() {let _=ShowWindowAsync(hwnd,SW_RESTORE);}
        let _=SetForegroundWindow(hwnd);
    }
}

/// Launches the pure-Rust GPU-rendered Rune Companion App window.
pub fn run_rune_companion(deps: Arc<AppDeps>) {
    let spec = AppSpec::<CompanionState> {
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        ..AppSpec::new(
            "SunTap Beta",
            (1140.0, 720.0),
            CompanionState::preview_demo,
            view,
        )
    };

    let app = App::new(spec)
        .keep_running()
        .on_close(|_, _| crate::notch::show_bar())
        .color_scheme(ColorScheme::Light)
        .titlebar(Titlebar::new(34.0).controls(false))
        .on_key_capture(handle_key_capture);
    let handle = app.handle();
    let ready_handle = handle.clone();
    let init_handle = handle.clone();
    let init_deps = Arc::clone(&deps);
    let ready_deps = Arc::clone(&deps);

    app.init(move || CompanionState::from_deps(Arc::clone(&init_deps), Some(init_handle.clone())))
        .on_ready(move |_| {
            #[cfg(windows)]
            apply_window_icon_from_exe();
            ready_handle.update(|s,_| {
                if crate::install::existing_runtime().is_none() ||
                    !buadive_core::find_moonshine_medium().is_some_and(|p| std::fs::metadata(p).is_ok_and(|m|m.len()>200_000_000)) {
                    s.install_voice();
                }
            });
            // Reconcile external CLI sign-ins as well as browser callbacks after the login terminal exits.
            let auth_handle = ready_handle.clone();
            let auth_deps = Arc::clone(&ready_deps);
            ready_deps.runtime.spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(15)).await;
                    let kind = ProviderKind::Antigravity;
                    let cfg = auth_deps.config.read().clone();
                    if cfg.provider != kind || auth_deps.harness.status().running { continue; }
                    let id = cfg.account_id(&kind);
                    let fresh = buadive_providers::discovery::discover_provider(kind.clone(), false).await;
                    if fresh.signed_in.is_none() { continue; }
                    auth_handle.update(move |s, _| {
                        if s.connecting.is_some() || s.live_status.running || s.cfg_snapshot.provider != kind
                            || s.cfg_snapshot.account_id(&kind) != id { return; }
                        let Some(old) = s.providers.iter_mut().find(|p| p.kind == kind) else { return };
                        if old.signed_in == fresh.signed_in && old.account_email == fresh.account_email {return;}
                        *old = fresh;
                        s.connection_note = None;
                        s.reset_session();
                        if let Some(deps) = &s.deps {
                            let engine = deps.harness.providers.for_account(id);
                            deps.runtime.spawn(async move { engine.disconnect(&kind).await; });
                        }
                        s.trigger_provider_discovery(true);
                    });
                }
            });
            // 1. Initial fast CLI probe + automatic background live model discovery
            let probe_handle = ready_handle.clone();
            let probe_deps = Arc::clone(&ready_deps);
            probe_deps.runtime.spawn(async move {
                let quick = probe_all_providers(false).await;
                probe_handle.update(move |s, _| {
                    if s.discovery_version != 0 { return; }
                    s.providers = quick;
                    s.discovering_providers = false;
                });
                let live = probe_all_providers(true).await;
                probe_handle.update(move |s, _| {
                    if s.discovery_version != 0 { return; }
                    s.providers = live;
                });
            });

            // 2. Reactive TraceStore event stream -> pushes UI updates immediately (0% idle spin!)
            let trace_handle = ready_handle.clone();
            let trace_deps = Arc::clone(&ready_deps);
            let trace_rt = trace_deps.runtime.clone();
            trace_rt.spawn(async move {
                let mut rx = trace_deps.harness.traces.subscribe();
                while !matches!(rx.recv().await, Err(tokio::sync::broadcast::error::RecvError::Closed)) {
                    while rx.try_recv().is_ok() {}
                    trace_handle.update(|s, _| s.sync_from_live());
                }
            });

            // 3. Lightweight heartbeat ONLY while voice/agent is active or Notch requested Companion focus
            let pulse_handle = ready_handle.clone();
            let pulse_deps = Arc::clone(&ready_deps);
            let pulse_rt = pulse_deps.runtime.clone();
            pulse_rt.spawn(async move {
                let mut was_active = false;
                let mut was_running = false;
                let mut voice_state = None;
                loop {
                    tokio::time::sleep(Duration::from_millis(120)).await;
                    let running = pulse_deps.harness.status().running;
                    let listening = pulse_deps.voice.is_listening();
                    let open_req = pulse_deps
                        .open_companion_signal
                        .swap(false, Ordering::SeqCst);

                    if open_req {
                        pulse_handle.show();
                        pulse_handle.focus();
                        restore_companion();
                    }
                    if (running || listening) && !was_active { crate::notch::wake(); }
                    let pulse_voice = pulse_deps.voice.ui_state();
                    let next = (pulse_voice.ready, pulse_voice.last_error.clone(), pulse_deps.harness.live_status.read().output_updated_at);
                    let voice_changed = voice_state.as_ref() != Some(&next);
                    voice_state = Some(next);
                    if running || listening || was_active || open_req || voice_changed {
                        let pulse_deps_status = pulse_deps.harness.status();
                        pulse_handle.update(move |s, _| {
                            s.live_status = pulse_deps_status;
                            s.voice_ui = pulse_voice;
                            if !running && was_running { s.sync_from_live(); }
                        });
                    }
                    was_active = running || listening;
                    was_running = running;
                }
            });
        })
        .run();
}

/// Renders the Rune UI headlessly to a PNG file (zero display required!) so we can visually inspect it.
pub fn render_headless_snap(out_path: &str, tab: ActiveTab, screen: &str) -> anyhow::Result<()> {
    use rune::render::cpu_boot::{CpuPainter, Scene, Target};

    let mut state = CompanionState::preview_demo();
    state.tab = tab;
    match screen {
        "memory" => state.tab = ActiveTab::Memory,
        "welcome" => state.setup_page = Some(0),
        "profile" => state.setup_page=Some(1),
        "setup" => {state.setup_page = Some(2); state.voice_ui.ready = false; state.voice_ui.listening = false;state.installing=Some(48);}
        "ready" => state.setup_page = Some(3),
        "fresh" => {
            state.setup_page = Some(3);
            for p in &mut state.providers {p.installed = false; p.signed_in = None;}
        }
        "home" | "glow" => {state.tab=ActiveTab::Home;state.runs.clear();state.live_status=LiveStatus::default();state.voice_ui.listening=false;},
        "details" => state.details = true,
        "providers" => { state.tab = ActiveTab::Models; state.settings_page = 3; }
        "add-provider" => {
            state.tab = ActiveTab::Models;
            state.settings_page = 3;
            state.adding_account = Some(ProviderKind::Codex);
            state.account_name = TextEdit::new("Work");
        }
        "accounts" => {
            state.tab = ActiveTab::Models;
            state.settings_page = 3;
            state.cfg_snapshot.add_account(ProviderKind::Codex, "Work", "gpt-6-luna")?;
            if let Some(p) = state.providers.iter_mut().find(|p| p.kind == ProviderKind::Codex) {
                p.signed_in = Some(false);
            }
        }
        "about" | "updates" => { state.tab = ActiveTab::Models; state.settings_page = 4; }
        "controls" => { state.tab = ActiveTab::Models; state.settings_page = 2; }
        "byok" => {
            state.tab = ActiveTab::Models;
            state.settings_page = 0;
            state.cfg_snapshot.provider = ProviderKind::OpenAiByok;
            state.cfg_snapshot.model = "gpt-5.4-mini".into();
            state.model_edit = TextEdit::new("gpt-5.4-mini");
        }
        "voice" => { state.tab = ActiveTab::Models; state.settings_page = 1; }
        _ => {}
    }
    let w_pt = 1180.0f32;
    let h_pt = 740.0f32;
    let scale = 1.5f32;
    let mut rt = rune::Runtime::new(state, view, (w_pt, h_pt), rune::Env::new(false, scale));
    for font_bytes in rune_theme_opencode::FONTS {
        rt.add_font(font_bytes.to_vec());
    }
    rt.set_font_families(
        rune_theme_opencode::FAMILIES.0,
        rune_theme_opencode::FAMILIES.1,
    );
    rt.frame(0.0);
    rt.frame(0.1);

    let px_w = (w_pt * scale).round() as u32;
    let px_h = (h_pt * scale).round() as u32;
    let stride = px_w as usize * 4;
    let mut bgra = vec![0u8; stride * px_h as usize];
    let mut painter = CpuPainter::new(2);
    {
        let core = rt.core_mut();
        painter.fill_masks(&mut core.text.atlas);
        let scene = Scene::new(
            &core.instances,
            &core.text.atlas,
            &core.images,
            (px_w, px_h),
            core.clear_color(),
        )
        .srgb_blend(core.srgb_blend());
        painter
            .paint(&scene, &mut Target::with_stride(&mut bgra, px_w, px_h, stride))
            .map_err(|e| anyhow::anyhow!("Rune CpuPainter failed: {:?}", e))?;
    }

    // Convert BGRA (premultiplied) -> straight RGBA for FramePixels::to_png()
    let mut rgba = vec![0u8; bgra.len()];
    for (src, dst) in bgra.chunks_exact(4).zip(rgba.chunks_exact_mut(4)) {
        let a = src[3];
        if a == 255 {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = 255;
        } else if a > 0 {
            let af = a as f32 / 255.0;
            dst[0] = ((src[2] as f32 / af).round().clamp(0.0, 255.0)) as u8;
            dst[1] = ((src[1] as f32 / af).round().clamp(0.0, 255.0)) as u8;
            dst[2] = ((src[0] as f32 / af).round().clamp(0.0, 255.0)) as u8;
            dst[3] = a;
        }
    }

    if screen == "glow" { return crate::notch::glow::preview(rgba,px_w,px_h,scale,out_path); }
    let fp = rune::FramePixels {
        width: px_w,
        height: px_h,
        scale,
        rgba: rgba.into(),
    };
    let png = fp
        .to_png()
        .ok_or_else(|| anyhow::anyhow!("FramePixels::to_png returned None"))?;
    std::fs::write(out_path, png)?;
    Ok(())
}

#[test]
fn typed_goal_commits_the_final_edit_only_once() {
    let mut state = CompanionState::preview_demo();
    state.goal_edit = TextEdit::new("   ");
    assert!(state.take_goal().is_none());
    state.goal_edit = TextEdit::new("Open the last document");
    state.goal_edit = TextEdit::new("  Open the second document instead  ");
    let event = state.take_goal().unwrap();
    assert!(event.is_final);
    assert_eq!(event.source, buadive_core::SteerSource::TextFinal);
    assert_eq!(event.text, "Open the second document instead");
    assert_eq!(event.word_count, 5);
    assert!(state.take_goal().is_none());
}
