mod download;
mod media;
mod pdf;
mod picker;
mod tools;
mod ui;

use media::{AUDIO_FORMATS, VIDEO_FORMATS};
use std::path::PathBuf;
use tools::{cmd, find, magick_bin, run, Res};
use ui::{ask, ask_file, ask_mb, enable_ansi, header, menu, CYAN, DIM, GREEN, RED, RESET};

const MENU: [&str; 8] = [
    "download video (youtube, tiktok, insta, x, reddit...)",
    "compress a local video (8 / 10 / 25 MB)",
    "video → audio",
    "convert video format",
    "convert audio format",
    "convert PDF",
    "check / install dependencies",
    "update yt-dlp (if a site stops working)",
];

fn compress_local() -> Res<Option<PathBuf>> {
    header("compress video");
    let Some(mb) = ask_mb() else { return Ok(None) };
    let Some(f) = ask_file(picker::VIDEO) else {
        return Ok(None);
    };
    media::compress(&f, mb).map(Some)
}

/// Asks for a file, then a target format; going back (0) is not an error.
fn convert_file(title: &str, kind: picker::Kind, formats: &[&str]) -> Res<Option<PathBuf>> {
    header(title);
    match ask_file(kind) {
        Some(f) => media::convert_menu(&f, title, formats),
        None => Ok(None),
    }
}

/// (program, what it's for, winget id, brew package, needed only for the PDF menu)
const DEPENDENCIES: [(&str, &str, &str, &str, bool); 8] = [
    (
        "yt-dlp",
        "download videos",
        "yt-dlp.yt-dlp",
        "yt-dlp",
        false,
    ),
    (
        "ffmpeg",
        "convert / compress",
        "Gyan.FFmpeg",
        "ffmpeg",
        false,
    ),
    ("ffprobe", "read video info", "Gyan.FFmpeg", "ffmpeg", false),
    (
        "deno",
        "required for YouTube",
        "DenoLand.Deno",
        "deno",
        false,
    ),
    (
        "pdftoppm",
        "PDF → image",
        "oschwartz10612.Poppler",
        "poppler",
        true,
    ),
    (
        "pdftotext",
        "PDF → text",
        "oschwartz10612.Poppler",
        "poppler",
        true,
    ),
    (
        "magick",
        "images → PDF",
        "ImageMagick.ImageMagick",
        "imagemagick",
        true,
    ),
    (
        "soffice",
        "Office → PDF",
        "TheDocumentFoundation.LibreOffice",
        "--cask libreoffice",
        true,
    ),
];

fn resolve(bin: &str) -> &str {
    if bin == "magick" {
        magick_bin()
    } else {
        bin
    }
}

/// Essential programs that aren't installed, for the warning on the main screen.
fn missing_essentials() -> Vec<&'static str> {
    DEPENDENCIES
        .iter()
        .filter(|d| !d.4 && find(d.0).is_none())
        .map(|d| d.0)
        .collect()
}

fn status() -> Res<Option<PathBuf>> {
    header("dependencies");
    let mut missing: Vec<(&str, &str, bool)> = Vec::new();
    for (bin, what, winget, brew, pdf) in DEPENDENCIES {
        let bin = resolve(bin);
        if find(bin).is_some() {
            println!("  {GREEN}[ok]{RESET}      {bin:<10} {DIM}{what}{RESET}");
        } else {
            println!("  {RED}[missing]{RESET} {bin:<10} {DIM}{what}{RESET}");
            // ffmpeg and ffprobe (and the two poppler tools) come from the same package
            if !missing.iter().any(|m| m.0 == winget) {
                missing.push((winget, brew, pdf));
            }
        }
    }
    if missing.is_empty() {
        println!("\n{GREEN}everything is installed{RESET}");
        return Ok(None);
    }
    let windows = cfg!(windows);
    let manager = if windows { "winget" } else { "brew" };
    if find(manager).is_none() {
        println!("\n{DIM}install the missing programs by hand, see README.md{RESET}");
        return Ok(None);
    }
    println!();
    let items = [
        "install the missing essentials",
        "install everything missing (incl. PDF tools, LibreOffice is big)",
    ];
    let only_pdf = missing.iter().all(|m| m.2);
    let choices = if only_pdf { &items[1..] } else { &items[..] };
    let Some(choice) = ui::options(choices, "back") else {
        return Ok(None);
    };
    let mut failed = false;
    for (winget, brew, pdf) in missing {
        if pdf && !only_pdf && choice == 0 {
            continue;
        }
        let mut c = cmd(manager)?;
        if windows {
            c.args([
                "install",
                "--id",
                winget,
                "-e",
                "--accept-source-agreements",
                "--accept-package-agreements",
            ]);
        } else {
            c.arg("install").args(brew.split(' '));
        }
        println!(
            "\n{CYAN}installing {}...{RESET}",
            if windows { winget } else { brew }
        );
        if let Err(e) = run(&mut c) {
            failed = true;
            println!("{RED}✘ {e}{RESET}");
        }
    }
    if failed {
        return Err("installation incomplete. reopen SweiVideoTool and check option 7".into());
    }
    // a running program never sees PATH changes made by an installer
    println!("\n{GREEN}done. close and reopen SweiVideoTool so it finds the new programs{RESET}");
    Ok(None)
}

fn update() -> Res<Option<PathBuf>> {
    header("update yt-dlp");
    run(cmd("yt-dlp")?.arg("-U"))?;
    Ok(None)
}

fn main() {
    enable_ansi();
    loop {
        let missing = missing_essentials();
        let title = if missing.is_empty() {
            "what do you want to do?".to_string()
        } else {
            format!(
                "what do you want to do?\n  {RED}missing: {} → use option 7 to install{RESET}",
                missing.join(", ")
            )
        };
        let Some(op) = menu(&title, &MENU, "exit") else {
            break;
        };
        let result = match op {
            0 => download::run_menu(),
            1 => compress_local(),
            2 => convert_file(MENU[op], picker::VIDEO, &AUDIO_FORMATS),
            3 => convert_file(MENU[op], picker::VIDEO, &VIDEO_FORMATS),
            4 => convert_file(MENU[op], picker::AUDIO, &AUDIO_FORMATS),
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
