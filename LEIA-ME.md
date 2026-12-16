# SweiVideoTool

App de terminal em Rust: baixa vídeo, comprime (8/10/25 MB), extrai áudio e converte vídeo, áudio e PDF.
Por baixo usa yt-dlp (o motor de download, 1000+ sites) e ffmpeg.

## Windows

**1. Instala as coisas** (abre o PowerShell e cola):

```powershell
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install yt-dlp.yt-dlp
winget install Gyan.FFmpeg
winget install DenoLand.Deno
```

O BuildTools é o compilador que o Rust precisa (é grande). O Deno é o que o yt-dlp usa pro YouTube.

Só se for usar o menu de PDF:

```powershell
winget install oschwartz10612.Poppler
winget install ImageMagick.ImageMagick
winget install TheDocumentFoundation.LibreOffice
```

**2. Fecha e abre o terminal de novo** (pra ele achar os programas).

**3. Dois cliques no `rodar.bat`.** A primeira vez compila, depois abre direto.

## Linux

```bash
# Debian/Ubuntu (Rust: https://rustup.rs)
sudo apt install ffmpeg poppler-utils imagemagick libreoffice pipx
pipx install "yt-dlp[default]"    # + instala o deno: https://deno.com
cargo run --release
```

## macOS

```bash
brew install rust yt-dlp ffmpeg deno poppler imagemagick
brew install --cask libreoffice
cargo run --release
```

## Uso

```
  1 - baixar vídeo (youtube, tiktok, insta, x, reddit...)
  2 - comprimir vídeo do pc (8 / 10 / 25 MB)
  3 - vídeo → áudio            (mp3 m4a wav flac ogg opus)
  4 - converter formato de vídeo (mp4 mkv webm mov avi gif)
  5 - converter formato de áudio (mp3 m4a wav flac ogg opus)
  6 - converter PDF            (→ png, jpg, txt / imagens → pdf / office → pdf)
  7 - ver o que tá instalado
  8 - atualizar yt-dlp
  0 - sair
```

- Downloads vão pra `Downloads/SweiVideoTool`.
- Conversões saem na mesma pasta do arquivo original, sem sobrescrever nada.
- Pra escolher um arquivo, arrasta ele pra janela do terminal e dá enter.

## Se der problema

- **Site parou de baixar:** atualiza o yt-dlp. A opção 8 funciona se ele foi instalado pelo binário oficial;
  se foi pelo winget usa `winget upgrade yt-dlp.yt-dlp` (brew: `brew upgrade yt-dlp`, pipx: `pipx upgrade yt-dlp`).
- **Pede login (insta, x, vídeo +18):** escolhe a opção de cookies do navegador. O Firefox é o que mais funciona;
  Chrome/Edge no Windows costumam bloquear a leitura dos cookies.
- **Netflix, Prime, Disney+ etc. não baixam:** têm DRM.
