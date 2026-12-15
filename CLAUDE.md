# Rules for this repo
- Never add Co-Authored-By, Claude-Session, or "Generated with Claude Code" lines to commits or PR descriptions.
- Never use `git commit --no-verify` or `git push --no-verify`.
- Never change git user.name, user.email, or core.hooksPath.
- Never edit or delete anything in the .githooks folder.
- Never take screenshots, never use screen capture or computer-use tools, and never request Screen Recording permission for anything other than the Habibi app itself. When something needs checking visually, ask the user to look instead.
  - One narrow exception: rendering Habibi's own web interface (the showcase in `app/showcase/`) in a headless browser, with fictional sample data, to make images and video for the README and repo is allowed. It never involves the desktop, the real app window, screen recording, computer use or macOS permission prompts.
- Always launch the app as the built bundle (`open target/debug/bundle/macos/Habibi.app`), never `tauri dev` or the bare binary, so macOS permission prompts are shown for Habibi and not for cmux or the terminal.
