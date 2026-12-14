// The interface language and its writing direction. Only English exists in
// this version, but everything reads `dir` from here so Arabic and Urdu
// layouts work by changing one value.

const RTL = new Set(["ar", "fa", "he", "ur", "ps", "sd", "ckb", "dv", "yi"]);

export function directionOf(lang: string): "rtl" | "ltr" {
  return RTL.has(lang.split("-")[0].toLowerCase()) ? "rtl" : "ltr";
}

/** Set `lang` and `dir` on the root. `?dir=rtl` in the URL forces RTL for layout checks. */
export function applyLocale(lang = "en"): void {
  const root = document.documentElement;
  root.lang = lang;
  const forced = new URLSearchParams(location.search).get("dir");
  root.dir = forced === "rtl" || forced === "ltr" ? forced : directionOf(lang);
}
