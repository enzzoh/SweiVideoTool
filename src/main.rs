mod download;
mod media;
mod pdf;
mod tools;
mod ui;

use media::{AUDIO_FORMATS, SIZE_PRESETS_MB, VIDEO_FORMATS};
use std::path::PathBuf;
use tools::{cmd, find, magick_bin, run, Res};
use ui::{ask, ask_file, ask_mb, enable_ansi, header, menu, DIM, GREEN, RED, RESET};

const MENU: [&str; 8] = [
    "download video (youtube, tiktok, insta, x, reddit...)",
    "compress a local video (8 / 10 / 25 MB)",
    "video → audio",
    "convert video format",
    "convert audio format",
    "convert PDF",
    "check installed dependencies",
    "update yt-dlp (if a site stops working)",
];

fn compress_local() -> Res<Option<PathBuf>> {
    let items = ["25 MB", "10 MB", "8 MB", "custom size"];
    let Some(q) = menu("compress video", &items, "back") else {
        return Ok(None);
    };
    let mb = SIZE_PRESETS_MB.get(q).copied().unwrap_or_else(ask_mb);
    let Some(f) = ask_file() else { return Ok(None) };
    media::compress(&f, mb).map(Some)
}

/// Asks for a file, then a target format; going back (0) is not an error.
fn convert_file(title: &str, formats: &[&str]) -> Res<Option<PathBuf>> {
    header(title);
    match ask_file() {
        Some(f) => media::convert_menu(&f, title, formats),
        None => Ok(None),
    }
}

fn status() -> Res<Option<PathBuf>> {
    header("dependencies");
    for (bin, what) in [
        ("yt-dlp", "download videos"),
        ("ffmpeg", "convert / compress"),
        ("ffprobe", "read video info"),
        ("deno", "required for YouTube"),
        ("pdftoppm", "PDF → image"),
        ("pdftotext", "PDF → text"),
        (magick_bin(), "images → PDF"),
        ("soffice", "Office → PDF"),
    ] {
        match find(bin) {
            Some(_) => println!("  {GREEN}[ok]{RESET}      {bin:<10} {DIM}{what}{RESET}"),
            None => println!("  {RED}[missing]{RESET} {bin:<10} {DIM}{what}{RESET}"),
        }
    }
    Ok(None)
}

fn update() -> Res<Option<PathBuf>> {
    header("update yt-dlp");
    run(cmd("yt-dlp")?.arg("-U"))?;
    Ok(None)
}

fn main() {
    enable_ansi();
    while let Some(op) = menu("what do you want to do?", &MENU, "exit") {
        let result = match op {
            0 => download::run_menu(),
            1 => compress_local(),
            // video → audio and audio → audio are the same ffmpeg conversion
            2 | 4 => convert_file(MENU[op], &AUDIO_FORMATS),
            3 => convert_file(MENU[op], &VIDEO_FORMATS),
            5 => pdf::run_menu(),
            6 => status(),
            _ => update(),
        };
        match result {
            Ok(Some(p)) => println!("\n{GREEN}✔ done: {}{RESET}", p.display()),
            Ok(None) => {}
            Err(e) => println!("\n{RED}✘ {e}{RESET}"),
        }
        ask("press enter to go back to the menu");
    }
    println!("{GREEN}bye, SweiVideoTool shutting down{RESET}");
}
