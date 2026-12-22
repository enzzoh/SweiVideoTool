<p align="center"><img src="assets/icon.png" width="140" alt="SweiVideoTool icon"></p>

# SweiVideoTool

**The editor's handy little helper, and a real time-saver.**

Tired of sketchy websites full of ads just to download a video or convert a file?
Waiting in line, hitting file-size limits, getting watermarks, wondering where your file went?

**SweiVideoTool does it all right on your PC.** Free, no ads, no uploads, no account.

## What it does

- **Download videos** from YouTube, TikTok, Instagram, X (Twitter), Reddit and [1000+ other sites](https://github.com/yt-dlp/yt-dlp/blob/master/supportedsites.md)
- **Pick the format you want**: mp4, mkv, webm, mov, gif, mp3, m4a, wav, flac, opus, or just the thumbnail (jpg/png)
- **Shrink videos** to 8, 10 or 25 MB (or any size), perfect for Discord, WhatsApp and email
- **Turn a video into audio** in one step
- **Convert** video, audio and PDF files (PDF → image, PDF → text, images → PDF, Word/PowerPoint/Excel → PDF)

Your files never leave your computer, and nothing you already have gets overwritten.

## Getting started (Windows)

### 1. Install the helpers

SweiVideoTool works together with a few free programs. Open **PowerShell** (search for it in the Start menu) and copy and run **each command separately**, pressing Enter after each one and waiting for it to finish:

```powershell
winget install yt-dlp.yt-dlp
```

```powershell
winget install Gyan.FFmpeg
```

```powershell
winget install DenoLand.Deno
```

<details>
<summary>Want the PDF tools too? Install these as well (optional)</summary>

```powershell
winget install oschwartz10612.Poppler
```

```powershell
winget install ImageMagick.ImageMagick
```

```powershell
winget install TheDocumentFoundation.LibreOffice
```

</details>

When it's done, **close PowerShell**.

### 2. Download SweiVideoTool

Grab `SweiVideoTool.exe` from the [**Releases page**](https://github.com/enzzoh/SweiVideoTool/releases) and double-click it. That's it!

> **Windows says "Windows protected your PC"?** That's normal for small apps without a paid signature. Click **More info** → **Run anyway**.

> **Shortcut:** you can skip step 1. If something is missing, the app tells you right on the main screen. Choose option **7** and it installs it for you (Windows and macOS).

## How to use

Just type the number of what you want and press Enter:

```
  1 - download video
  2 - compress a video from your PC
  3 - video → audio
  4 - convert video format
  5 - convert audio format
  6 - convert PDF
  7 - check / install dependencies
  8 - update the downloader
  0 - exit
```

- **To pick a file**, a normal Windows file window opens, already in your Videos folder. Prefer dragging? Close it and drag the file into the terminal. (On Linux/macOS, just drag the file.)
- **Downloads** go to the `SweiVideoTool` folder inside your **Videos** folder (`Movies` on macOS).
- **Converted files** are saved right next to the original.
- **Compressing:** just type the size you want in MB, like `8`, `10` or `25`.
- **mp4 downloads** use H.264, so they play everywhere (up to 1080p on YouTube). Want 4K? Pick **mkv** and open it with [VLC](https://www.videolan.org/vlc/).

## Something went wrong?

| Problem | What to do |
|---|---|
| A site stopped downloading | Sites change often. Use option **8** to update, or run `winget upgrade yt-dlp.yt-dlp` |
| It says I need to log in (Instagram, X, age-restricted videos) | Choose the "yes, firefox" option when asked about login. Firefox works best |
| It says something "is not installed" | Install it with the commands above, then reopen the app |
| A downloaded video won't open | Pick **mp4** when downloading, or play it with [VLC](https://www.videolan.org/vlc/) |
| `cargo build` says "Access denied" | Close SweiVideoTool first, then build again |
| Netflix, Prime Video, Disney+ won't download | Those are copy-protected, so it's not possible |

---

<details>
<summary>Linux / macOS</summary>

There's no ready-made download for these yet, so you need to build it ([Rust](https://rustup.rs) required).

**Linux (Debian/Ubuntu):**

```bash
sudo apt install ffmpeg pipx
pipx install "yt-dlp[default]"
curl -fsSL https://deno.land/install.sh | sh
sudo apt install poppler-utils imagemagick libreoffice   # optional, PDF tools
```

**macOS:**

```bash
brew install yt-dlp ffmpeg deno
brew install poppler imagemagick && brew install --cask libreoffice   # optional, PDF tools
```

Then:

```bash
git clone https://github.com/enzzoh/SweiVideoTool
cd SweiVideoTool
cargo run --release
```

</details>

<details>
<summary>For developers</summary>

Built in Rust with zero dependencies. It drives [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [FFmpeg](https://ffmpeg.org) under the hood.

**Building on Windows:**

```powershell
winget install Rustlang.Rustup
```

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

```powershell
cargo build --release      # → target\release\SweiVideoTool.exe
```

Run `cargo run --release` to build and start the app.

**Structure:**

```
build.rs       puts assets/icon.res in the .exe
src/
  main.rs      main menu
  download.rs  downloading via yt-dlp, then convert/compress
  media.rs     compression and format conversion with FFmpeg
  pdf.rs       PDF conversions (Poppler, ImageMagick, LibreOffice)
  picker.rs    file window and Videos folder (Windows API)
  tools.rs     finding/running external programs, safe output paths
  ui.rs        colors, menus and input
```

Run `cargo test` for unit tests. With FFmpeg and FFprobe installed, run `cargo test -- --include-ignored` to include media conversion tests.

</details>

<p align="center">Made to save editors some time.</p>
