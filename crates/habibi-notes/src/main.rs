//! Habibi's notes worker.
//!
//! Runs a local notes model with llama.cpp, in its own process. The app starts
//! it only after the speech model has been freed, and kills it to cancel.
//! Reading one JSON request per line on stdin, it writes JSON events, one per
//! line, on stdout:
//!
//! ```text
//! -> {"model":"/…/Qwen3.5-2B-Q4_K_M.gguf","prompt":"…","grammar":"…","max_tokens":2048,"ctx_cap":8192,"gpu":true,"threads":4,"seed":1}
//! <- {"event":"loaded"}                  (first time a model is loaded)
//! <- {"event":"progress","tokens":64}
//! <- {"event":"done","text":"{…}","finish":"stop","prompt_tokens":812,"gen_tokens":403}
//! <- {"event":"too_long","prompt_tokens":9100,"limit":6144}
//! <- {"event":"error","message":"…"}
//! -> {"model":"/…gguf","info":true}       (describe the model instead of generating)
//! <- {"event":"info","chat_template":"…","n_ctx_train":262144}
//! ```
//!
//! `finish` is "stop" when the model ended its answer, and "length" when it
//! hit `max_tokens` first (the answer is cut off). The worker exits when stdin
//! closes. The prompt is used as given: the caller builds the chat template.

use std::io::{BufRead, Write};
use std::num::NonZeroU32;

use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::sampling::LlamaSampler;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Request {
    model: String,
    #[serde(default)]
    prompt: String,
    /// Answer with the model's chat template instead of generating.
    #[serde(default)]
    info: bool,
    #[serde(default)]
    grammar: Option<String>,
    #[serde(default)]
    max_tokens: u32,
    #[serde(default)]
    ctx_cap: u32,
    #[serde(default = "yes")]
    gpu: bool,
    #[serde(default = "four")]
    threads: i32,
    #[serde(default)]
    seed: u32,
    #[serde(default = "default_temp")]
    temperature: f32,
}

fn yes() -> bool {
    true
}
fn four() -> i32 {
    4
}
fn default_temp() -> f32 {
    0.2
}

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Event {
    Loaded,
    Progress {
        tokens: u32,
    },
    Done {
        text: String,
        finish: &'static str,
        prompt_tokens: u32,
        gen_tokens: u32,
    },
    TooLong {
        prompt_tokens: u32,
        limit: u32,
    },
    Error {
        message: String,
    },
    Info {
        chat_template: String,
        n_ctx_train: u32,
    },
}

fn send(ev: &Event) {
    let mut out = std::io::stdout().lock();
    let _ = serde_json::to_writer(&mut out, ev);
    let _ = out.write_all(b"\n");
    let _ = out.flush();
}

fn main() {
    let mut backend = match LlamaBackend::init() {
        Ok(b) => b,
        Err(e) => {
            send(&Event::Error {
                message: format!("llama.cpp could not start: {e}"),
            });
            return;
        }
    };
    // llama.cpp logs to stderr, which the app reads only on failure.
    backend.void_logs();
    let mut loaded: Option<(String, bool, LlamaModel)> = None;
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let req: Request = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                send(&Event::Error {
                    message: format!("bad request: {e}"),
                });
                continue;
            }
        };
        if loaded
            .as_ref()
            .is_none_or(|(p, gpu, _)| *p != req.model || *gpu != req.gpu)
        {
            loaded = None; // free the old model first
            if !std::path::Path::new(&req.model).is_file() {
                send(&Event::Error {
                    message: "The notes model file is missing. Download it again in Settings → Language packs → Meeting notes.".into(),
                });
                continue;
            }
            let params =
                LlamaModelParams::default().with_n_gpu_layers(if req.gpu { 999 } else { 0 });
            match LlamaModel::load_from_file(&backend, &req.model, &params) {
                Ok(m) => {
                    loaded = Some((req.model.clone(), req.gpu, m));
                    send(&Event::Loaded);
                }
                Err(e) => {
                    send(&Event::Error {
                        message: format!(
                            "The notes model could not be loaded ({e}). It may be damaged: remove it in Settings and download it again."
                        ),
                    });
                    continue;
                }
            }
        }
        let model = &loaded.as_ref().expect("loaded").2;
        if req.info {
            send(&Event::Info {
                chat_template: model
                    .chat_template(None)
                    .ok()
                    .and_then(|t| t.to_string().ok())
                    .unwrap_or_default(),
                n_ctx_train: model.n_ctx_train(),
            });
            continue;
        }
        let ev = generate(&backend, model, &req).unwrap_or_else(|message| Event::Error { message });
        send(&ev);
    }
}

fn generate(backend: &LlamaBackend, model: &LlamaModel, req: &Request) -> Result<Event, String> {
    let vocab = model.vocab();
    // The template's special tokens (<|im_start|> …) are parsed; no extra BOS.
    let tokens = vocab.tokenize(req.prompt.as_bytes(), false, true);
    let n_prompt = tokens.len() as u32;
    let limit = req.ctx_cap.saturating_sub(req.max_tokens);
    if n_prompt == 0 {
        return Err("empty prompt".into());
    }
    if n_prompt > limit {
        return Ok(Event::TooLong {
            prompt_tokens: n_prompt,
            limit,
        });
    }
    // Only as much context as this request needs: less memory for short meetings.
    let n_ctx = (n_prompt + req.max_tokens)
        .next_multiple_of(256)
        .min(req.ctx_cap);
    let n_batch = 512u32;
    let ctx_params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(n_ctx))
        .with_n_batch(n_batch)
        .with_n_ubatch(n_batch)
        .with_n_threads(req.threads)
        .with_n_threads_batch(req.threads);
    let mut ctx = model
        .new_context(backend, ctx_params)
        .map_err(|e| format!("could not create the model context: {e}"))?;

    // Prompt, in batches.
    let mut batch = LlamaBatch::new(n_batch as usize, 1);
    let last = tokens.len() - 1;
    for (start, chunk) in tokens.chunks(n_batch as usize).enumerate() {
        batch.clear();
        for (j, t) in chunk.iter().enumerate() {
            let pos = start * n_batch as usize + j;
            batch
                .add(*t, pos as i32, &[0], pos == last)
                .map_err(|e| e.to_string())?;
        }
        ctx.decode(&mut batch)
            .map_err(|e| format!("decode failed: {e}"))?;
    }

    // The sampling llama-server used in the research (temperature 0.2,
    // top-k 40, top-p 0.95, min-p 0.05), behind the grammar if one is given.
    let mut chain = vec![];
    if let Some(g) = &req.grammar {
        chain.push(
            LlamaSampler::grammar(model, g, "root").map_err(|e| format!("bad grammar: {e}"))?,
        );
    }
    chain.extend([
        LlamaSampler::top_k(40),
        LlamaSampler::top_p(0.95, 1),
        LlamaSampler::min_p(0.05, 1),
        LlamaSampler::temp(req.temperature),
        LlamaSampler::dist(req.seed),
    ]);
    let mut sampler = LlamaSampler::chain_simple(chain);

    let mut out: Vec<u8> = vec![];
    let mut pos = n_prompt as i32;
    let mut n_gen = 0u32;
    let mut finish = "length";
    let mut idx = batch.n_tokens() - 1;
    while n_gen < req.max_tokens {
        let token = sampler.sample(&ctx, idx);
        if vocab.is_eog(token) {
            finish = "stop";
            break;
        }
        out.extend(vocab.token_to_piece(token, false, None));
        n_gen += 1;
        if n_gen.is_multiple_of(32) {
            send(&Event::Progress { tokens: n_gen });
        }
        batch.clear();
        batch
            .add(token, pos, &[0], true)
            .map_err(|e| e.to_string())?;
        pos += 1;
        idx = 0;
        ctx.decode(&mut batch)
            .map_err(|e| format!("decode failed: {e}"))?;
    }
    Ok(Event::Done {
        text: String::from_utf8_lossy(&out).into_owned(),
        finish,
        prompt_tokens: n_prompt,
        gen_tokens: n_gen,
    })
}
