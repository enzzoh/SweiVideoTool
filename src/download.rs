use crate::media::{self, AUDIO_FORMATS};
use crate::tools::{cmd, output_for, run, Res};
use crate::ui::{ask, ask_mb, header, menu};
use std::fs;
use std::path::PathBuf;

const BROWSERS: [&str; 4] = ["firefox", "chrome", "edge", "brave"];
const FORMATS: [&str; 12] = [
    "mp4",
    "mkv",
    "webm",
    "mov",
    "gif",
    "mp3",
    "m4a",
    "wav",
    "flac",
    "opus",
    "jpg (thumbnail)",
    "png (thumbnail)",
];

fn download_dir() -> PathBuf {
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or(".".into());
    PathBuf::from(home).join("Downloads").join("SweiVideoTool")
}

/// Downloads a link with yt-dlp, then converts/compresses it to the chosen format.
pub fn run_menu() -> Res<Option<PathBuf>> {
    header("download video");
    let url = ask("paste the link, or 0 to go back");
    if url == "0" || url.is_empty() {
        return Ok(None);
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("the link must start with http:// or https://".into());
    }
    let Some(f) = menu("format", &FORMATS, "back") else {
        return Ok(None);
    };
    let fmt = FORMATS[f].split(' ').next().unwrap_or_default();
    let thumbnail = FORMATS[f].contains("thumbnail");
    let audio = AUDIO_FORMATS.contains(&fmt);
    let size = if fmt == "mp4" {
        let items = [
            "original quality (best)",
            "compress to a size (8 / 10 / 25 MB...)",
        ];
        match menu("quality", &items, "back") {
            None => return Ok(None),
            Some(0) => None,
            Some(_) => match ask_mb() {
                Some(mb) => Some(mb),
                None => return Ok(None),
            },
        }
    } else {
        None
    };
    let cookies = menu(
        "does the site need a login? (uses your browser's cookies)",
        &[
            "no (try this first)",
            "yes, firefox",
            "yes, chrome",
            "yes, edge",
            "yes, brave",
        ],
        "no",
    )
    .unwrap_or(0);

    let dir = download_dir();
    // download into an empty temp folder: whatever ends up there is the result,
    // and we never touch files the user already has
    let work = dir.join(format!(".tmp-{}", std::process::id()));
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    let mut c = cmd("yt-dlp")?;
    c.args([
        "--no-playlist",
        "--windows-filenames",
        "--trim-filenames",
        "120",
        "--concurrent-fragments",
        "4",
    ]);
    c.arg("-P")
        .arg(&work)
        .args(["-o", "%(title).100B [%(id).40B].%(ext)s"]);
    if thumbnail {
        c.args([
            "--skip-download",
            "--write-thumbnail",
            "--convert-thumbnails",
            fmt,
        ]);
    } else if audio {
        c.args(["-f", "ba/b"]);
    } else {
        // best video + best audio, no re-encode
        c.args(["-f", "bv*+ba/b", "--merge-output-format", "mp4/mkv"]);
        match fmt {
            // these containers take the original streams, so a fast remux is enough
            "mp4" | "mkv" | "mov" if size.is_none() => {
                if fmt != "mkv" {
                    // YouTube's best streams are AV1/VP9 + Opus, which Windows' players can't open
                    // inside an mp4; prefer H.264 + AAC so the file plays everywhere
                    c.args(["-S", "vcodec:h264,acodec:aac"]);
                }
                c.args(["--remux-video", fmt]);
            }
            // will be re-encoded anyway, no point downloading 4K
            _ => {
                c.args(["-S", "res:1080"]);
            }
        }
    }
    if cookies > 0 {
        c.args(["--cookies-from-browser", BROWSERS[cookies - 1]]);
    }
    c.arg("--").arg(&url);
    println!();
    let status = run(&mut c);
    let result = (|| {
        // a failed run can leave .part fragments behind; never treat those as a result
        status?;
        let mut files: Vec<PathBuf> = fs::read_dir(&work)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_file())
            .collect();
        files.sort();
        if files.is_empty() {
            return Err(if thumbnail {
                "this link has no thumbnail"
            } else {
                "nothing was downloaded"
            }
            .to_string());
        }
        let mut last = None;
        for f in &files {
            let out = match size {
                Some(mb) => media::compress(f, mb)?,
                None if f.extension().is_some_and(|e| e.eq_ignore_ascii_case(fmt)) => f.clone(),
                None => media::convert(f, fmt)?,
            };
            let suffix = size.map(|mb| format!("_{mb}mb")).unwrap_or_default();
            let ext = out.extension().unwrap_or_default().to_string_lossy();
            let dest = output_for(&dir.join(f.file_name().unwrap_or_default()), &suffix, &ext);
            fs::rename(&out, &dest).map_err(|e| e.to_string())?;
            last = Some(dest);
        }
        Ok(last)
    })();
    fs::remove_dir_all(&work).ok();
    result
}
