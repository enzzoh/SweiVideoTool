# SweiVideoTool

A small terminal app for downloading and converting media, written in Rust.

- Download videos from YouTube, TikTok, Instagram, X, Reddit and [1000+ other sites](https://github.com/yt-dlp/yt-dlp/blob/master/supportedsites.md)
- Save them as **mp4, mkv, webm, mov, gif, mp3, m4a, wav, flac, opus** or grab the **thumbnail** as jpg/png
- Compress videos to fit upload limits (**8 / 10 / 25 MB** or a custom size)
- Convert local video, audio and PDF files

It's a front end for [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [FFmpeg](https://ffmpeg.org), which do the heavy lifting.

## Requirements

SweiVideoTool doesn't ship these programs, so install them first:

| Program | Needed for | Required? |
|---|---|---|
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | downloading | yes |
| [FFmpeg](https://ffmpeg.org) (includes ffprobe) | converting and compressing | yes |
| [Deno](https://deno.com) | YouTube downloads | for YouTube |
| [Poppler](https://poppler.freedesktop.org) | PDF → image / text | PDF menu only |
| [ImageMagick](https://imagemagick.org) | images → PDF | PDF menu only |
| [LibreOffice](https://www.libreoffice.org) | Word / PowerPoint / Excel → PDF | PDF menu only |

Inside the app, option **7** shows which ones it can find.

### Windows

Open PowerShell and run **one line at a time**:

```powershell
winget install yt-dlp.yt-dlp
winget install Gyan.FFmpeg
winget install DenoLand.Deno
```

Optional, for the PDF menu:

```powershell
winget install oschwartz10612.Poppler
winget install ImageMagick.ImageMagick
winget install TheDocumentFoundation.LibreOffice
```

Then **close and reopen the terminal** so it finds the new programs.

### Linux (Debian/Ubuntu)

```bash
sudo apt install ffmpeg pipx
pipx install "yt-dlp[default]"
curl -fsSL https://deno.land/install.sh | sh
sudo apt install poppler-utils imagemagick libreoffice   # optional, PDF menu
```

### macOS

```bash
brew install yt-dlp ffmpeg deno
brew install poppler imagemagick && brew install --cask libreoffice   # optional, PDF menu
```

## Installation

**Windows:** download `SweiVideoTool.exe` from [Releases](https://github.com/enzzoh/SweiVideoTool/releases) and run it.

**Build from source** (any OS, needs [Rust](https://rustup.rs)):

```bash
git clone https://github.com/enzzoh/SweiVideoTool
cd SweiVideoTool
cargo build --release      # output: target/release/SweiVideoTool(.exe)
```

On Windows, Rust also needs the C++ build tools:

```powershell
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

After that, double-clicking `rodar.bat` builds (first time only) and starts the app.

## Usage

```
  1 - download video (youtube, tiktok, insta, x, reddit...)
  2 - compress a local video (8 / 10 / 25 MB)
  3 - video → audio
  4 - convert video format
  5 - convert audio format
  6 - convert PDF
  7 - check installed dependencies
  8 - update yt-dlp (if a site stops working)
  0 - exit
```

- Downloads are saved to `Downloads/SweiVideoTool`.
- Conversions are saved next to the original file. Nothing is ever overwritten.
- To pick a file, drag it into the terminal window and press Enter.

## Troubleshooting

| Problem | Fix |
|---|---|
| A site stopped working | Update yt-dlp: option 8 (official binary), `winget upgrade yt-dlp.yt-dlp`, `brew upgrade yt-dlp` or `pipx upgrade yt-dlp` |
| Login required (Instagram, X, age-restricted) | Pick the browser-cookies option. Firefox works best; Chrome/Edge on Windows usually block cookie access |
| `'yt-dlp' is not installed` | Install it (see [Requirements](#requirements)) and reopen the terminal |
| Netflix, Prime, Disney+ won't download | They use DRM; not supported |

## Project structure

```
src/
  main.rs      main menu
  download.rs  downloading via yt-dlp, then convert/compress
  media.rs     compression and format conversion with FFmpeg
  pdf.rs       PDF conversions (Poppler, ImageMagick, LibreOffice)
  tools.rs     finding/running external programs, safe output paths
  ui.rs        colors, menus and input
```

Run the tests with `cargo test`.
