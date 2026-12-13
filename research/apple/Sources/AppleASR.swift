// apple-asr: run Apple's on-device speech recognition over a test manifest.
//
//   apple-asr list
//   apple-asr sf       <locale> <manifest.jsonl> <out.jsonl>   (SFSpeechRecognizer, on-device only)
//   apple-asr analyzer <locale> <manifest.jsonl> <out.jsonl>   (SpeechAnalyzer + SpeechTranscriber, macOS 26)
//
// Output: one JSON line per clip {"id","text","sec","load_s"}, same as the other backends.
// On-device only: if a locale is not available offline we stop with an error rather
// than silently using Apple's servers.
import AVFoundation
import Foundation
import Speech

struct Clip: Decodable { let id: String; let audio: String }

func readManifest(_ path: String) -> [Clip] {
    let text = try! String(contentsOfFile: path, encoding: .utf8)
    return text.split(separator: "\n").map {
        try! JSONDecoder().decode(Clip.self, from: Data($0.utf8))
    }
}

func writeLine(_ h: FileHandle, _ obj: [String: Any]) {
    let d = try! JSONSerialization.data(withJSONObject: obj, options: [])
    h.write(d); h.write("\n".data(using: .utf8)!)
}

func authorize() async -> Bool {
    await withCheckedContinuation { c in
        SFSpeechRecognizer.requestAuthorization { c.resume(returning: $0 == .authorized) }
    }
}

// ---------- SFSpeechRecognizer (macOS 10.15+) ----------
func runSF(locale: String, manifest: String, out: String) async throws {
    guard await authorize() else { fatalError("speech recognition permission denied") }
    let t0 = Date()
    guard let rec = SFSpeechRecognizer(locale: Locale(identifier: locale)) else {
        fatalError("no SFSpeechRecognizer for \(locale)")
    }
    guard rec.supportsOnDeviceRecognition else {
        fatalError("\(locale): on-device recognition not available (would need Apple servers)")
    }
    let load = Date().timeIntervalSince(t0)
    FileManager.default.createFile(atPath: out, contents: nil)
    let h = FileHandle(forWritingAtPath: out)!
    for clip in readManifest(manifest) {
        let req = SFSpeechURLRecognitionRequest(url: URL(fileURLWithPath: clip.audio))
        req.requiresOnDeviceRecognition = true
        req.shouldReportPartialResults = false
        req.addsPunctuation = false
        let t = Date()
        let text: String = await withCheckedContinuation { c in
            var done = false
            rec.recognitionTask(with: req) { result, error in
                if done { return }
                if let r = result, r.isFinal { done = true; c.resume(returning: r.bestTranscription.formattedString) }
                else if error != nil { done = true; c.resume(returning: "") }
            }
        }
        writeLine(h, ["id": clip.id, "text": text, "sec": Date().timeIntervalSince(t), "load_s": load])
    }
}

func listLocales() async {
    print("SFSpeechRecognizer locales (on-device support on this Mac):")
    for l in SFSpeechRecognizer.supportedLocales().sorted(by: { $0.identifier < $1.identifier }) {
        let r = SFSpeechRecognizer(locale: l)
        print("  \(l.identifier)\tonDevice=\(r?.supportsOnDeviceRecognition ?? false)")
    }
    #if HAS_SPEECH_ANALYZER
    await listAnalyzerLocales()
    #else
    print("SpeechAnalyzer: not compiled (needs the macOS 26 SDK)")
    #endif
}

@main
struct Main {
    static func main() async throws {
        let a = CommandLine.arguments
        guard a.count >= 2 else { print("usage: apple-asr list | sf|analyzer <locale> <manifest> <out>"); exit(2) }
        switch a[1] {
        case "list": await listLocales()
        case "sf": try await runSF(locale: a[2], manifest: a[3], out: a[4])
        #if HAS_SPEECH_ANALYZER
        case "analyzer": try await runAnalyzer(locale: a[2], manifest: a[3], out: a[4])
        #endif
        default: print("unknown command \(a[1])"); exit(2)
        }
    }
}
