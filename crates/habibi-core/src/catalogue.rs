//! Every model this version of the app can download.
//!
//! Each file is pinned to a repository commit and its SHA-256, so a file that
//! changes upstream is refused rather than used. Sizes and checksums come from
//! the Hugging Face API at the pinned commit (an LFS file's oid is its SHA-256).
//!
//! Two sources are community conversions, checked against what
//! `docs/research.md` measured (same repository and commit):
//! - IndicConformer for sherpa-onnx, by Parismita Global Solutions (Apache-2.0)
//! - the Arabic-dialect Whisper turbo in ggml format, by JoaoZaokk (Apache-2.0)

use crate::models::{Conversion, ModelFile, ModelSpec};

pub const PARAKEET_EN_ID: &str = "parakeet-tdt-0.6b-v2-int8";
pub const SILERO_VAD_ID: &str = "silero-vad";
pub const WHISPER_TURBO_ID: &str = "whisper-large-v3-turbo-q5_0";
pub const WHISPER_AR_DIALECTAL_ID: &str = "whisper-large-v3-turbo-ar-dialectal-v2-q5_0";
pub const WHISPER_BASE_ID: &str = "whisper-base-q5_1";
pub const QWEN_2B_ID: &str = "qwen3.5-2b-q4_k_m";
pub const QWEN_4B_ID: &str = "qwen3.5-4b-q4_k_m";

/// The notes models' GGUF conversions, the same repositories and commits
/// research measured (docs/research.md §7).
const QWEN_2B_REPO: &str = "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF";
const QWEN_2B_COMMIT: &str = "f6d5376be1edb4d416d56da11e5397a961aca8ae";
const QWEN_4B_REPO: &str = "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF";
const QWEN_4B_COMMIT: &str = "e87f176479d0855a907a41277aca2f8ee7a09523";

/// Hugging Face mirror of the sherpa-onnx Parakeet export, pinned to a commit.
const PARAKEET_BASE: &str = "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/84b478d541cdbf0c296a7ab5f1e20a6f8f998114";

const INDIC_REPO: &str =
    "https://huggingface.co/parismitaglobalsolutions/indicconformer-sherpa-onnx";
const INDIC_COMMIT: &str = "9721eb71eea141fae0982cfcdb9dd2e3d4953c4a";

const WHISPER_CPP_REPO: &str = "https://huggingface.co/ggerganov/whisper.cpp";
const WHISPER_CPP_COMMIT: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";

const AR_DIALECTAL_REPO: &str =
    "https://huggingface.co/JoaoZaokk/whisper-large-v3-turbo-arabic-dialectal-v2-ggml";
const AR_DIALECTAL_COMMIT: &str = "da87605d9107bd2145166ede51fe3d7a24b1beb0";

/// The shared multilingual tokenizer of the 22 IndicConformer models.
const INDIC_TOKENS: (u64, &str) = (
    67_605,
    "ee60967630213f31951817ac8b402b92ec18cce80718a24a49b388e56672dfb2",
);

/// IndicConformer, one int8 CTC model per scheduled language: (code, size, SHA-256).
pub const INDIC_MODELS: [(&str, u64, &str); 22] = [
    (
        "as",
        197_595_509,
        "b8c027e8ab6c9f64417a879b85c61254aefc3557b1875bf793fb5a33abb20426",
    ),
    (
        "bn",
        197_595_578,
        "e9120a534f69df065314be468bf15579f1b92a4cd8c07ad119b80b69244718a8",
    ),
    (
        "brx",
        197_584_960,
        "05e4681819eccb06a39d0481828d52b90619171313ef6d7677db6842d205b177",
    ),
    (
        "doi",
        197_584_880,
        "cf2031118dcdd3eacb0738e7dd45a749770d276a6217f4e6f56e7175a44f2bbd",
    ),
    (
        "gu",
        197_595_461,
        "822ed7f0b809bbd479275bf91c913d05564b88c0d082bbcba2f37999b88cb598",
    ),
    (
        "hi",
        197_595_593,
        "915c71e04dd7e5378a4057fdebb252b3a587188e4e99db6d7ce0909ad5ad05fa",
    ),
    (
        "kn",
        197_595_728,
        "b226ce7e4ea35b0dd66991964bd00e011b6b14b0fcdf4f7d1cccd777781c94dc",
    ),
    (
        "kok",
        197_585_030,
        "34c952a5817bef09bc118999598fa035b96c5c1900881a2bc438026bf480db07",
    ),
    (
        "ks",
        197_584_968,
        "d800d7bc4fd4adda9e1ec5ba3fcceb0539347cbe1b6fdf91deda90cc0bae2a6b",
    ),
    (
        "mai",
        197_585_045,
        "27a6cee11bf20679821aa079e49694c5989ae16c9b7a58ea6f2052f80acff2bd",
    ),
    (
        "ml",
        197_595_555,
        "dcbdfa9f773db910508b40b703cb76c5974e8d4c6f123ea81265b40853c3f0c2",
    ),
    (
        "mni",
        197_585_042,
        "885adb2d6d48ce413e54e37fa88b41bd5eb86c78020f898fd55a554fc04df7ec",
    ),
    (
        "mr",
        197_595_593,
        "1ea81e55c4b9b12624c9d02a5b9c1b6f7c871c78a55ff52d333f81cb5136eaf2",
    ),
    (
        "ne",
        197_585_135,
        "fbbc564e369046fd788d4150192a7e47c4e675346ec3f1b78002937fb3ccfb56",
    ),
    (
        "or",
        197_584_928,
        "31730e06bd186bca5c3214003c2a0b5eeb3234d079b5b81aa72547adbe1c9be7",
    ),
    (
        "pa",
        197_595_548,
        "ccd02e5ae7e71b6719de517c2819ce570247c1d9e79b3348e76cfd5eb3e5dbbc",
    ),
    (
        "sa",
        197_585_030,
        "08a878cdc31ef93c2a05545dbd0c44c5a95b3884d0754104beed984262a5b981",
    ),
    (
        "sat",
        197_584_818,
        "fc22b03c18bf911ce18ca1f7dafe8e5ccf2521f1a8c72596da22117cb8acf147",
    ),
    (
        "sd",
        197_584_945,
        "6529b3ffac5a159696b3fd34dddb6e3bda4f3cb7521307f817e201cdc37d20b3",
    ),
    (
        "ta",
        197_595_513,
        "abb7b59d706b8d27ba3fb5e5e3db7671c9e1a09bf7bc6122de507c60030e65fb",
    ),
    (
        "te",
        197_595_693,
        "710f176e33080f1be84b4f38bb5f33be3f522dcf4f191bf4d5cc89f7a85924f3",
    ),
    (
        "ur",
        197_585_089,
        "0239f1c371a38f7623f29a8d7bae79f91f16f58aba45ea67103630dbb425cb07",
    ),
];

fn file(base: &str, name: &str, size: u64, sha256: &str) -> ModelFile {
    ModelFile {
        name: name.to_string(),
        url: format!("{base}/{name}"),
        size,
        sha256: sha256.to_string(),
    }
}

/// A file stored under `name` but fetched from `path` inside the repository.
fn file_at(base: &str, path: &str, name: &str, size: u64, sha256: &str) -> ModelFile {
    ModelFile {
        name: name.to_string(),
        url: format!("{base}/{path}"),
        size,
        sha256: sha256.to_string(),
    }
}

/// NVIDIA Parakeet TDT 0.6B v2, int8 (English). About 660 MB.
pub fn parakeet_en() -> ModelSpec {
    ModelSpec {
        id: PARAKEET_EN_ID.into(),
        display_name: "English speech (Parakeet TDT 0.6B v2)".into(),
        family: "NVIDIA Parakeet TDT 0.6B v2".into(),
        licence: "CC-BY-4.0".into(),
        credit: "NVIDIA Parakeet TDT 0.6B v2, licensed under CC-BY-4.0. Converted to ONNX by the sherpa-onnx project.".into(),
        source_url: "https://huggingface.co/nvidia/parakeet-tdt-0.6b-v2".into(),
        conversion: None,
        files: vec![
            file(PARAKEET_BASE, "encoder.int8.onnx", 652_282_309, "92a10bd9c23936ea0566c29f963bc57c2a5df4261b6a8921c39abea66557ca8b"),
            file(PARAKEET_BASE, "decoder.int8.onnx", 7_257_753, "4d097bae3bac5c96018d5293ba39f1b657296102b142affda40378f38b020f41"),
            file(PARAKEET_BASE, "joiner.int8.onnx", 1_739_080, "77a29f3e5ac7d37074e0af465391b80f314015d5b97f0f90c6c7767f1d56f428"),
            file(PARAKEET_BASE, "tokens.txt", 9_384, "ec182b70dd42113aff6c5372c75cac58c952443eb22322f57bbd7f53977d497d"),
        ],
    }
}

/// Silero VAD (voice activity detection), about 0.6 MB. Needed by every language.
pub fn silero_vad() -> ModelSpec {
    ModelSpec {
        id: SILERO_VAD_ID.into(),
        display_name: "Voice activity detection (Silero VAD)".into(),
        family: "Silero VAD".into(),
        licence: "MIT".into(),
        credit: "Silero VAD, MIT licence.".into(),
        source_url: "https://github.com/snakers4/silero-vad".into(),
        conversion: None,
        files: vec![file(
            "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models",
            "silero_vad.onnx",
            643_854,
            "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6",
        )],
    }
}

pub fn indicconformer_id(lang: &str) -> String {
    format!("indicconformer-{lang}-int8")
}

/// AI4Bharat IndicConformer for one of the 22 scheduled languages, about 198 MB.
pub fn indicconformer(lang: &str) -> Option<ModelSpec> {
    let (code, size, sha) = INDIC_MODELS.iter().find(|(c, _, _)| *c == lang)?;
    let base = format!("{INDIC_REPO}/resolve/{INDIC_COMMIT}");
    Some(ModelSpec {
        id: indicconformer_id(code),
        display_name: format!("IndicConformer ({})", crate::languages::indic_name(code)),
        family: "AI4Bharat IndicConformer".into(),
        licence: "MIT".into(),
        credit: "IndicConformer by AI4Bharat, MIT licence, Copyright (c) AI4Bharat. Converted for sherpa-onnx by Parismita Global Solutions, published under Apache-2.0.".into(),
        source_url: "https://huggingface.co/ai4bharat/indic-conformer-600m-multilingual".into(),
        conversion: Some(Conversion {
            by: "Parismita Global Solutions".into(),
            licence: "Apache-2.0".into(),
            url: INDIC_REPO.into(),
            commit: INDIC_COMMIT.into(),
        }),
        files: vec![
            file_at(&base, &format!("{code}/model.int8.onnx"), "model.int8.onnx", *size, sha),
            file(&base, "tokens.txt", INDIC_TOKENS.0, INDIC_TOKENS.1),
        ],
    })
}

/// OpenAI Whisper large-v3-turbo, q5_0 for whisper.cpp, 574 MB. Used for formal
/// Arabic (MSA) and for Hinglish.
pub fn whisper_turbo() -> ModelSpec {
    let base = format!("{WHISPER_CPP_REPO}/resolve/{WHISPER_CPP_COMMIT}");
    ModelSpec {
        id: WHISPER_TURBO_ID.into(),
        display_name: "Whisper large-v3-turbo".into(),
        family: "OpenAI Whisper".into(),
        licence: "MIT".into(),
        credit: "Whisper by OpenAI, MIT licence, Copyright (c) 2022 OpenAI. Converted to ggml by the whisper.cpp project (MIT).".into(),
        source_url: "https://huggingface.co/openai/whisper-large-v3-turbo".into(),
        conversion: Some(Conversion {
            by: "the whisper.cpp project".into(),
            licence: "MIT".into(),
            url: WHISPER_CPP_REPO.into(),
            commit: WHISPER_CPP_COMMIT.into(),
        }),
        files: vec![file(
            &base,
            "ggml-large-v3-turbo-q5_0.bin",
            574_041_195,
            "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        )],
    }
}

/// Whisper large-v3-turbo fine-tuned on Arabic dialects (oddadmix), q5_0, 574 MB.
pub fn whisper_turbo_ar_dialectal() -> ModelSpec {
    let base = format!("{AR_DIALECTAL_REPO}/resolve/{AR_DIALECTAL_COMMIT}");
    ModelSpec {
        id: WHISPER_AR_DIALECTAL_ID.into(),
        display_name: "Whisper turbo, Arabic dialects (v2)".into(),
        family: "Whisper large-v3-turbo Arabic-dialectal v2".into(),
        licence: "Apache-2.0".into(),
        credit: "whisper-large-v3-turbo-arabic-dialectal-v2 by oddadmix, Apache-2.0, fine-tuned from OpenAI Whisper (MIT). The licence of its training data is not stated. Converted to ggml by JoaoZaokk, published under Apache-2.0.".into(),
        source_url: "https://huggingface.co/oddadmix/whisper-large-v3-turbo-arabic-dialectal-v2".into(),
        conversion: Some(Conversion {
            by: "JoaoZaokk".into(),
            licence: "Apache-2.0".into(),
            url: AR_DIALECTAL_REPO.into(),
            commit: AR_DIALECTAL_COMMIT.into(),
        }),
        files: vec![file(
            &base,
            "ggml-whisper-large-v3-turbo-arabic-dialectal-v2-q5_0.bin",
            574_041_195,
            "325b7dc691ac04174d91abbd58af74543236a146b87ea2f2f9ecfd9b260a9b6a",
        )],
    }
}

/// OpenAI Whisper base, q5_1, 60 MB: language detection only (English, Arabic, Hindi).
pub fn whisper_base_lid() -> ModelSpec {
    let base = format!("{WHISPER_CPP_REPO}/resolve/{WHISPER_CPP_COMMIT}");
    ModelSpec {
        id: WHISPER_BASE_ID.into(),
        display_name: "Language detection (Whisper base)".into(),
        family: "OpenAI Whisper".into(),
        licence: "MIT".into(),
        credit: "Whisper by OpenAI, MIT licence, Copyright (c) 2022 OpenAI. Converted to ggml by the whisper.cpp project (MIT).".into(),
        source_url: "https://huggingface.co/openai/whisper-base".into(),
        conversion: Some(Conversion {
            by: "the whisper.cpp project".into(),
            licence: "MIT".into(),
            url: WHISPER_CPP_REPO.into(),
            commit: WHISPER_CPP_COMMIT.into(),
        }),
        files: vec![file(
            &base,
            "ggml-base-q5_1.bin",
            59_707_625,
            "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898",
        )],
    }
}

/// A Qwen3.5 notes model: (id, size label, repo, commit, file, bytes, SHA-256).
fn qwen(
    id: &str,
    size: &str,
    repo: &str,
    commit: &str,
    name: &str,
    bytes: u64,
    sha: &str,
) -> ModelSpec {
    let base = format!("{repo}/resolve/{commit}");
    ModelSpec {
        id: id.into(),
        display_name: format!("Meeting notes (Qwen3.5-{size})"),
        family: format!("Qwen3.5-{size}"),
        licence: "Apache-2.0".into(),
        credit: format!(
            "Qwen3.5-{size} by the Qwen team, Alibaba Cloud, Apache-2.0. Quantised to GGUF (Q4_K_M) by Unsloth, published under Apache-2.0. Run with llama.cpp (MIT)."
        ),
        source_url: format!("https://huggingface.co/Qwen/Qwen3.5-{size}"),
        conversion: Some(Conversion {
            by: "Unsloth".into(),
            licence: "Apache-2.0".into(),
            url: repo.into(),
            commit: commit.into(),
        }),
        files: vec![file(&base, name, bytes, sha)],
    }
}

/// Qwen3.5-2B, Q4_K_M, 1.28 GB: the default notes model.
pub fn qwen_2b() -> ModelSpec {
    qwen(
        QWEN_2B_ID,
        "2B",
        QWEN_2B_REPO,
        QWEN_2B_COMMIT,
        "Qwen3.5-2B-Q4_K_M.gguf",
        1_280_835_840,
        "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223",
    )
}

/// Qwen3.5-4B, Q4_K_M, 2.74 GB: the optional "better notes" model.
pub fn qwen_4b() -> ModelSpec {
    qwen(
        QWEN_4B_ID,
        "4B",
        QWEN_4B_REPO,
        QWEN_4B_COMMIT,
        "Qwen3.5-4B-Q4_K_M.gguf",
        2_740_937_888,
        "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
    )
}

/// The notes models, default first.
pub fn notes_models() -> Vec<ModelSpec> {
    vec![qwen_2b(), qwen_4b()]
}

/// Every model the app may download.
pub fn all() -> Vec<ModelSpec> {
    let mut v = vec![
        parakeet_en(),
        silero_vad(),
        whisper_turbo(),
        whisper_turbo_ar_dialectal(),
        whisper_base_lid(),
        qwen_2b(),
        qwen_4b(),
    ];
    v.extend(
        INDIC_MODELS
            .iter()
            .filter_map(|(c, _, _)| indicconformer(c)),
    );
    v
}

/// Look a model up by id.
pub fn get(id: &str) -> Option<ModelSpec> {
    all().into_iter().find(|m| m.id == id)
}
