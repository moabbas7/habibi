// Fictional sample data for the showcase (README images and video only).
// Every person, company and meeting here is made up.

import type {
  AppInfo,
  Component,
  GeneralSettings,
  Language,
  Languages,
  MeetingDetail,
  MeetingSummary,
  NotesSettingsView,
  Packs,
  Segment,
  TranscriptLine,
} from "../src/lib/api";

const PARAKEET = "parakeet-tdt-0.6b-v2-int8";
const TURBO = "whisper-large-v3-turbo-q5_0";
const AR_DIALECTAL = "whisper-large-v3-turbo-ar-dialectal-v2-q5_0";
const BASE = "whisper-base-q5_1";
const QWEN_2B = "qwen3.5-2b-q4_k_m";
const QWEN_4B = "qwen3.5-4b-q4_k_m";

// The same lists as crates/habibi-core/src/languages.rs.
const INDIC: [string, string, string, Language["accuracy"], string, boolean][] = [
  ["as", "Assamese", "অসমীয়া", "not_measured", "as", false],
  ["bn", "Bengali", "বাংলা", "not_measured", "bn", false],
  ["brx", "Bodo", "बड़ो", "not_measured", "brx", false],
  ["doi", "Dogri", "डोगरी", "not_measured", "doi", false],
  ["gu", "Gujarati", "ગુજરાતી", "not_measured", "gu", false],
  ["hi", "Hindi", "हिन्दी", "good", "hi", false],
  ["kn", "Kannada", "ಕನ್ನಡ", "improving", "kn", false],
  ["kok", "Konkani", "कोंकणी", "not_measured", "kok", false],
  ["ks", "Kashmiri", "کٲشُر", "not_measured", "ks-Arab", true],
  ["mai", "Maithili", "मैथिली", "not_measured", "mai", false],
  ["ml", "Malayalam", "മലയാളം", "not_measured", "ml", false],
  ["mni", "Manipuri", "ꯃꯤꯇꯩꯂꯣꯟ", "not_measured", "mni-Mtei", false],
  ["mr", "Marathi", "मराठी", "not_measured", "mr", false],
  ["ne", "Nepali", "नेपाली", "not_measured", "ne", false],
  ["or", "Odia", "ଓଡ଼ିଆ", "not_measured", "or", false],
  ["pa", "Punjabi", "ਪੰਜਾਬੀ", "not_measured", "pa", false],
  ["sa", "Sanskrit", "संस्कृतम्", "not_measured", "sa", false],
  ["sat", "Santali", "ᱥᱟᱱᱛᱟᱲᱤ", "not_measured", "sat-Olck", false],
  ["sd", "Sindhi", "सिन्धी", "not_measured", "sd-Deva", false],
  ["ta", "Tamil", "தமிழ்", "improving", "ta", false],
  ["te", "Telugu", "తెలుగు", "not_measured", "te", false],
  ["ur", "Urdu", "اردو", "not_measured", "ur", true],
];

const DIALECTS: [string, string, string, Language["accuracy"]][] = [
  ["ar-eg", "Egyptian", "مصري", "improving"],
  ["ar-gulf-ae", "Gulf (Emirati)", "إماراتي", "improving"],
  ["ar-gulf-sa", "Gulf (Saudi)", "سعودي", "improving"],
  ["ar-lev", "Levantine", "شامي", "improving"],
  ["ar-iq", "Iraqi", "عراقي", "improving"],
  ["ar-ma", "Moroccan (Maghrebi)", "مغربي", "improving"],
  ["ar-ye", "Yemeni", "يمني", "improving"],
  ["ar-sd", "Sudanese", "سوداني", "improving"],
  ["ar-other", "Other or mixed dialect", "لهجة أخرى", "not_measured"],
];

const indicId = (code: string) => `indicconformer-${code}`;
const INSTALLED = new Set([PARAKEET, TURBO, AR_DIALECTAL, BASE, QWEN_2B, indicId("hi"), indicId("ta")]);

const languageList: Language[] = [
  { id: "en", name: "English", native_name: "English", pack: "en", model_id: PARAKEET, accuracy: "good", text_lang: "en", rtl: false, installed: true },
  ...INDIC.map(([code, name, native, accuracy, text_lang, rtl]): Language => ({
    id: code,
    name,
    native_name: native,
    pack: "indian",
    model_id: indicId(code),
    accuracy,
    text_lang,
    rtl,
    installed: INSTALLED.has(indicId(code)),
  })),
  { id: "hi-en", name: "Hinglish (Hindi with English)", native_name: "हिंग्लिश", pack: "indian", model_id: TURBO, accuracy: "improving", text_lang: "hi", rtl: false, installed: true },
  { id: "ar-msa", name: "Arabic: Modern Standard (formal)", native_name: "العربية الفصحى", pack: "arabic", model_id: TURBO, accuracy: "good", text_lang: "ar", rtl: true, installed: true },
  ...DIALECTS.map(([id, name, native, accuracy]): Language => ({
    id,
    name: `Arabic: ${name}`,
    native_name: native,
    pack: "arabic",
    model_id: AR_DIALECTAL,
    accuracy,
    text_lang: "ar",
    rtl: true,
    installed: true,
  })),
];

export const languages: Languages = {
  languages: languageList,
  detect_available: true,
  detectable: ["en", "ar-msa", "hi"],
  selected: "en",
  output_script: "native",
  vad_installed: true,
};

const credits = {
  parakeet: "NVIDIA Parakeet TDT 0.6B v2, licensed under CC-BY-4.0. Converted to ONNX by the sherpa-onnx project.",
  indic:
    "IndicConformer by AI4Bharat, MIT licence, Copyright (c) AI4Bharat. Converted for sherpa-onnx by Parismita Global Solutions, published under Apache-2.0.",
  whisper: "Whisper by OpenAI, MIT licence, Copyright (c) 2022 OpenAI. Converted to ggml by the whisper.cpp project (MIT).",
  dialectal:
    "whisper-large-v3-turbo-arabic-dialectal-v2 by oddadmix, Apache-2.0, fine-tuned from OpenAI Whisper (MIT). The licence of its training data is not stated. Converted to ggml by JoaoZaokk, published under Apache-2.0.",
  qwen: (size: string) =>
    `Qwen3.5-${size} by the Qwen team, Alibaba Cloud, Apache-2.0. Quantised to GGUF (Q4_K_M) by Unsloth, published under Apache-2.0. Run with llama.cpp (MIT).`,
};

function comp(model_id: string, label: string, size_bytes: number, licence: string, credit: string): Component {
  const installed = INSTALLED.has(model_id);
  return { model_id, label, size_bytes, remaining_bytes: installed ? 0 : size_bytes, installed, licence, credit, conversion: null };
}

export const packs: Packs = {
  packs: [
    {
      id: "en",
      name: "English",
      description: "English meetings.",
      pick_components: false,
      components: [comp(PARAKEET, "English", 661_288_526, "CC-BY-4.0", credits.parakeet)],
    },
    {
      id: "indian",
      name: "Indian languages",
      description: "All 22 scheduled languages of India, one download each, and Hinglish. Choose the ones you need.",
      pick_components: true,
      components: [
        ...INDIC.map(([code, name, native]) => comp(indicId(code), `${name} · ${native}`, 203_000_000, "MIT", credits.indic)),
        comp(TURBO, "Hinglish (Hindi with English)", 574_041_195, "MIT", credits.whisper),
      ],
    },
    {
      id: "arabic",
      name: "Arabic",
      description: "Arabic dialects, and formal Modern Standard Arabic.",
      pick_components: true,
      components: [
        comp(AR_DIALECTAL, "Dialects (Egyptian, Gulf, Levantine, Iraqi, Maghrebi, Yemeni, Sudanese)", 574_041_195, "Apache-2.0", credits.dialectal),
        comp(TURBO, "Modern Standard Arabic (formal)", 574_041_195, "MIT", credits.whisper),
      ],
    },
    {
      id: "detect",
      name: "Automatic language detection",
      description:
        "Tells English, Arabic and Hindi apart at the start of a meeting. Optional: you can always choose the language yourself.",
      pick_components: false,
      components: [comp(BASE, "English, Arabic or Hindi", 59_707_625, "MIT", credits.whisper)],
    },
    {
      id: "notes",
      name: "Meeting notes",
      description: "Writes a summary, decisions and action items on this Mac after a recording stops. Optional.",
      pick_components: true,
      components: [
        comp(QWEN_2B, "Notes (recommended): needs about 1.9 GB of free memory", 1_280_000_000, "Apache-2.0", credits.qwen("2B")),
        comp(QWEN_4B, "Better notes: slower, needs about 3.3 GB of free memory", 2_740_000_000, "Apache-2.0", credits.qwen("4B")),
      ],
    },
  ],
  vad_installed: true,
  vad_bytes: 2_327_524,
  downloading: false,
  free_bytes: 41_800_000_000,
  disk_margin_bytes: 1_000_000_000,
};

export const appInfo: AppInfo = {
  version: "0.1.0",
  meetings_dir: "~/Documents/Habibi",
  models_dir: "~/Library/Application Support/io.github.moabbas7.habibi/models",
  credits: [
    { name: "NVIDIA Parakeet TDT 0.6B v2", licence: "CC-BY-4.0", credit: credits.parakeet, source_url: "https://huggingface.co/nvidia/parakeet-tdt-0.6b-v2", conversion: null },
    { name: "IndicConformer", licence: "MIT", credit: credits.indic, source_url: "https://huggingface.co/ai4bharat/indic-conformer-600m-multilingual", conversion: null },
    { name: "Whisper large-v3-turbo", licence: "MIT", credit: credits.whisper, source_url: "https://huggingface.co/openai/whisper-large-v3-turbo", conversion: null },
  ],
};

export const notesSettings: NotesSettingsView = {
  settings: { language: "english", local_model: QWEN_2B, auto_after_recording: true, cloud: null, cloud_trusted: [] },
  has_key: false,
  models: [
    { id: QWEN_2B, name: "Qwen3.5-2B", installed: true },
    { id: QWEN_4B, name: "Qwen3.5-4B", installed: false },
  ],
  anthropic_default: { provider: "anthropic", base_url: "https://api.anthropic.com", model: "claude-sonnet-5-5" },
  openai_default_base: "https://api.openai.com/v1",
  running: null,
};

// The consent defaults for when cloud notes are set up: they say only what is
// always true (crates/habibi-core/src/consent.rs, default_message with cloud_ready).
export const consentTexts = {
  en: "Just so you know: I'm using Habibi to transcribe this meeting. The transcription happens on my device. Let me know if you'd prefer I didn't.",
  ar: "للعلم: أستخدم تطبيق Habibi لتفريغ هذا الاجتماع نصيًا، والتفريغ يتم على جهازي. أخبروني إن كنتم تفضّلون ألا أفعل.",
  hi: "बता दूँ: इस मीटिंग का ट्रांसक्रिप्ट Habibi से बन रहा है, और यह काम मेरे डिवाइस पर ही होता है। अगर आपको आपत्ति हो तो बता दीजिए।",
} as const;

export function generalSettings(remind: boolean): GeneralSettings {
  return {
    consent: { remind_on_start: remind, language: "en", custom: {} },
    audio_storage: "compressed",
    cloud_ready: true,
    defaults: [
      { language: "en", name: "English", text: consentTexts.en },
      { language: "ar", name: "العربية", text: consentTexts.ar },
      { language: "hi", name: "हिन्दी", text: consentTexts.hi },
    ],
  };
}

type Turn = [time: string, speaker: "You" | "Others", text: string];
const lines = (turns: Turn[]): TranscriptLine[] => turns.map(([time, speaker, text]) => ({ time, speaker, text }));

const english: Turn[] = [
  ["00:00:04", "You", "Thanks for joining. Let's lock the plan for the Lantern beta before the holidays."],
  ["00:00:11", "Others", "Sure. Design is done: Maya finished the onboarding screens on Friday."],
  ["00:00:19", "You", "Great. Then I'd like the beta to go out to the first 200 testers on the 6th of January."],
  ["00:00:27", "Others", "That works if the Arabic and Hindi translations land by the 2nd. Daniel is on that."],
  ["00:00:35", "You", "Okay, the 6th it is. Daniel owns the translations, due on the 2nd."],
  ["00:00:44", "Others", "One more thing: staging costs us about 900 dollars a month right now."],
  ["00:00:52", "You", "Can we shut down the old staging cluster? That should halve it."],
  ["00:00:59", "Others", "Yes, I'll do that this week."],
  ["00:01:06", "You", "And the press kit. Sara, could you draft it once the beta is out?"],
  ["00:01:14", "Others", "Happy to. I'll share a first draft by the 13th."],
];

const arabic: Turn[] = [
  ["00:00:03", "You", "صباح الخير يا جماعة، خلّينا نبدأ بحملة رمضان."],
  ["00:00:09", "Others", "تمام. التصميمات خلصت، وسلمى بعتت النسخة الأخيرة على الـ Drive امبارح."],
  ["00:00:17", "You", "حلو أوي. محتاجين نثبّت ميعاد الإطلاق، إيه رأيكم في أول فبراير؟"],
  ["00:00:25", "Others", "ممكن، بس الـ budget بتاع الإعلانات لسه ما اتوافقش عليه."],
  ["00:00:32", "You", "طيب، أنا هكلّم عمر النهارده وأرد عليكم بكرة."],
  ["00:00:39", "Others", "وكمان الفيديو محتاج subtitles بالإنجليزي عشان فريق دبي."],
  ["00:00:47", "You", "ماشي، يوسف هيمسك الموضوع ده، والـ deadline يوم الخميس."],
  ["00:00:55", "Others", "اتفقنا. هبعتلكم ملخص في الـ Zoom chat بعد الاجتماع."],
];

const hinglish: Turn[] = [
  ["00:00:02", "You", "चलो शुरू करते हैं। आज का एजेंडा है नए स्टोर का लॉन्च।"],
  ["00:00:08", "Others", "हाँ, पुणे वाला स्टोर लगभग रेडी है, बस इंटीरियर का थोड़ा काम बाकी है।"],
  ["00:00:15", "You", "ओपनिंग डेट बीस दिसंबर रखें? मेरे हिसाब से वो ठीक रहेगी।"],
  ["00:00:22", "Others", "बीस ठीक है, लेकिन सोशल मीडिया कैंपेन एक हफ़्ते पहले शुरू होना चाहिए।"],
  ["00:00:29", "You", "प्रिया, क्या तुम कैंपेन का प्लान शुक्रवार तक शेयर कर सकती हो?"],
  ["00:00:35", "Others", "हाँ बिल्कुल, मैं ड्राफ़्ट बना के भेज दूँगी।"],
  ["00:00:41", "You", "और बजट का क्या स्टेटस है?"],
  ["00:00:46", "Others", "करण ने फ़ाइनल नंबर्स भेज दिए हैं, मैं आज शाम तक रिव्यू कर लूँगी।"],
];

const summary = (id: string, title: string, started: string, duration_s: number | null, language: string, disk_bytes: number): MeetingSummary => ({
  id,
  title,
  started,
  duration_s,
  language,
  path: `~/Documents/Habibi/${id}`,
  imported_from: null,
  disk_bytes,
  told_no_upload: false,
});

const cite = (...idx: number[]) => ({ lines: idx, times: idx.map((i) => english[i][0]) });

export const meetings: Record<string, MeetingDetail> = {
  "2026-12-14 1500 Meeting": {
    summary: summary("2026-12-14 1500 Meeting", "Meeting, 14 Dec 2026, 15:00", "2026-12-14T15:00:00Z", 1680, "en", 14_200_000),
    lines: lines(english),
    notes: {
      summary:
        "The team agreed to release the Lantern beta to the first 200 testers on 6 January, once the Arabic and Hindi translations are in. Staging costs, about $900 a month, will come down by shutting the old staging cluster, and a press kit follows the beta.",
      summary_flags: [],
      decisions: [
        { text: "Release the beta to the first 200 testers on 6 January.", ...cite(2, 4), flags: [] },
        { text: "Shut down the old staging cluster to cut costs.", ...cite(6, 7), flags: [] },
      ],
      action_items: [
        { text: "Finish the Arabic and Hindi translations.", owner: "Daniel", due: "2 January", ...cite(3, 4), flags: [] },
        { text: "Shut down the old staging cluster.", due: "this week", ...cite(7), flags: [] },
        {
          text: "Draft the press kit with a $5,000 launch budget.",
          owner: "Sara",
          due: "13 January",
          ...cite(8, 9),
          flags: ["Unverified: “$5,000” isn't in the cited lines."],
        },
      ],
      meta: { engine: "Qwen3.5-2B", on_device: true, language: "english", text_lang: "en", generated: "2026-12-14T15:31:00Z" },
    },
  },
  "2026-12-11 1130 Meeting": {
    summary: summary("2026-12-11 1130 Meeting", "Meeting, 11 Dec 2026, 11:30", "2026-12-11T11:30:00Z", 2460, "ar-eg", 20_900_000),
    lines: lines(arabic),
    notes: null,
  },
  "2026-12-09 1600 Meeting": {
    summary: summary("2026-12-09 1600 Meeting", "Meeting, 9 Dec 2026, 16:00", "2026-12-09T16:00:00Z", 1320, "hi-en", 11_400_000),
    lines: lines(hinglish),
    notes: null,
  },
  "2026-12-03 1000 Meeting": {
    summary: summary("2026-12-03 1000 Meeting", "Meeting, 3 Dec 2026, 10:00", "2026-12-03T10:00:00Z", 2940, "en", 24_100_000),
    lines: lines(english.slice(0, 4)),
    notes: null,
  },
};

// An imported voice note, listed only with ?imported=1: capture.mjs uses it to check
// that the single "Speaker" label is grey while You and Others keep their colours.
export const importedMeeting: MeetingDetail = {
  summary: {
    ...summary("2026-12-12 0914 Import", "WhatsApp Ptt 2026-12-12 at 09.14.opus", "2026-12-12T09:14:00Z", 48, "en", 310_000),
    imported_from: "WhatsApp Ptt 2026-12-12 at 09.14.opus",
  },
  lines: [
    { time: "00:00:01", speaker: "Speaker", text: "Hi, it's Lina. The samples arrived this morning." },
    { time: "00:00:06", speaker: "Speaker", text: "Can we move the tasting to Thursday afternoon?" },
  ],
  notes: null,
};

export const MEETING = {
  english: "2026-12-14 1500 Meeting",
  arabic: "2026-12-11 1130 Meeting",
  hinglish: "2026-12-09 1600 Meeting",
};

export const liveMeeting = summary("2026-12-15 1030 Meeting", "Meeting, 15 Dec 2026, 10:30", "2026-12-15T10:30:00Z", null, "en", 900_000);

/** The live English recording: each line grows word by word, then becomes final. */
export const liveScript: { stream: Segment["stream"]; start: number; text: string }[] = [
  { stream: "you", start: 3_000, text: "Morning, everyone. Shall we start with the delivery schedule for Saffron Ridge?" },
  { stream: "others", start: 9_000, text: "Yes. The first shipment leaves Mumbai on Thursday and reaches Dubai on the 22nd." },
  { stream: "you", start: 17_000, text: "Good. Can we send the customs documents to Lina by Wednesday?" },
  { stream: "others", start: 24_000, text: "I'll send them tonight. Omar is checking the invoice numbers now." },
  { stream: "you", start: 31_000, text: "Perfect. And the Arabic price list for the Riyadh team?" },
  { stream: "others", start: 37_000, text: "It's almost done, I just need the new shipping rates." },
];
