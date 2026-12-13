// apple-notes: write meeting notes with Apple's on-device Foundation Models (macOS 26).
//
//   apple-notes <prompt.txt>     prints the model's answer
//   apple-notes --info           prints availability and supported languages
import Foundation
import FoundationModels

@main
struct Main {
    static func main() async throws {
        let model = SystemLanguageModel.default
        let args = CommandLine.arguments
        if args.count > 1 && args[1] == "--info" {
            print("availability: \(model.availability)")
            let langs = model.supportedLanguages.map { $0.maxIdentifier }.sorted()
            print("supported languages (\(langs.count)): \(langs.joined(separator: " "))")
            return
        }
        guard case .available = model.availability else {
            FileHandle.standardError.write("unavailable: \(model.availability)\n".data(using: .utf8)!)
            exit(3)
        }
        let prompt = try String(contentsOfFile: args[1], encoding: .utf8)
        let session = LanguageModelSession()
        do {
            let r = try await session.respond(to: prompt,
                                              options: GenerationOptions(temperature: 0.2, maximumResponseTokens: 900))
            print(r.content)
        } catch {
            FileHandle.standardError.write("error: \(error)\n".data(using: .utf8)!)
            exit(4)
        }
    }
}
