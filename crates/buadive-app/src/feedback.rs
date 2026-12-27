//! Kokoro runs in an isolated process so the speech models can use different
//! ONNX runtimes. Only published reply text goes to the local speech worker.
use anyhow::{Context, Result, ensure};
use buadive_agent::{AgentHarness, LiveStatus};
use buadive_core::preferences::profile;
use buadive_voice::duplex;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Cursor, Read, Seek, SeekFrom, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
};
use std::{
    thread,
    time::{Duration, Instant},
};

fn directory() -> Result<PathBuf> {
    let digest = option_env!("NARRATOR_SHA256").unwrap_or("development");
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Local folder missing")?)
            .join("SunTapBeta")
            .join(format!("voice-out-{}", &digest[..12.min(digest.len())])),
    )
}

pub fn prepare() -> Result<PathBuf> {
    let dir = directory()?;
    let zip_size: u64 = option_env!("NARRATOR_SIZE")
        .context("Build the voice pack first")?
        .parse()?;
    let hash = option_env!("NARRATOR_SHA256").context("Missing voice pack digest")?;
    let required = [
        "narrator.exe",
        "sherpa-onnx-c-api.dll",
        "onnxruntime.dll",
        "model.int8.onnx",
        "voices.bin",
        "tokens.txt",
        "espeak-ng-data/phondata",
    ];
    if dir.join("ready").is_file() && required.iter().all(|name| dir.join(name).is_file()) {
        return Ok(dir);
    }
    let mut binary = fs::File::open(std::env::current_exe()?)?;
    let mut bytes = Vec::new();
    if binary.metadata()?.len() > zip_size {
        binary.seek(SeekFrom::End(-(zip_size as i64)))?;
        binary.read_to_end(&mut bytes)?;
    } else {
        // Developer builds use the same authenticated pack beside the target directory.
        bytes = fs::read(
            std::env::current_exe()?
                .parent()
                .unwrap()
                .join("../narrator.zip"),
        )?;
    }
    ensure!(
        format!("{:x}", Sha256::digest(&bytes)) == hash,
        "Voice pack integrity check failed"
    );
    fs::create_dir_all(&dir)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    zip.extract(&dir)?;
    ensure!(
        required.iter().all(|name| dir.join(name).is_file()),
        "Missing speech files"
    );
    fs::write(dir.join("ready"), hash)?;
    Ok(dir)
}

fn command(dir: &std::path::Path) -> Command {
    let mut cmd = Command::new(dir.join("narrator.exe"));
    cmd.current_dir(dir).creation_flags(0x08000000 | 0x00004000);
    cmd
}
pub fn sample(path: &std::path::Path, text: &str) -> Result<()> {
    let lines = speech_chunks(text);
    ensure!(
        lines.len() == 1,
        "Use one short, non-sensitive sentence for the voice test"
    );
    let dir = prepare()?;
    let mut child = command(&dir)
        .arg(std::path::absolute(path)?)
        .stdin(Stdio::piped())
        .spawn()?;
    writeln!(child.stdin.take().unwrap(), "{}", lines[0])?;
    ensure!(child.wait()?.success(), "Could not synthesize sample");
    Ok(())
}

enum Response {
    Ready(usize, Vec<u8>),
    Played,
}

fn response(input: &mut impl BufRead) -> Option<Response> {
    let mut line = String::new();
    input.by_ref().take(64).read_line(&mut line).ok()?;
    if !line.ends_with('\n') {
        return None;
    }
    let mut header = line.split_whitespace();
    match header.next()? {
        "ok" => Some(Response::Played),
        "ready" => {
            let rate = header.next()?.parse::<usize>().ok()?;
            let size = header.next()?.parse::<usize>().ok()?;
            if !(8000..=48000).contains(&rate) || size == 0 || size > 30 * rate || size % 2 != 0 {
                return None;
            }
            let mut bytes = vec![0; size];
            input.read_exact(&mut bytes).ok()?;
            Some(Response::Ready(rate, bytes))
        }
        _ => None,
    }
}

#[test]
fn audio_protocol_handles_binary_and_truncated_samples() {
    let mut input = &b"ready 24000 4\n\r\n\0\xffok\n"[..];
    assert!(matches!(response(&mut input), Some(Response::Ready(24000, b)) if b.len()==4));
    assert!(matches!(response(&mut input), Some(Response::Played)));
    assert!(response(&mut &b"ready 24000 99999999\n"[..]).is_none());
    assert!(response(&mut &b"ready 24000 4\nxx"[..]).is_none());
}

fn wait_for_mic(valid: &impl Fn() -> bool) -> Result<duplex::Lease> {
    let start = Instant::now();
    loop {
        ensure!(valid(), "Reply superseded");
        if let Some(lease) = duplex::playback() {
            return Ok(lease);
        }
        ensure!(start.elapsed() < Duration::from_secs(32), "Microphone stayed busy");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn reply_waits_for_capture_and_respects_stop() {
    let mic = duplex::capture().unwrap();
    assert!(wait_for_mic(&|| false).is_err());
    let release = thread::spawn(move || {
        thread::sleep(Duration::from_millis(65));
        drop(mic);
    });
    let _speaker = wait_for_mic(&|| true).unwrap();
    release.join().unwrap();
    assert!(duplex::speaking());
}

struct Worker {
    child: Child,
    responses: mpsc::Receiver<Response>,
}

impl Worker {
    fn launch(dir: &std::path::Path) -> Result<Self> {
        let mut child = command(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stream = child.stdout.take().unwrap();
        let (tx, responses) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            while let Some(line) = response(&mut reader) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self { child, responses })
    }
    fn send(&mut self, s: &str) -> Result<()> {
        let input = self.child.stdin.as_mut().unwrap();
        writeln!(input, "{}", s.replace(['\r', '\n'], " "))?;
        input.flush()?;
        Ok(())
    }
    fn wait(&self, valid: &impl Fn() -> bool) -> Result<Response> {
        let start = Instant::now();
        loop {
            ensure!(
                valid() && start.elapsed() < Duration::from_secs(20),
                "Speech interrupted"
            );
            match self.responses.recv_timeout(Duration::from_millis(20)) {
                Ok(msg) => return Ok(msg),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                _ => anyhow::bail!("Voice worker unavailable"),
            }
        }
    }
    fn speak(&mut self, chunks: &[String], valid: impl Fn() -> bool) -> Result<()> {
        let mut lease = None;
        for text in chunks {
            let available = || valid() && (lease.is_none() || duplex::speaking());
            ensure!(available(), "Reply superseded");
            self.send(text)?;
            let Response::Ready(rate, pcm) = self.wait(&available)? else {
                anyhow::bail!("Expected a speech reference")
            };
            if lease.is_none() {
                // A fast answer can arrive before the last microphone frame.
                // Keep the synthesized audio queued until capture releases it.
                lease = Some(wait_for_mic(&valid)?);
                crate::notch::wake();
            }
            duplex::set_reference(rate, &pcm);
            ensure!(valid() && duplex::speaking(), "Reply interrupted");
            self.send("play")?;
            ensure!(
                matches!(
                    self.wait(&|| valid() && duplex::speaking())?,
                    Response::Played
                ),
                "Expected playback completion"
            );
        }
        thread::sleep(Duration::from_millis(150));
        Ok(())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// The native worker rejects clips longer than 15 seconds. Prefer sentence
// boundaries and split a long sentence on whitespace.
fn speech_chunks(reply: &str) -> Vec<String> {
    let lower = reply.to_ascii_lowercase();
    if [
        "password",
        "passcode",
        "verification code",
        "one-time code",
        "otp:",
        "api key",
        "api_key",
        "access token",
        "bearer ",
        "private key",
        "recovery code",
        "secret:",
        "sk-proj-",
        "ghp_",
        "github_pat_",
        "-----begin ",
        "traceback (",
        "os error ",
    ]
    .iter()
    .any(|pattern| lower.contains(pattern))
    {
        return vec![];
    }
    let mut chunks = Vec::new();
    let mut line = String::new();
    let mut words = 0;
    for part in reply.split("```").step_by(2) {
        for token in part.split_whitespace() {
            let word = token.trim_matches(['*', '`', '#', '_']);
            if word.is_empty() || word.chars().any(char::is_control) {
                continue;
            }
            if word.contains("://") || word.contains(":\\") || word.contains('@') || word.len() > 80
            {
                continue;
            }
            if !line.is_empty() && (line.len() + 1 + word.len() > 115 || words >= 19) {
                chunks.push(std::mem::take(&mut line));
                words = 0;
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
            words += 1;
            if word.ends_with(['.', '!', '?']) {
                chunks.push(std::mem::take(&mut line));
                words = 0;
            }
        }
    }
    if !line.is_empty() {
        chunks.push(line);
    }
    chunks.retain(|s| s.chars().any(char::is_alphanumeric));
    chunks
}

// A reply can be published during a long-running watch. Only a new reply
// timestamp triggers playback. Planning and tool updates stay on screen.
fn next_reply(
    live: &LiveStatus,
    seen: &mut Option<Instant>,
    enabled: bool,
) -> Option<(Instant, String)> {
    let at = live.output_updated_at?;
    if *seen == Some(at) {
        return None;
    }
    *seen = Some(at);
    if !enabled || live.output_text.trim().is_empty() {
        return None;
    }
    Some((at, live.output_text.clone()))
}

pub fn start(agent: AgentHarness) {
    let _ = thread::Builder::new()
        .name("suntap-narrator".into())
        .spawn(move || match prepare() {
            Ok(dir) => run(&agent, &dir),
            Err(e) => tracing::warn!("Spoken replies unavailable: {e}"),
        });
}

fn run(agent: &AgentHarness, dir: &std::path::Path) {
    let mut worker = if profile().read().speak {
        Worker::launch(dir).ok()
    } else {
        None
    };
    let mut seen = None;
    loop {
        thread::sleep(Duration::from_millis(100));
        let epoch = agent.hub.cancel_epoch();
        let enabled = profile().read().speak && !agent.hub.is_cancelled();
        let Some((at, reply)) = next_reply(&agent.live_status.read(), &mut seen, enabled) else {
            continue;
        };
        let chunks = speech_chunks(&reply);
        if chunks.is_empty() {
            continue;
        }
        let valid = || {
            agent.hub.cancel_epoch() == epoch
                && !agent.hub.is_cancelled()
                && profile().read().speak
                && agent.live_status.read().output_updated_at == Some(at)
        };
        for attempt in 0..2 {
            if !valid() { break; }
            let result = (|| -> Result<()> {
                if worker.is_none() { worker = Some(Worker::launch(dir)?); }
                worker.as_mut().unwrap().speak(&chunks, valid)
            })();
            let Err(e) = result else { break };
            worker = None;
            if !valid() || e.to_string().contains("interrupt") { break; }
            tracing::warn!("Local speech unavailable: {e}");
            if attempt == 0 && e.to_string().contains("Voice worker unavailable") {
                continue;
            }
            agent.set_status_text("Voice playback failed. Check Windows audio output and Spoken replies.");
            break;
        }
    }
}

#[test]
fn planning_is_silent_and_published_answers_play_once() {
    use buadive_agent::harness::Activity;
    let mut seen = None;
    let mut live = LiveStatus {
        running: true,
        activity: Activity::Thinking,
        thinking_text: "Internal plan".into(),
        tool_text: "Typing a password".into(),
        status_text: "Done (123ms): secret".into(),
        ..Default::default()
    };
    assert!(next_reply(&live, &mut seen, true).is_none());
    live.publish_reply("The next train leaves at six.");
    let (_, text) = next_reply(&live, &mut seen, true).unwrap();
    assert_eq!(text, "The next train leaves at six.");
    live.running = false;
    assert!(next_reply(&live, &mut seen, true).is_none());
    live.publish_reply("Which station did you mean?");
    assert_eq!(
        next_reply(&live, &mut seen, true).unwrap().1,
        "Which station did you mean?"
    );
    live.publish_reply("This was muted.");
    assert!(next_reply(&live, &mut seen, false).is_none());
    assert!(next_reply(&live, &mut seen, true).is_none());
}

#[test]
fn speech_keeps_the_answer_and_omits_sensitive_or_technical_content() {
    assert!(speech_chunks("Your password is private.").is_empty());
    assert!(speech_chunks("API key: abc").is_empty());
    assert_eq!(
        speech_chunks(
            "**Paris** is the capital.\n```code\nexample```\nSee https://example.org/?code=private for details."
        ),
        ["Paris is the capital.", "See for details."]
    );
    let answer = "This is a longer explanation with enough words to need more than one clip without skipping the end of the answer or repeating the first part.";
    let parts = speech_chunks(answer);
    assert!(parts.len() > 1);
    assert_eq!(parts.join(" "), answer);
    assert!(parts.iter().all(|p| p.len() <= 115));
}
