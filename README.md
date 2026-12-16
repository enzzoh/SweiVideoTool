# SweiVideoTool

Terminal app written in Rust: downloads videos, compresses them (8/10/25 MB), extracts audio and converts video, audio and PDF files.
Under the hood it uses yt-dlp (the download engine, 1000+ sites) and ffmpeg.

## Windows

**1. Install the dependencies** (open PowerShell and paste):

```powershell
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install yt-dlp.yt-dlp
winget install Gyan.FFmpeg
winget install DenoLand.Deno
```

BuildTools is the compiler Rust needs (it's a large download). Deno is what yt-dlp uses for YouTube.

Only needed for the PDF menu:

```powershell
winget install oschwartz10612.Poppler
winget install ImageMagick.ImageMagick
winget install TheDocumentFoundation.LibreOffice
```

**2. Close and reopen the terminal** (so it picks up the new programs).

**3. Double-click `rodar.bat`.** The first run compiles the app; after that it opens right away.

## Linux

```bash
# Debian/Ubuntu (Rust: https://rustup.rs)
sudo apt install ffmpeg poppler-utils imagemagick libreoffice pipx
pipx install "yt-dlp[default]"    # also install deno: https://deno.com
cargo run --release
```

## macOS

```bash
brew install rust yt-dlp ffmpeg deno poppler imagemagick
brew install --cask libreoffice
cargo run --release
```

## Usage

The interface is in Portuguese:

```
  1 - download video (youtube, tiktok, insta, x, reddit...)
  2 - compress a local video (8 / 10 / 25 MB)
  3 - video → audio             (mp3 m4a wav flac ogg opus)
  4 - convert video format      (mp4 mkv webm mov avi gif)
  5 - convert audio format      (mp3 m4a wav flac ogg opus)
  6 - convert PDF               (→ png, jpg, txt / images → pdf / office → pdf)
  7 - check installed dependencies
  8 - update yt-dlp
  0 - exit
```

- Downloads go to `Downloads/SweiVideoTool`.
- Conversions are saved next to the original file and never overwrite anything.
- To pick a file, drag it into the terminal window and press Enter.

## Project structure

```
src/
  main.rs      main menu and option dispatch
  download.rs  downloading via yt-dlp (+ optional compression)
  media.rs     compression and conversion with ffmpeg
  pdf.rs       PDF conversions (poppler, ImageMagick, LibreOffice)
  tools.rs     locating/running external programs, output paths
  ui.rs        colors, menus and input handling
```

Tests: `cargo test`.

## Troubleshooting

- **A site stopped working:** update yt-dlp. Option 8 works if it was installed from the official binary;
  if you used winget, run `winget upgrade yt-dlp.yt-dlp` (brew: `brew upgrade yt-dlp`, pipx: `pipx upgrade yt-dlp`).
- **Login required (Instagram, X, age-restricted videos):** choose the browser-cookies option. Firefox works best;
  Chrome/Edge on Windows usually block cookie access.
- **Netflix, Prime, Disney+ etc. won't download:** they use DRM.
