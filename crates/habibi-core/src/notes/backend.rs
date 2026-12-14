//! Where notes are written: the local llama.cpp worker, or a cloud service.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use super::Finish;

/// One request to a notes model.
#[derive(Debug, Clone)]
pub struct GenRequest {
    pub system: String,
    pub user: String,
    /// llama.cpp grammar the answer must follow (local models only).
    pub grammar: Option<&'static str>,
    pub max_tokens: u32,
}

#[derive(Debug, Clone)]
pub struct GenOutput {
    pub text: String,
    pub finish: Finish,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BackendError {
    /// The prompt doesn't fit the model's context: send a smaller part.
    #[error("the transcript part is too long for the model")]
    TooLong,
    #[error("Cancelled.")]
    Cancelled,
    #[error("{0}")]
    Failed(String),
}

/// Stops a running request from another thread.
pub type Stopper = Box<dyn Fn() + Send + Sync>;

pub trait NotesBackend: Send {
    /// "Qwen3.5-2B", "Anthropic (claude-sonnet-5-5)" …
    fn name(&self) -> String;
    fn on_device(&self) -> bool;
    /// The largest transcript part to send at once, in UTF-8 bytes (see `notes::chunks`).
    fn chunk_budget(&self) -> usize;
    fn generate(
        &mut self,
        req: &GenRequest,
        progress: &dyn Fn(u32),
    ) -> Result<GenOutput, BackendError>;
    fn stopper(&self) -> Stopper;
}

/// Limits for the local models, following research §7: 2048 new tokens
/// (notes need ~300–900), and at most 8192 tokens of context.
pub const LOCAL_MAX_TOKENS: u32 = 2048;
pub const LOCAL_CTX_CAP: u32 = 8192;

/// Where the worker binary is: beside the app's own executable (in the
/// bundle's Contents/MacOS, or in target/debug), unless
/// `HABIBI_NOTES_WORKER` says otherwise.
pub fn worker_path() -> PathBuf {
    if let Some(p) = std::env::var_os("HABIBI_NOTES_WORKER") {
        return PathBuf::from(p);
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let beside = exe.with_file_name("habibi-notes");
    if beside.exists() {
        return beside;
    }
    // Test binaries live in target/debug/deps.
    exe.parent()
        .and_then(|d| d.parent())
        .map(|d| d.join("habibi-notes"))
        .unwrap_or(beside)
}

#[derive(Serialize)]
struct WorkerRequest<'a> {
    model: &'a str,
    prompt: String,
    grammar: Option<&'a str>,
    max_tokens: u32,
    ctx_cap: u32,
    gpu: bool,
    threads: i32,
    seed: u32,
    temperature: f32,
}

#[derive(Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum WorkerEvent {
    Loaded,
    Progress { tokens: u32 },
    Done { text: String, finish: String },
    TooLong,
    Error { message: String },
}

/// A local notes model, run by the `habibi-notes` worker process.
pub struct LocalWorker {
    name: String,
    model: PathBuf,
    child: Arc<Mutex<Child>>,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    stderr: Arc<Mutex<String>>,
    stopped: Arc<std::sync::atomic::AtomicBool>,
}

impl LocalWorker {
    /// Start the worker for the GGUF at `model`. The model itself loads with
    /// the first request.
    pub fn start(worker: &Path, model: &Path, name: &str) -> Result<Self, String> {
        if !worker.exists() {
            return Err(format!(
                "The notes worker is missing ({}). Reinstall Habibi.",
                worker.display()
            ));
        }
        let mut child = Command::new(worker)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("The notes worker could not start: {e}"))?;
        let stdin = child.stdin.take().expect("piped");
        let stdout = BufReader::new(child.stdout.take().expect("piped"));
        // Keep the tail of stderr for error messages, without letting the pipe fill up.
        let stderr = Arc::new(Mutex::new(String::new()));
        if let Some(mut err) = child.stderr.take() {
            let tail = stderr.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                while let Ok(n) = err.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    let mut t = tail.lock().unwrap();
                    t.push_str(&String::from_utf8_lossy(&buf[..n]));
                    if t.len() > 4000 {
                        let cut = t.len() - 2000;
                        let cut = (cut..t.len())
                            .find(|i| t.is_char_boundary(*i))
                            .unwrap_or(t.len());
                        *t = t[cut..].to_string();
                    }
                }
            });
        }
        Ok(Self {
            name: name.to_string(),
            model: model.to_path_buf(),
            child: Arc::new(Mutex::new(child)),
            stdin,
            stdout,
            stderr,
            stopped: Default::default(),
        })
    }

    /// The worker's process id (for tests that watch its memory).
    pub fn pid(&self) -> u32 {
        self.child.lock().unwrap().id()
    }
}

/// `HABIBI_LLAMA_CPU=1` keeps llama.cpp off the GPU (CI runners have no usable Metal).
pub fn llama_use_gpu() -> bool {
    std::env::var("HABIBI_LLAMA_CPU").as_deref() != Ok("1")
}

impl NotesBackend for LocalWorker {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn on_device(&self) -> bool {
        true
    }

    fn chunk_budget(&self) -> usize {
        // About 5,000 tokens of transcript (bytes ÷ 3 over-counts tokens), leaving
        // room in the 8,192-token context for the instructions and the answer.
        15_000
    }

    fn generate(
        &mut self,
        req: &GenRequest,
        progress: &dyn Fn(u32),
    ) -> Result<GenOutput, BackendError> {
        use std::sync::atomic::Ordering;
        let msg = WorkerRequest {
            model: &self.model.to_string_lossy(),
            prompt: super::qwen_prompt(&req.system, &req.user),
            grammar: req.grammar,
            max_tokens: req.max_tokens,
            ctx_cap: LOCAL_CTX_CAP,
            gpu: llama_use_gpu(),
            threads: 4,
            seed: 1,
            temperature: 0.2,
        };
        let line = serde_json::to_string(&msg).map_err(|e| BackendError::Failed(e.to_string()))?;
        let died = |this: &Self| {
            if this.stopped.load(Ordering::SeqCst) {
                return BackendError::Cancelled;
            }
            let tail = this.stderr.lock().unwrap().trim().to_string();
            let last = tail.lines().last().unwrap_or("").to_string();
            BackendError::Failed(format!(
                "The notes model stopped unexpectedly{}. It may have run out of memory: close some apps and try again.",
                if last.is_empty() {
                    String::new()
                } else {
                    format!(" ({last})")
                }
            ))
        };
        if writeln!(self.stdin, "{line}")
            .and_then(|_| self.stdin.flush())
            .is_err()
        {
            return Err(died(self));
        }
        let mut buf = String::new();
        loop {
            buf.clear();
            match self.stdout.read_line(&mut buf) {
                Ok(0) | Err(_) => return Err(died(self)),
                Ok(_) => {}
            }
            let Ok(ev) = serde_json::from_str::<WorkerEvent>(buf.trim()) else {
                continue;
            };
            match ev {
                WorkerEvent::Loaded => progress(0),
                WorkerEvent::Progress { tokens } => progress(tokens),
                WorkerEvent::TooLong => return Err(BackendError::TooLong),
                WorkerEvent::Error { message } => return Err(BackendError::Failed(message)),
                WorkerEvent::Done { text, finish } => {
                    return Ok(GenOutput {
                        text,
                        finish: if finish == "stop" {
                            Finish::Stop
                        } else {
                            Finish::Length
                        },
                    });
                }
            }
        }
    }

    fn stopper(&self) -> Stopper {
        let child = self.child.clone();
        let stopped = self.stopped.clone();
        Box::new(move || {
            stopped.store(true, std::sync::atomic::Ordering::SeqCst);
            let _ = child.lock().unwrap().kill();
        })
    }
}

impl Drop for LocalWorker {
    /// The model's memory is returned to macOS when the worker exits: make
    /// sure it has, before anything else may load.
    fn drop(&mut self) {
        let mut c = self.child.lock().unwrap();
        let _ = c.kill();
        let _ = c.wait();
    }
}
