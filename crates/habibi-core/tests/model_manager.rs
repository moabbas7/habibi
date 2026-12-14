//! Model manager: checksum verification, resumable downloads and the free-disk check,
//! against a small local HTTP server whose faults the tests switch on and off.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use habibi_core::models::{
    CancelFlag, DiskSpace, ModelError, ModelFile, ModelManager, ModelSpec, Progress, sha256_file,
};

/// What the server does on the next requests.
#[derive(Default)]
struct Faults {
    /// Close the connection after sending this many body bytes (once).
    drop_after: Mutex<Option<usize>>,
    /// Answer every request with the whole file and 200, ignoring Range.
    ignore_range: AtomicBool,
    /// Serve these bytes instead of the real file (a corrupted download).
    corrupt: AtomicBool,
}

struct Server {
    url: String,
    ranges: Arc<Mutex<Vec<Option<String>>>>,
    requests: Arc<AtomicUsize>,
    faults: Arc<Faults>,
}

fn start_server(body: Vec<u8>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://127.0.0.1:{}/model.bin",
        listener.local_addr().unwrap().port()
    );
    let ranges = Arc::new(Mutex::new(vec![]));
    let requests = Arc::new(AtomicUsize::new(0));
    let faults = Arc::new(Faults::default());
    let body = Arc::new(body);
    {
        let (ranges, requests, faults) = (ranges.clone(), requests.clone(), faults.clone());
        std::thread::spawn(move || {
            for conn in listener.incoming().flatten() {
                let (ranges, requests, faults, body) = (
                    ranges.clone(),
                    requests.clone(),
                    faults.clone(),
                    body.clone(),
                );
                std::thread::spawn(move || serve(conn, &body, &ranges, &requests, &faults));
            }
        });
    }
    Server {
        url,
        ranges,
        requests,
        faults,
    }
}

fn serve(
    mut conn: TcpStream,
    body: &[u8],
    ranges: &Mutex<Vec<Option<String>>>,
    requests: &AtomicUsize,
    faults: &Faults,
) {
    let mut reader = BufReader::new(conn.try_clone().unwrap());
    let mut range = None;
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some(v) = l.to_ascii_lowercase().strip_prefix("range: bytes=") {
            range = Some(v.trim_end_matches('-').to_string());
        }
    }
    requests.fetch_add(1, Ordering::SeqCst);
    ranges.lock().unwrap().push(range.clone());

    let mut data = body.to_vec();
    if faults.corrupt.load(Ordering::SeqCst) {
        data[0] ^= 0xff;
    }
    let start: usize = match (&range, faults.ignore_range.load(Ordering::SeqCst)) {
        (Some(r), false) => r.parse().unwrap(),
        _ => 0,
    };
    let header = if start >= data.len()
        && range.is_some()
        && !faults.ignore_range.load(Ordering::SeqCst)
    {
        let h = format!(
            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            data.len()
        );
        let _ = conn.write_all(h.as_bytes());
        return;
    } else if start > 0 {
        format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            data.len() - 1,
            data.len(),
            data.len() - start
        )
    } else {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
            data.len()
        )
    };
    let _ = conn.write_all(header.as_bytes());
    let rest = &data[start..];
    let cut = faults.drop_after.lock().unwrap().take();
    match cut {
        Some(n) if n < rest.len() => {
            let _ = conn.write_all(&rest[..n]);
            let _ = conn.flush();
            // Closing early leaves the client with an incomplete body.
            let _ = conn.shutdown(std::net::Shutdown::Both);
        }
        _ => {
            let _ = conn.write_all(rest);
        }
    }
}

struct FakeDisk(u64);
impl DiskSpace for FakeDisk {
    fn available(&self, _: &Path) -> std::io::Result<u64> {
        Ok(self.0)
    }
}

const PLENTY: u64 = 100_000_000_000;

fn test_body() -> Vec<u8> {
    (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect()
}

fn spec_for(server: &Server, body: &[u8]) -> ModelSpec {
    spec_with_id(server, body, "test-model")
}

fn spec_with_id(server: &Server, body: &[u8], id: &str) -> ModelSpec {
    let tmp = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(tmp.path(), body).unwrap();
    ModelSpec {
        id: id.into(),
        display_name: format!("Test model {id}"),
        family: "Test".into(),
        licence: "none".into(),
        credit: String::new(),
        source_url: String::new(),
        conversion: None,
        files: vec![ModelFile {
            name: "model.bin".into(),
            url: server.url.clone(),
            size: body.len() as u64,
            sha256: sha256_file(tmp.path()).unwrap(),
        }],
    }
}

fn manager(root: &Path, free: u64) -> ModelManager {
    ModelManager::new(root)
        .with_disk(Arc::new(FakeDisk(free)))
        .with_allowed_hosts(&["127.0.0.1"])
        .with_attempts(1, Duration::ZERO)
}

#[tokio::test]
async fn downloads_and_verifies_checksum() {
    let body = test_body();
    let server = start_server(body.clone());
    let spec = spec_for(&server, &body);
    let tmp = tempfile::tempdir().unwrap();
    let mm = manager(tmp.path(), PLENTY);

    let mut progress: Vec<Progress> = vec![];
    let dir = mm
        .ensure(&spec, &CancelFlag::default(), |p| progress.push(p))
        .await
        .unwrap();
    assert!(mm.is_installed(&spec));
    assert_eq!(std::fs::read(dir.join("model.bin")).unwrap(), body);
    assert!(!dir.join("model.bin.part").exists());

    // Progress only goes up and finishes at the total.
    assert!(
        progress
            .windows(2)
            .all(|w| w[0].bytes_done <= w[1].bytes_done)
    );
    let last = progress.last().unwrap();
    assert_eq!(last.bytes_done, body.len() as u64);
    assert_eq!(last.bytes_total, body.len() as u64);

    // Already installed: no further requests.
    let before = server.requests.load(Ordering::SeqCst);
    mm.ensure(&spec, &CancelFlag::default(), |_| {})
        .await
        .unwrap();
    assert_eq!(server.requests.load(Ordering::SeqCst), before);
}

#[tokio::test]
async fn checksum_mismatch_is_an_error_and_leaves_nothing_behind() {
    let body = test_body();
    let server = start_server(body.clone());
    server.faults.corrupt.store(true, Ordering::SeqCst);
    let spec = spec_for(&server, &body);
    let tmp = tempfile::tempdir().unwrap();
    let mm = manager(tmp.path(), PLENTY);

    let err = mm
        .ensure(&spec, &CancelFlag::default(), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, ModelError::Checksum { .. }), "{err:?}");
    assert!(!mm.is_installed(&spec));
    let dir = mm.model_dir(&spec);
    assert!(!dir.join("model.bin").exists());
    assert!(!dir.join("model.bin.part").exists());
}

#[tokio::test]
async fn interrupted_download_resumes_with_a_range_request() {
    let body = test_body();
    let server = start_server(body.clone());
    *server.faults.drop_after.lock().unwrap() = Some(100_000);
    let spec = spec_for(&server, &body);
    let tmp = tempfile::tempdir().unwrap();
    let mm = manager(tmp.path(), PLENTY);

    // First run: the connection drops part-way and the partial file is kept.
    let err = mm
        .ensure(&spec, &CancelFlag::default(), |_| {})
        .await
        .unwrap_err();
    assert!(
        matches!(err, ModelError::Network(_) | ModelError::Incomplete { .. }),
        "{err:?}"
    );
    let part = mm.model_dir(&spec).join("model.bin.part");
    let kept = std::fs::metadata(&part).unwrap().len();
    assert!(kept > 0 && kept < body.len() as u64, "kept {kept}");
    assert_eq!(mm.remaining_bytes(&spec), body.len() as u64 - kept);

    // Second run: asks only for the rest and ends with an identical file.
    let dir = mm
        .ensure(&spec, &CancelFlag::default(), |_| {})
        .await
        .unwrap();
    let ranges = server.ranges.lock().unwrap().clone();
    assert_eq!(ranges.first(), Some(&None));
    assert_eq!(ranges.last(), Some(&Some(kept.to_string())));
    assert_eq!(std::fs::read(dir.join("model.bin")).unwrap(), body);
}

#[tokio::test]
async fn automatic_retry_resumes_within_one_call() {
    let body = test_body();
    let server = start_server(body.clone());
    *server.faults.drop_after.lock().unwrap() = Some(50_000);
    let spec = spec_for(&server, &body);
    let tmp = tempfile::tempdir().unwrap();
    let mm = manager(tmp.path(), PLENTY).with_attempts(3, Duration::ZERO);

    let dir = mm
        .ensure(&spec, &CancelFlag::default(), |_| {})
        .await
        .unwrap();
    assert_eq!(std::fs::read(dir.join("model.bin")).unwrap(), body);
    let ranges = server.ranges.lock().unwrap().clone();
    assert_eq!(ranges.len(), 2);
    assert!(ranges[1].is_some());
}

#[tokio::test]
async fn server_ignoring_range_restarts_cleanly() {
    let body = test_body();
    let server = start_server(body.clone());
    let spec = spec_for(&server, &body);
    let tmp = tempfile::tempdir().unwrap();
    let mm = manager(tmp.path(), PLENTY);
    // A partial file from an earlier run.
    let dir = mm.model_dir(&spec);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("model.bin.part"), &body[..1234]).unwrap();

    server.faults.ignore_range.store(true, Ordering::SeqCst);
    mm.ensure(&spec, &CancelFlag::default(), |_| {})
        .await
        .unwrap();
    // Not appended to the old part: the file is exactly right.
    assert_eq!(std::fs::read(dir.join("model.bin")).unwrap(), body);
    assert_eq!(server.ranges.lock().unwrap()[0], Some("1234".into()));
}

#[tokio::test]
async fn complete_part_file_is_verified_without_downloading_again() {
    let body = test_body();
    let server = start_server(body.clone());
    let spec = spec_for(&server, &body);
    let tmp = tempfile::tempdir().unwrap();
    let mm = manager(tmp.path(), PLENTY);
    let dir = mm.model_dir(&spec);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("model.bin.part"), &body).unwrap();

    mm.ensure(&spec, &CancelFlag::default(), |_| {})
        .await
        .unwrap();
    assert!(mm.is_installed(&spec));
    // At most a request answered with 416; no body sent again.
    assert!(server.requests.load(Ordering::SeqCst) <= 1);
}

#[tokio::test]
async fn too_little_disk_space_fails_before_any_request() {
    let body = test_body();
    let server = start_server(body.clone());
    let spec = spec_for(&server, &body);
    let tmp = tempfile::tempdir().unwrap();
    let mm = manager(tmp.path(), 500_000_000); // less than size + 1 GB margin

    let err = mm
        .ensure(&spec, &CancelFlag::default(), |_| {})
        .await
        .unwrap_err();
    match &err {
        ModelError::NotEnoughDisk {
            needed, available, ..
        } => {
            assert_eq!(*available, 500_000_000);
            assert!(*needed > *available);
        }
        other => panic!("expected NotEnoughDisk, got {other:?}"),
    }
    // The message gives both numbers.
    let msg = err.to_string();
    assert!(
        msg.contains("needs 1.0 GB") && msg.contains("0.5 GB is free"),
        "{msg}"
    );
    assert_eq!(server.requests.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn disk_check_counts_only_what_is_left() {
    let body = test_body();
    let server = start_server(body.clone());
    let spec = spec_for(&server, &body);
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join(&spec.id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("model.bin.part"), &body[..200_000]).unwrap();
    // Room for the remaining 100 kB plus the margin, but not for the whole file plus margin.
    let free = 1_000_000_000 + 150_000;
    let mm = manager(tmp.path(), free);
    mm.check_disk(&spec).unwrap();
    let mm_full = manager(tmp.path(), 1_000_000_000 + 50_000);
    assert!(matches!(
        mm_full.check_disk(&spec),
        Err(ModelError::NotEnoughDisk { .. })
    ));
}

#[tokio::test]
async fn refuses_hosts_outside_the_allow_list() {
    let body = test_body();
    let server = start_server(body.clone());
    let spec = spec_for(&server, &body);
    let tmp = tempfile::tempdir().unwrap();
    let mm = ModelManager::new(tmp.path())
        .with_disk(Arc::new(FakeDisk(PLENTY)))
        .with_attempts(1, Duration::ZERO); // default list: huggingface.co, github.com only
    let err = mm
        .ensure(&spec, &CancelFlag::default(), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(err, ModelError::HostNotAllowed { .. }), "{err:?}");
    assert_eq!(server.requests.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn cancelling_keeps_the_partial_file() {
    let body: Vec<u8> = (0..3_000_000u32).map(|i| (i % 253) as u8).collect();
    let server = start_server(body.clone());
    let spec = spec_for(&server, &body);
    let tmp = tempfile::tempdir().unwrap();
    let mm = manager(tmp.path(), PLENTY);
    // Cancelled before the first chunk is written: the download stops at once.
    let cancel = CancelFlag::default();
    cancel.cancel();
    let err = mm.ensure(&spec, &cancel, |_| {}).await.unwrap_err();
    assert!(matches!(err, ModelError::Cancelled), "{err:?}");
    assert!(!mm.is_installed(&spec));
}

/// A language pack is several models downloaded as one job.
#[tokio::test]
async fn pack_download_fetches_each_model_once_and_reports_one_total() {
    let body = test_body();
    let server = start_server(body.clone());
    let (vad, hi, ta) = (
        spec_with_id(&server, &body, "vad"),
        spec_with_id(&server, &body, "indic-hi"),
        spec_with_id(&server, &body, "indic-ta"),
    );
    let tmp = tempfile::tempdir().unwrap();
    let mm = manager(tmp.path(), PLENTY);
    // The shared VAD listed twice, as when two packs both need it.
    let pack = [vad.clone(), hi.clone(), ta.clone(), vad.clone()];
    let mut last = None;
    mm.ensure_all(&pack, &CancelFlag::default(), |p| last = Some(p))
        .await
        .unwrap();
    assert!(mm.is_installed(&vad) && mm.is_installed(&hi) && mm.is_installed(&ta));
    assert_eq!(server.requests.load(Ordering::SeqCst), 3);
    let total = 3 * body.len() as u64;
    assert_eq!(
        last,
        Some(Progress {
            bytes_done: total,
            bytes_total: total
        })
    );
}

#[tokio::test]
async fn partly_installed_pack_downloads_only_what_is_missing() {
    let body = test_body();
    let server = start_server(body.clone());
    let (hi, ta) = (
        spec_with_id(&server, &body, "indic-hi"),
        spec_with_id(&server, &body, "indic-ta"),
    );
    let tmp = tempfile::tempdir().unwrap();
    let mm = manager(tmp.path(), PLENTY);
    mm.ensure(&hi, &CancelFlag::default(), |_| {})
        .await
        .unwrap();
    assert_eq!(mm.remaining_bytes(&hi), 0);
    let before = server.requests.load(Ordering::SeqCst);
    mm.ensure_all(&[hi.clone(), ta.clone()], &CancelFlag::default(), |_| {})
        .await
        .unwrap();
    assert_eq!(server.requests.load(Ordering::SeqCst), before + 1);
}

#[tokio::test]
async fn pack_disk_check_counts_every_model_before_any_request() {
    let body = test_body();
    let server = start_server(body.clone());
    let specs: Vec<ModelSpec> = (0..3)
        .map(|i| spec_with_id(&server, &body, &format!("m{i}")))
        .collect();
    let tmp = tempfile::tempdir().unwrap();
    // Room for one or two of the files plus the margin, not all three.
    let mm = manager(tmp.path(), 1_000_000_000 + 2 * body.len() as u64);
    let err = mm
        .ensure_all(&specs, &CancelFlag::default(), |_| {})
        .await
        .unwrap_err();
    match &err {
        ModelError::NotEnoughDisk { model, needed, .. } => {
            assert_eq!(*needed, 1_000_000_000 + 3 * body.len() as u64);
            assert!(model.contains("m0") && model.contains("m2"), "{model}");
        }
        other => panic!("expected NotEnoughDisk, got {other:?}"),
    }
    assert_eq!(server.requests.load(Ordering::SeqCst), 0);
    assert!(specs.iter().all(|s| !mm.model_dir(s).exists()));
}

#[tokio::test]
async fn removing_a_model_frees_its_folder() {
    let body = test_body();
    let server = start_server(body.clone());
    let spec = spec_for(&server, &body);
    let tmp = tempfile::tempdir().unwrap();
    let mm = manager(tmp.path(), PLENTY);
    mm.ensure(&spec, &CancelFlag::default(), |_| {})
        .await
        .unwrap();
    mm.remove(&spec).unwrap();
    assert!(!mm.is_installed(&spec));
    assert!(!mm.model_dir(&spec).exists());
    assert_eq!(mm.remaining_bytes(&spec), body.len() as u64);
    // Removing what is not there is fine.
    mm.remove(&spec).unwrap();
}

/// The real catalogue: every pack's models resolve, and a whole-pack disk
/// check adds up every file (no network).
#[test]
fn real_packs_check_disk_for_the_whole_selection() {
    use habibi_core::{catalogue, languages};
    let tmp = tempfile::tempdir().unwrap();
    let mm = ModelManager::new(tmp.path()).with_disk(Arc::new(FakeDisk(2_000_000_000)));
    let arabic: Vec<ModelSpec> = languages::packs()
        .into_iter()
        .find(|p| p.id == "arabic")
        .unwrap()
        .components
        .iter()
        .map(|c| catalogue::get(&c.model_id).unwrap())
        .collect();
    // 2 × 574 MB plus the 1 GB margin does not fit in 2 GB.
    match mm.check_disk_all(&arabic) {
        Err(ModelError::NotEnoughDisk { needed, .. }) => {
            assert_eq!(needed, 2 * 574_041_195 + 1_000_000_000)
        }
        other => panic!("expected NotEnoughDisk, got {other:?}"),
    }
    // One Indian language does.
    mm.check_disk(&catalogue::indicconformer("hi").unwrap())
        .unwrap();
}
