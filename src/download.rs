use crate::media::{self, AUDIO_FORMATS};
use crate::tools::{cmd, output_for, run, Res};
use crate::ui::{ask, ask_mb, header, menu, RED, RESET};
use std::fs;
use std::path::{Path, PathBuf};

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
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // a fresh, never-reused folder: leftovers from an interrupted run (same PID reused later)
    // must never be mistaken for this download, so create_dir fails instead of reusing one
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let work = dir.join(format!(".tmp-{}-{nanos}", std::process::id()));
    fs::create_dir(&work).map_err(|e| format!("couldn't create a temp folder: {e}"))?;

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
            // keep the original streams; remux_or_convert below picks copy vs re-encode
            "mp4" | "mkv" | "mov" if size.is_none() => {
                if fmt != "mkv" {
                    // YouTube's best streams are AV1/VP9 + Opus, which Windows' players can't open
                    // inside an mp4; prefer H.264 + AAC so the file plays everywhere
                    c.args(["-S", "vcodec:h264,acodec:aac"]);
                }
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
    // a failed run can leave .part fragments behind; never treat those as a result
    let mut files: Vec<PathBuf> = fs::read_dir(&work)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && !is_partial(p))
        .collect();
    files.sort();
    if files.is_empty() {
        fs::remove_dir_all(&work).ok();
        status?;
        let msg = if thumbnail {
            "this link has no thumbnail"
        } else {
            "nothing was downloaded"
        };
        return Err(msg.into());
    }
    if let Err(e) = &status {
        // e.g. one item of a multi-video post failed; still deliver the ones that worked
        println!("{RED}some items failed to download ({e}){RESET}");
    }

    let suffix = size.map(|mb| format!("_{mb}mb")).unwrap_or_default();
    let mut last = None;
    let mut all_moved = true;
    for f in &files {
        let processed = match size {
            Some(mb) => media::compress(f, mb),
            None if matches!(fmt, "mp4" | "mkv" | "mov") => media::remux_or_convert(f, fmt),
            None if f.extension().is_some_and(|e| e.eq_ignore_ascii_case(fmt)) => Ok(f.clone()),
            None => media::convert(f, fmt),
        };
        // if compressing/converting fails, keep the original download instead of losing it
        let (out, suffix) = match processed {
            Ok(out) => (out, suffix.as_str()),
            Err(e) => {
                println!("{RED}✘ {e}. keeping the original file instead{RESET}");
                (f.clone(), "")
            }
        };
        let ext = out.extension().unwrap_or_default().to_string_lossy();
        let dest = output_for(&dir.join(f.file_name().unwrap_or_default()), suffix, &ext);
        match fs::rename(&out, &dest) {
            Ok(()) => last = Some(dest),
            Err(e) => {
                println!("{RED}✘ couldn't move {}: {e}{RESET}", out.display());
                all_moved = false;
            }
        }
    }
    // never delete the temp folder while it still holds something we failed to move out
    if all_moved {
        fs::remove_dir_all(&work).ok();
    } else {
        println!("{RED}leftover files are in {}{RESET}", work.display());
    }
    Ok(last)
}

/// yt-dlp's in-progress files: `.part`, `.part-Frag3`, `.ytdl`, `.temp`.
fn is_partial(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.starts_with("part") || e == "ytdl" || e == "temp")
}

#[cfg(test)]
mod tests {
    use super::is_partial;
    use std::path::Path;

    #[test]
    fn partial_downloads_are_skipped() {
        assert!(is_partial(Path::new("a.mp4.part")));
        assert!(is_partial(Path::new("a.mp4.part-Frag3")));
        assert!(is_partial(Path::new("a.mp4.ytdl")));
        assert!(!is_partial(Path::new("a.mp4")));
    }
}
