# Security policy

## Reporting a vulnerability

**Please don't report security problems in public issues.** Report them privately through
GitHub instead:

1. Go to the repository's [**Security** tab](https://github.com/moabbas7/habibi/security).
2. Click **Report a vulnerability**.
3. Describe the problem, how to reproduce it, and what an attacker could do with it.

You'll get a reply within a week. Once a fix is released, you'll be credited in the release
notes, unless you'd rather not be.

## Supported versions

| Version | Supported |
|---|---|
| 0.1.x | Yes |

## What's in scope

Habibi records private conversations, so these matter most:

- anything that sends audio, transcripts, notes or the API key off the Mac without the user's
  approval, or to a different address than the one shown
- the model downloader: accepting a file that doesn't match its pinned SHA-256, or downloading
  from a host other than huggingface.co and github.com
- the cloud-notes API key leaving the macOS Keychain, or being written to a file or a log
- importing a crafted audio or video file that crashes Habibi or does more than fail cleanly
- the web view loading remote content or running injected script, for example through a
  transcript or a model's output

The models' accuracy, and notes that are wrong, aren't security issues; please open a normal
issue for those.
