#!/bin/sh
# Build the Apple on-device test tools into research/apple/bin/ (gitignored).
# Each tool is wrapped in a minimal .app bundle so macOS can show the
# speech-recognition permission prompt (a bare CLI has no Info.plist).
set -e
cd "$(dirname "$0")"
SDKVER=$(xcrun --show-sdk-version)
MAJOR=${SDKVER%%.*}
FLAGS=""
EXTRA=""
if [ "$MAJOR" -ge 26 ]; then
  FLAGS="-D HAS_SPEECH_ANALYZER"
  EXTRA="Sources/Analyzer.swift"
fi
mkdir -p bin

bundle() {  # name, bundle id, usage keys...
  APP="bin/$1.app"; mkdir -p "$APP/Contents/MacOS"
  cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$2</string>
<key>CFBundleExecutable</key><string>$1</string>
<key>CFBundleName</key><string>$1</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSSpeechRecognitionUsageDescription</key><string>Habibi research: measure on-device speech recognition accuracy.</string>
<key>NSMicrophoneUsageDescription</key><string>Not used; audio comes from files.</string>
</dict></plist>
EOF
}

bundle apple-asr world.habibi.research.apple-asr
swiftc -O -parse-as-library $FLAGS Sources/AppleASR.swift $EXTRA -o bin/apple-asr.app/Contents/MacOS/apple-asr
codesign -s - -f bin/apple-asr.app >/dev/null 2>&1

if [ "$MAJOR" -ge 26 ]; then
  bundle apple-notes world.habibi.research.apple-notes
  swiftc -O -parse-as-library Sources/AppleNotes.swift -o bin/apple-notes.app/Contents/MacOS/apple-notes
  codesign -s - -f bin/apple-notes.app >/dev/null 2>&1
fi
echo "built with macOS SDK $SDKVER (SpeechAnalyzer/FoundationModels: $([ "$MAJOR" -ge 26 ] && echo yes || echo no))"
