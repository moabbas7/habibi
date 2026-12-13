// SpeechAnalyzer + SpeechTranscriber (macOS 26). Compiled only with the macOS 26 SDK
// (build.sh passes -D HAS_SPEECH_ANALYZER).
import AVFoundation
import Foundation
import Speech

@available(macOS 26.0, *)
func listAnalyzerLocalesImpl() async {
    let st = await SpeechTranscriber.supportedLocales.map(\.identifier).sorted()
    let inst = await SpeechTranscriber.installedLocales.map(\.identifier).sorted()
    print("SpeechTranscriber supported (\(st.count)): \(st.joined(separator: " "))")
    print("SpeechTranscriber installed: \(inst.joined(separator: " "))")
    let dt = await DictationTranscriber.supportedLocales.map(\.identifier).sorted()
    print("DictationTranscriber supported (\(dt.count)): \(dt.joined(separator: " "))")
}

func listAnalyzerLocales() async {
    if #available(macOS 26.0, *) { await listAnalyzerLocalesImpl() }
}

@available(macOS 26.0, *)
func transcribe(file: URL, locale: Locale, useDictation: Bool) async throws -> String {
    let audio = try AVAudioFile(forReading: file)
    if useDictation {
        let t = DictationTranscriber(locale: locale, preset: .offlineTranscription)
        let analyzer = SpeechAnalyzer(modules: [t])
        async let text = t.results.reduce(into: "") { acc, r in if r.isFinal { acc += String(r.text.characters) + " " } }
        try await analyzer.start(inputAudioFile: audio, finishAfterFile: true)
        return try await text
    }
    let t = SpeechTranscriber(locale: locale, preset: .transcription)
    let analyzer = SpeechAnalyzer(modules: [t])
    async let text = t.results.reduce(into: "") { acc, r in if r.isFinal { acc += String(r.text.characters) + " " } }
    try await analyzer.start(inputAudioFile: audio, finishAfterFile: true)
    return try await text
}

@available(macOS 26.0, *)
func runAnalyzerImpl(locale id: String, manifest: String, out: String) async throws {
    // "dictation:<locale>" selects DictationTranscriber (wider locale list, older models)
    let useDictation = id.hasPrefix("dictation:")
    let locale = Locale(identifier: useDictation ? String(id.dropFirst(10)) : id)
    let t0 = Date()
    let supported: [Locale] = useDictation ? await DictationTranscriber.supportedLocales
                                           : await SpeechTranscriber.supportedLocales
    guard supported.contains(where: { $0.identifier(.bcp47) == locale.identifier(.bcp47) }) else {
        fatalError("\(id): locale not supported by \(useDictation ? "DictationTranscriber" : "SpeechTranscriber")")
    }
    // Make sure the on-device model for this locale is installed (one-time download by macOS).
    let module: any SpeechModule = useDictation ? DictationTranscriber(locale: locale, preset: .offlineTranscription)
                                                : SpeechTranscriber(locale: locale, preset: .transcription)
    if let req = try await AssetInventory.assetInstallationRequest(supporting: [module]) {
        FileHandle.standardError.write("installing on-device model for \(id)…\n".data(using: .utf8)!)
        try await req.downloadAndInstall()
    }
    let load = Date().timeIntervalSince(t0)
    FileManager.default.createFile(atPath: out, contents: nil)
    let h = FileHandle(forWritingAtPath: out)!
    for clip in readManifest(manifest) {
        let t = Date()
        let text = (try? await transcribe(file: URL(fileURLWithPath: clip.audio), locale: locale,
                                          useDictation: useDictation)) ?? ""
        writeLine(h, ["id": clip.id, "text": text.trimmingCharacters(in: .whitespaces),
                      "sec": Date().timeIntervalSince(t), "load_s": load])
    }
}

func runAnalyzer(locale: String, manifest: String, out: String) async throws {
    guard #available(macOS 26.0, *) else { fatalError("needs macOS 26") }
    try await runAnalyzerImpl(locale: locale, manifest: manifest, out: out)
}
