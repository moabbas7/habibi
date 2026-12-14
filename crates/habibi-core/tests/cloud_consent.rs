//! Cloud notes send nothing without consent: not without a key, not without
//! the user's approval of that exact request, and "don't ask again" covers
//! only the service it was given for. A local HTTP server stands in for the
//! service and counts what reaches it.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use habibi_core::engine::ModelSlot;
use habibi_core::meeting::TranscriptLine;
use habibi_core::notes::NotesLanguage;
use habibi_core::notes::backend::NotesBackend;
use habibi_core::notes::cloud::{self, CloudBackend, CloudConfig, Consent, Provider};
use habibi_core::notes::runner::{self, NotesJob, RunControl, RunError};
use habibi_core::secrets::{MemoryStore, SecretStore};

#[derive(Debug, Clone)]
struct Received {
    path: String,
    headers: Vec<(String, String)>,
    body: String,
}

struct Server {
    base: String,
    got: Arc<Mutex<Vec<Received>>>,
}

/// A server that answers every POST with `reply`.
fn server(reply: &'static str) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!(
        "http://127.0.0.1:{}/v1",
        listener.local_addr().unwrap().port()
    );
    let got = Arc::new(Mutex::new(vec![]));
    let g = got.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let mut reader = BufReader::new(conn.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let path = first.split_whitespace().nth(1).unwrap_or("").to_string();
            let mut headers = vec![];
            let mut len = 0;
            loop {
                let mut l = String::new();
                reader.read_line(&mut l).unwrap();
                let l = l.trim_end();
                if l.is_empty() {
                    break;
                }
                let (k, v) = l.split_once(':').unwrap();
                let (k, v) = (k.trim().to_lowercase(), v.trim().to_string());
                if k == "content-length" {
                    len = v.parse().unwrap();
                }
                headers.push((k, v));
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            g.lock().unwrap().push(Received {
                path,
                headers,
                body: String::from_utf8(body).unwrap(),
            });
            let mut conn = conn;
            let _ = write!(
                conn,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                reply.len(),
                reply
            );
        }
    });
    Server { base, got }
}

const ANTHROPIC_REPLY: &str = r#"{"id":"msg_1","type":"message","role":"assistant","content":[{"type":"text","text":"{\"summary\": \"Mona asked for the plan.\", \"decisions\": [], \"action_items\": [{\"task\": \"Send the plan\", \"owner\": \"Mona\", \"due\": \"Thursday\", \"lines\": [1]}]}"}],"stop_reason":"end_turn"}"#;
const OPENAI_REPLY: &str = r#"{"choices":[{"index":0,"message":{"role":"assistant","content":"{\"summary\": \"Short.\", \"decisions\": [], \"action_items\": []}"},"finish_reason":"stop"}]}"#;
const CUT_OFF_REPLY: &str =
    r#"{"content":[{"type":"text","text":"{\"summary\": \"Mona"}],"stop_reason":"max_tokens"}"#;

fn job() -> NotesJob {
    NotesJob {
        lines: vec![TranscriptLine {
            time: "00:00:04".into(),
            speaker: "You".into(),
            text: "Mona, send the plan by Thursday.".into(),
        }],
        meeting_language: "en".into(),
        language: NotesLanguage::English,
    }
}

fn config(server: &Server, provider: Provider) -> CloudConfig {
    CloudConfig {
        provider,
        base_url: server.base.clone(),
        model: "test-model".into(),
    }
}

/// Run a cloud notes job the way the app does.
fn run(
    config: &CloudConfig,
    key: Option<&str>,
    consent: Consent,
) -> Result<habibi_core::notes::Notes, RunError> {
    let store = MemoryStore::default();
    if let Some(k) = key {
        store.set(&config.service_id(), k).unwrap();
    }
    let slot = ModelSlot::new();
    runner::run(
        &job(),
        &slot,
        || Ok(vec![]),
        || {
            let key = store.get(&config.service_id())?.unwrap_or_default();
            Ok(Box::new(CloudBackend::new(config.clone(), key, consent)?) as Box<dyn NotesBackend>)
        },
        &RunControl::default(),
        &|_| {},
    )
    .map(|(n, _)| n)
}

#[test]
fn nothing_is_sent_without_approval() {
    let s = server(ANTHROPIC_REPLY);
    let c = config(&s, Provider::Anthropic);
    let r = run(&c, Some("sk-test"), Consent::default());
    assert!(
        matches!(r, Err(RunError::Failed(ref m)) if m.contains("Nothing was sent")),
        "{r:?}"
    );

    // A token for a different request (an earlier preview, another meeting).
    let mut other = job();
    other.lines[0].text = "Something else.".into();
    let stale = cloud::preview(&c, &other.cloud_request()).token;
    let r = run(
        &c,
        Some("sk-test"),
        Consent {
            token: Some(stale),
            trusted: false,
        },
    );
    assert!(r.is_err());

    // A token for this request, but approved for another service.
    let elsewhere = CloudConfig {
        base_url: "https://example.com/v1".into(),
        ..c.clone()
    };
    let wrong_service = cloud::preview(&elsewhere, &job().cloud_request()).token;
    let r = run(
        &c,
        Some("sk-test"),
        Consent {
            token: Some(wrong_service),
            trusted: false,
        },
    );
    assert!(r.is_err());

    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        s.got.lock().unwrap().len(),
        0,
        "a request reached the service without consent"
    );
}

#[test]
fn nothing_is_sent_without_a_key() {
    let s = server(ANTHROPIC_REPLY);
    let c = config(&s, Provider::Anthropic);
    let token = cloud::preview(&c, &job().cloud_request()).token;
    let r = run(
        &c,
        None,
        Consent {
            token: Some(token),
            trusted: true,
        },
    );
    assert!(
        matches!(r, Err(RunError::Failed(ref m)) if m.contains("No API key")),
        "{r:?}"
    );
    assert_eq!(s.got.lock().unwrap().len(), 0);
}

#[test]
fn the_approved_preview_is_exactly_what_is_sent() {
    let s = server(ANTHROPIC_REPLY);
    let c = config(&s, Provider::Anthropic);
    let preview = cloud::preview(&c, &job().cloud_request());
    assert_eq!(preview.url, format!("{}/messages", s.base));
    assert!(preview.body.contains("Mona, send the plan by Thursday."));
    assert!(
        !preview.body.contains("sk-test"),
        "the key is not part of what is shown"
    );

    let notes = run(
        &c,
        Some("sk-test"),
        Consent {
            token: Some(preview.token.clone()),
            trusted: false,
        },
    )
    .unwrap();
    let got = s.got.lock().unwrap().clone();
    assert_eq!(got.len(), 1, "one request, the approved one");
    assert_eq!(got[0].path, "/v1/messages");
    assert_eq!(
        got[0].body, preview.body,
        "sent body differs from the preview"
    );
    let header = |k: &str| {
        got[0]
            .headers
            .iter()
            .find(|(h, _)| h == k)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(header("authorization").as_deref(), Some("Bearer sk-test"));
    assert_eq!(
        header("anthropic-version").as_deref(),
        Some(cloud::ANTHROPIC_VERSION)
    );
    let body: serde_json::Value = serde_json::from_str(&got[0].body).unwrap();
    assert_eq!(body["model"], "test-model");
    assert_eq!(body["max_tokens"], cloud::CLOUD_MAX_TOKENS);
    assert!(
        body.get("temperature").is_none(),
        "API version 2026-10-21 rejects sampling parameters"
    );
    // The answer went through the same fact check as local notes.
    assert_eq!(notes.action_items[0].owner.as_deref(), Some("Mona"));
    assert_eq!(notes.action_items[0].times, vec!["00:00:04"]);
    assert!(!notes.meta.on_device);
}

#[test]
fn dont_ask_again_covers_only_its_own_service() {
    let s = server(OPENAI_REPLY);
    let c = config(&s, Provider::Openai);
    let trusted = vec![c.service_id()];
    run(
        &c,
        Some("sk-test"),
        Consent::for_service(&c, &trusted, None),
    )
    .unwrap();
    let got = s.got.lock().unwrap().clone();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].path, "/v1/chat/completions");
    let body: serde_json::Value = serde_json::from_str(&got[0].body).unwrap();
    assert_eq!(body["max_completion_tokens"], cloud::CLOUD_MAX_TOKENS);
    assert_eq!(body["messages"][0]["role"], "system");

    // Another service (here: the same server reached as "localhost") is not trusted.
    let other = CloudConfig {
        base_url: s.base.replace("127.0.0.1", "localhost"),
        ..c.clone()
    };
    assert_ne!(other.service_id(), c.service_id());
    let r = run(
        &other,
        Some("sk-test"),
        Consent::for_service(&other, &trusted, None),
    );
    assert!(r.is_err());
    assert_eq!(s.got.lock().unwrap().len(), 1);
}

#[test]
fn a_cut_off_answer_is_reported_not_saved() {
    let s = server(CUT_OFF_REPLY);
    let c = config(&s, Provider::Anthropic);
    let r = run(
        &c,
        Some("k"),
        Consent::for_service(&c, &[c.service_id()], None),
    );
    assert!(
        matches!(r, Err(RunError::Failed(ref m)) if m.contains("cut off")),
        "{r:?}"
    );
}

#[test]
fn a_meeting_told_nothing_is_uploaded_always_asks() {
    let s = server(OPENAI_REPLY);
    let c = config(&s, Provider::Openai);
    let trusted = vec![c.service_id()];
    // "Don't ask again" was ticked, but the user told this meeting's
    // participants that nothing would be uploaded: without an approved
    // preview, nothing is sent.
    let consent = Consent::for_meeting(&c, &trusted, None, true);
    assert!(!consent.trusted);
    assert!(run(&c, Some("sk-test"), consent).is_err());
    assert!(s.got.lock().unwrap().is_empty(), "nothing was sent");
    // With the preview approved for this send, it goes.
    let token = cloud::preview(&c, &job().cloud_request()).token;
    run(
        &c,
        Some("sk-test"),
        Consent::for_meeting(&c, &trusted, Some(token), true),
    )
    .unwrap();
    assert_eq!(s.got.lock().unwrap().len(), 1);
}
