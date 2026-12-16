mod download;
mod media;
mod pdf;
mod tools;
mod ui;

use media::SIZE_PRESETS_MB;
use std::path::PathBuf;
use tools::{cmd, find, magick_bin, run, Res};
use ui::{ask, ask_file, ask_mb, enable_ansi, header, menu, DIM, GREEN, RED, RESET};

const MENU: [&str; 8] = [
    "baixar vídeo (youtube, tiktok, insta, x, reddit...)",
    "comprimir vídeo do pc (8 / 10 / 25 MB)",
    "vídeo → áudio",
    "converter formato de vídeo",
    "converter formato de áudio",
    "converter PDF",
    "ver o que tá instalado",
    "atualizar yt-dlp (se algum site parar de funcionar)",
];

fn compress_local() -> Res<Option<PathBuf>> {
    let items = ["25 MB", "10 MB", "8 MB", "tamanho personalizado"];
    let Some(q) = menu("comprimir vídeo", &items, "voltar") else {
        return Ok(None);
    };
    let mb = SIZE_PRESETS_MB.get(q).copied().unwrap_or_else(ask_mb);
    let Some(f) = ask_file() else { return Ok(None) };
    media::compress(&f, mb).map(Some)
}

/// Pede um arquivo e passa pra `convert`; voltar (0) não é erro.
fn with_file(
    title: &str,
    convert: fn(&std::path::Path) -> Res<Option<PathBuf>>,
) -> Res<Option<PathBuf>> {
    header(title);
    match ask_file() {
        Some(f) => convert(&f),
        None => Ok(None),
    }
}

fn status() -> Res<Option<PathBuf>> {
    header("dependências");
    for (bin, what) in [
        ("yt-dlp", "baixar vídeos"),
        ("ffmpeg", "converter / comprimir"),
        ("ffprobe", "ler info dos vídeos"),
        ("deno", "necessário pro YouTube"),
        ("pdftoppm", "PDF → imagem"),
        ("pdftotext", "PDF → texto"),
        (magick_bin(), "imagens → PDF"),
        ("soffice", "Office → PDF"),
    ] {
        match find(bin) {
            Some(_) => println!("  {GREEN}[ok]{RESET}    {bin:<10} {DIM}{what}{RESET}"),
            None => println!("  {RED}[falta]{RESET} {bin:<10} {DIM}{what}{RESET}"),
        }
    }
    Ok(None)
}

fn update() -> Res<Option<PathBuf>> {
    header("atualizar yt-dlp");
    run(cmd("yt-dlp")?.arg("-U"))?;
    Ok(None)
}

fn main() {
    enable_ansi();
    while let Some(op) = menu("o que vc quer fazer?", &MENU, "sair") {
        let result = match op {
            0 => download::run_menu(),
            1 => compress_local(),
            // vídeo → áudio e áudio → áudio são a mesma conversão no ffmpeg
            2 | 4 => with_file(MENU[op], media::to_audio),
            3 => with_file(MENU[op], media::to_video),
            5 => pdf::run_menu(),
            6 => status(),
            _ => update(),
        };
        match result {
            Ok(Some(p)) => println!("\n{GREEN}✔ pronto: {}{RESET}", p.display()),
            Ok(None) => {}
            Err(e) => println!("\n{RED}✘ {e}{RESET}"),
        }
        ask("enter pra voltar ao menu");
    }
    println!("{GREEN}falou, SweiVideoTool desligando{RESET}");
}
