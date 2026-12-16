use crate::tools::{cmd, ffmpeg, output_for, run, Res};
use crate::ui::{menu, CYAN, GREEN, RED, RESET};
use std::fs;
use std::path::{Path, PathBuf};

pub const VIDEO_FORMATS: [&str; 6] = ["mp4", "mkv", "webm", "mov", "avi", "gif"];
pub const AUDIO_FORMATS: [&str; 6] = ["mp3", "m4a", "wav", "flac", "ogg", "opus"];

fn probe(input: &Path, args: &[&str]) -> Res<String> {
    let o = cmd("ffprobe")?
        .args(["-v", "error"])
        .args(args)
        .args(["-of", "csv=p=0"])
        .arg(input)
        .output()
        .map_err(|e| e.to_string())?;
    // without this, an unreadable file looks like "no video"/"no audio" instead of the real reason
    if !o.status.success() {
        let why = String::from_utf8_lossy(&o.stderr);
        // ffprobe prefixes the path ("C:\\x.mp4: Invalid data..."); keep just the reason
        let why = why
            .lines()
            .last()
            .and_then(|l| l.rsplit(": ").next())
            .unwrap_or("unknown error");
        return Err(format!("couldn't read this file ({})", why.trim()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn has_stream(input: &Path, kind: &str) -> Res<bool> {
    Ok(!probe(
        input,
        &["-select_streams", kind, "-show_entries", "stream=index"],
    )?
    .is_empty())
}

/// Compresses to fit in `mb` megabytes using two-pass x264.
/// If the result is still too big, lowers the bitrate and retries (up to 4 times).
pub fn compress(input: &Path, mb: f64) -> Res<PathBuf> {
    let limit = (mb * 1024.0 * 1024.0) as u64;
    let size = fs::metadata(input).map_err(|e| e.to_string())?.len();
    let is_mp4 = input
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mp4"));
    let codec = probe(
        input,
        &[
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=codec_name",
        ],
    )?;
    if size <= limit && is_mp4 && codec.starts_with("h264") {
        println!("{GREEN}already under {mb} MB, no compression needed{RESET}");
        return Ok(input.to_path_buf());
    }
    if !has_stream(input, "v:0")? {
        return Err("this file has no video".into());
    }
    let dur: f64 = probe(input, &["-show_entries", "format=duration"])?
        .parse()
        .map_err(|_| "couldn't read the video duration".to_string())?;
    let audio = has_stream(input, "a:0")?;
    let out = output_for(input, &format!("_{mb}mb"), "mp4");
    let log = std::env::temp_dir().join(format!("SweiVideoTool-{}", std::process::id()));
    fs::create_dir_all(&log).map_err(|e| e.to_string())?;
    let passlog = log.join("pass");

    let mut budget = limit as f64 * 0.94;
    let result = (|| {
        for attempt in 1..=4 {
            let total_k = budget * 8.0 / dur / 1000.0;
            let audio_k = if audio {
                (total_k * 0.15).clamp(24.0, 128.0).floor()
            } else {
                0.0
            };
            let video_k = (total_k - audio_k).floor();
            if video_k < 20.0 {
                return Err(format!(
                    "video is too long to fit in {mb} MB, try a bigger limit"
                ));
            }
            let h = match video_k as u32 {
                0..=199 => 240,
                200..=449 => 360,
                450..=999 => 480,
                1000..=2499 => 720,
                _ => 1080,
            };
            // caps the shorter side, so vertical videos work too
            let vf = format!(
                "scale=w='if(gt(iw,ih),-2,min({h},trunc(iw/2)*2))':h='if(gt(iw,ih),min({h},trunc(ih/2)*2),-2)'"
            );
            println!("{CYAN}compressing (attempt {attempt}) → {h}p, {video_k}k video, {audio_k}k audio{RESET}");
            for pass in ["1", "2"] {
                let mut c = ffmpeg()?;
                c.arg("-i").arg(input);
                // vfr drops duplicate timestamps from screen/game captures (the "non monotonic dts" errors)
                c.args([
                    "-map",
                    "0:v:0",
                    "-c:v",
                    "libx264",
                    "-preset",
                    "medium",
                    "-pix_fmt",
                    "yuv420p",
                    "-fps_mode",
                    "vfr",
                ]);
                c.args([
                    "-vf",
                    &vf,
                    "-b:v",
                    &format!("{video_k}k"),
                    // video only: a plain -pass also makes the aac encoder look for a pass log
                    "-pass:v",
                    pass,
                    "-passlogfile",
                ]);
                c.arg(&passlog);
                if pass == "1" {
                    c.args([
                        "-an",
                        "-f",
                        "null",
                        if cfg!(windows) { "NUL" } else { "/dev/null" },
                    ]);
                } else {
                    if audio {
                        c.args([
                            "-map",
                            "0:a:0",
                            "-c:a",
                            "aac",
                            "-ac",
                            "2",
                            "-b:a",
                            &format!("{audio_k}k"),
                        ]);
                    }
                    c.args(["-movflags", "+faststart"]).arg(&out);
                }
                run(&mut c)?;
            }
            let got = fs::metadata(&out).map_err(|e| e.to_string())?.len();
            if got <= limit {
                return Ok(out.clone());
            }
            println!("{RED}over the limit, retrying...{RESET}");
            budget *= limit as f64 / got as f64 * 0.92;
        }
        Err(format!("couldn't get it under {mb} MB"))
    })();
    fs::remove_dir_all(&log).ok();
    if result.is_err() {
        fs::remove_file(&out).ok();
    }
    result
}

/// Converts `input` to `fmt` (one of VIDEO_FORMATS or AUDIO_FORMATS), next to the original.
pub fn convert(input: &Path, fmt: &str) -> Res<PathBuf> {
    const EVEN: &str = "scale=trunc(iw/2)*2:trunc(ih/2)*2";
    let (needs, args): (&str, &[&str]) = match fmt {
        "mp3" => ("a:0", &["-vn", "-c:a", "libmp3lame", "-q:a", "0"]),
        "m4a" => ("a:0", &["-vn", "-c:a", "aac", "-b:a", "256k"]),
        "wav" => ("a:0", &["-vn", "-c:a", "pcm_s16le"]),
        "flac" => ("a:0", &["-vn", "-c:a", "flac"]),
        "ogg" => ("a:0", &["-vn", "-c:a", "libvorbis", "-q:a", "6"]),
        "opus" => ("a:0", &["-vn", "-c:a", "libopus", "-b:a", "160k"]),
        "mp4" | "mov" | "mkv" => (
            "v:0",
            &["-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p", "-vf", EVEN, "-c:a", "aac", "-b:a", "192k"],
        ),
        "webm" => (
            "v:0",
            &["-c:v", "libvpx-vp9", "-crf", "30", "-b:v", "0", "-row-mt", "1", "-deadline", "good", "-cpu-used", "4", "-c:a", "libopus"],
        ),
        "avi" => ("v:0", &["-c:v", "mpeg4", "-q:v", "3", "-c:a", "libmp3lame", "-q:a", "2"]),
        "gif" => (
            "v:0",
            &["-vf", "fps=15,scale='min(480,iw)':-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse", "-loop", "0"],
        ),
        _ => return Err(format!("unsupported format: {fmt}")),
    };
    if !has_stream(input, needs)? {
        return Err(if needs == "v:0" {
            "this file has no video"
        } else {
            "this file has no audio"
        }
        .into());
    }
    let out = output_for(input, "", fmt);
    let mut c = ffmpeg()?;
    c.arg("-i").arg(input).args(args).arg(&out);
    if let Err(e) = run(&mut c) {
        fs::remove_file(&out).ok();
        return Err(e);
    }
    Ok(out)
}

/// For downloads: rewraps without re-encoding when the target container can hold the streams
/// and the result plays everywhere (H.264 + AAC/MP3 for mp4/mov, anything for mkv);
/// otherwise does a full conversion.
pub fn remux_or_convert(input: &Path, fmt: &str) -> Res<PathBuf> {
    let codec = |sel| {
        probe(
            input,
            &["-select_streams", sel, "-show_entries", "stream=codec_name"],
        )
    };
    let copy_ok = fmt == "mkv" || {
        let audio = codec("a:0")?;
        codec("v:0")? == "h264" && ["", "aac", "mp3"].contains(&audio.as_str())
    };
    if copy_ok {
        if input
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(fmt))
        {
            return Ok(input.to_path_buf());
        }
        let out = output_for(input, "", fmt);
        let mut c = ffmpeg()?;
        c.arg("-i")
            .arg(input)
            .args(["-map", "0:v:0", "-map", "0:a:0?", "-c", "copy"])
            .arg(&out);
        if run(&mut c).is_ok() {
            return Ok(out);
        }
        fs::remove_file(&out).ok();
    }
    convert(input, fmt)
}

/// Asks for a format from `formats` and converts `input` to it.
pub fn convert_menu(input: &Path, title: &str, formats: &[&str]) -> Res<Option<PathBuf>> {
    let Some(i) = menu(title, formats, "back") else {
        return Ok(None);
    };
    convert(input, formats[i]).map(Some)
}
