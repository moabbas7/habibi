"""Text normalisers used before scoring WER/CER.

Kept deliberately simple and documented so results are reproducible:
punctuation is removed, case folded, whitespace collapsed, plus
script-specific rules below. Every system is scored with the same rules.
"""
import re
import unicodedata

_PUNCT = re.compile(r"[!-/:-@[-`{-~"
                    r"¡-¿‐-⁞　-〿"
                    r"،؛؟٪-٭۔"   # Arabic , ; ? % ٪ ۔
                    r"।॥॰]")                     # Devanagari danda ।॥ and abbreviation sign

_AR_DIACRITICS = re.compile(r"[ؐ-ًؚ-ٰٟۖ-ۭ]")
_AR_TATWEEL = "ـ"
_AR_DIGITS = str.maketrans("٠١٢٣٤٥٦٧٨٩۰۱۲۳۴۵۶۷۸۹", "01234567890123456789")
_AR_MAP = str.maketrans({
    "أ": "ا", "إ": "ا", "آ": "ا", "ٱ": "ا",   # alef variants
    "ى": "ي",                                 # alef maqsura -> ya
    "ة": "ه",                                 # ta marbuta -> ha
    "ؤ": "و", "ئ": "ي",
    "ک": "ك", "ی": "ي", "گ": "ك",             # Persian-style letters sometimes emitted
})

# English filler/tag tokens some references or hypotheses contain
_TAGS = re.compile(r"<[^>]*>|\[[^\]]*\]|\([^)]*\)")


def _common(s: str) -> str:
    s = unicodedata.normalize("NFC", s)
    s = _TAGS.sub(" ", s)
    s = s.lower()
    s = _PUNCT.sub(" ", s)
    return " ".join(s.split())


def normalize(text: str, lang: str) -> str:
    """lang: an ISO-ish code such as en, ar, hi, kn, ta, hi-en (Hinglish)."""
    s = text or ""
    if lang.startswith("ar"):
        s = _AR_DIACRITICS.sub("", s).replace(_AR_TATWEEL, "")
        s = s.translate(_AR_DIGITS).translate(_AR_MAP)
    elif lang in {"hi", "kn", "ta", "te", "mr", "bn", "gu", "ml", "pa", "or", "hi-en"}:
        # NFC already composes nukta forms; drop zero-width (non-)joiners which
        # vary between systems without changing the word.
        s = s.replace("‌", "").replace("‍", "")
    return _common(s)


# ---- script-agnostic "consonant skeleton" for code-mixed Hindi-English ----
# Code-mixed references and systems disagree on script (English words in Latin
# vs Devanagari, or fully romanized output), which makes plain WER meaningless.
# skeleton() maps both scripts to a rough shared consonant string so systems
# can be compared regardless of script. It is a coarse, documented heuristic.
_DEV = {**dict.fromkeys("कख", "k"), **dict.fromkeys("गघ", "g"), **dict.fromkeys("चछ", "c"),
        **dict.fromkeys("जझ", "j"), **dict.fromkeys("टठतथ", "t"), **dict.fromkeys("डढदध", "d"),
        **dict.fromkeys("णनञङं", "n"), "प": "p", "फ": "f", **dict.fromkeys("बभ", "b"), "म": "m",
        "य": "y", "र": "r", "ल": "l", "व": "v", **dict.fromkeys("शषस", "s"), "ह": "h",
        "\u095b": "z", "\u095e": "f", "\u095c": "r", "\u095d": "r", "\u0958": "k", "\u0959": "k", "\u095a": "g"}
_LAT = [("ph", "f"), ("ch", "c"), ("sh", "s"), ("th", "t"), ("kh", "k"), ("gh", "g"), ("dh", "d"),
        ("bh", "b"), ("ck", "k"), ("w", "v"), ("x", "ks"), ("q", "k"), ("c", "k")]


def skeleton(text: str) -> str:
    s = unicodedata.normalize("NFD", normalize(text, "hi-en"))   # NFD splits nukta forms
    s = s.replace("\u093c", "")                                  # drop nukta
    words = []
    for w in s.split():
        if any("\u0900" <= ch <= "\u097f" for ch in w):
            k = "".join(_DEV.get(ch, "") for ch in w)
        else:
            k = w
            for a, b in _LAT:
                k = k.replace(a, b)
            k = re.sub(r"[aeiouy]", "", k)
            k = k.replace("c", "k")
        k = re.sub(r"(.)\1+", r"\1", k.replace("y", ""))
        if k:
            words.append(k)
    return " ".join(words)


if __name__ == "__main__":
    assert skeleton("डॉक्यूमेंट फॉर्मेटिंग") == skeleton("document formatting"), (skeleton("डॉक्यूमेंट फॉर्मेटिंग"), skeleton("document formatting"))
    assert skeleton("स्वागत है") == skeleton("swagat hai")
    # Tiny self-check of the normalisers (run: uv run python textnorm.py)
    assert normalize("أَهْلاً وَسَهْلاً، يا جماعة!", "ar") == "اهلا وسهلا يا جماعه"
    assert normalize("مدرسة   الأولى ٣", "ar") == "مدرسه الاولي 3"
    assert normalize("नमस्ते, आप कैसे हैं?।", "hi") == "नमस्ते आप कैसे हैं"
    assert normalize("Hello, World! [noise]", "en") == "hello world"
    assert normalize("meeting कल है, OK?", "hi-en") == "meeting कल है ok"
    print("textnorm self-check ok")
