# Contributing to Habibi

Thank you for helping. Habibi is small and young, so issues, language reports and pull
requests are all welcome.

## Ways to help

- **Report how your language works.** Open an issue with the language (and dialect), what
  you recorded or imported, and what came out wrong. Native speakers' judgement of the
  transcripts, the notes and the "Let people know" messages is especially valuable.
  **Please don't attach private meeting audio or transcripts**; describe the problem, or use
  a recording you're happy to make public.
- **Report bugs and ideas** with the issue templates.
- **Run the research on a bigger Mac.** Some models couldn't be measured on an 8 GB Mac. See
  [research/README.md](research/README.md) and `research/rerun_session.sh`.
- **Send a pull request.** For anything larger than a fix, open an issue first so we can
  agree on the approach.

## Setting up

Everything about building, running and testing is in
[docs/development.md](docs/development.md). In short: Rust (stable), Node 24, cmake and the
Xcode Command Line Tools, then `cd app && npm ci && npm run tauri build -- --debug`, and open
the built bundle with `open target/debug/bundle/macos/Habibi.app`.

Always test with the built `.app` bundle, not `npm run tauri dev`: macOS gives the
microphone and system-audio permissions to whichever app launched Habibi, so under
`tauri dev` your terminal would get them instead.

## Before you open a pull request

Run the same checks as CI:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd app && npm run check && npm run build
```

`HABIBI_RUN_MODEL_TESTS=1 cargo test -p habibi-core` also runs the tests that download and
use the real speech models (about 1 GB); CI runs them on every push to `main`.

## Ground rules

- **Be honest about accuracy.** A language's rating ("good", "still improving", "not
  measured yet") in `crates/habibi-core/src/languages.rs`, the README and the release notes
  must follow measured results (`docs/research.md`). Changing a model or a rating needs
  numbers from the research harness.
- **Privacy is the product.** Nothing may be sent off the Mac except model downloads from
  the pinned, checksummed catalogue and cloud notes the user has set up and approved. New
  network code, telemetry or remote fonts won't be accepted.
- **One model in memory at a time.** Habibi has to work on an 8 GB Mac with a browser open;
  see "Memory on an 8 GB Mac" in `docs/development.md`.
- **Design:** follow [DESIGN.md](DESIGN.md): logical CSS properties only (for right-to-left
  layouts), `dir="auto"` on user and model text, no letter-spacing on Arabic or Indic text.
- **Licences:** only models and libraries whose licences allow use in an MIT open-source app,
  each credited in the app (Settings → Credits) and in the README.
- **Commit messages** describe what changed and why. Don't include AI attribution trailers
  (`Co-Authored-By: Claude …`, `Claude-Session:`, "Generated with Claude Code"). CI rejects
  them. The hooks in `.githooks/` catch them before you push; to use them in your own clone,
  run `git config core.hooksPath .githooks`.

## Licence

By contributing, you agree that your contributions are licensed under the project's
[MIT licence](LICENSE).
