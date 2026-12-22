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

/// Codec name of the first matching stream, or "" if there is none.
fn codec(input: &Path, kind: &str) -> Res<String> {
    let out = probe(
        input,
        &[
            "-select_streams",
            kind,
            "-show_entries",
            "stream=codec_name",
        ],
    )?;
    // .ts files list the same stream twice
    Ok(out
        .split([',', '\r', '\n'])
        .next()
        .unwrap_or("")
        .to_string())
}

/// Duration in seconds. Browser recordings (.webm) don't store it, so use the last timestamp.
fn duration(input: &Path) -> Res<f64> {
    let valid = |s: &str| {
        s.trim()
            .parse()
            .ok()
            .filter(|d: &f64| d.is_finite() && *d > 0.0)
    };
    if let Some(d) = valid(&probe(input, &["-show_entries", "format=duration"])?) {
        return Ok(d);
    }
    let times = probe(
        input,
        &["-select_streams", "V:0", "-show_entries", "packet=pts_time"],
    )?;
    times
        .lines()
        .filter_map(|l| valid(l.trim_end_matches(',')))
        .reduce(f64::max)
        .ok_or_else(|| "couldn't read the video duration".into())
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
    let codec = codec(input, "V:0")?;
    // Uppercase V excludes embedded album covers and thumbnails.
    if codec.is_empty() {
        return Err("this file has no video".into());
    }
    if size <= limit && is_mp4 && codec == "h264" {
        println!("{GREEN}already under {mb} MB, no compression needed{RESET}");
        return Ok(input.to_path_buf());
    }
    let dur = duration(input)?;
    let audio = has_stream(input, "a:0")?;
    let out = output_for(input, &format!("_{mb}mb"), "mp4");
    let log = crate::tools::temp_folder(&std::env::temp_dir())?;
    let passlog = log.join("pass");

    // a small file with a big limit must not be inflated up to that limit:
    // stop at twice the original size, or 2.5 Mbit/s (enough for 1080p) if that is more
    let useful = (size as f64 * 2.0).max(dur * 2_500_000.0 / 8.0);
    let mut budget = useful.min(limit as f64) * 0.94;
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
                    "0:V:0",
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
        "opus" => ("a:0", &["-vn", "-c:a", "libopus", "-b:a", "160k", "-ac", "2"]),
        "mp4" | "mov" | "mkv" => (
            "V:0",
            &["-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p", "-vf", EVEN, "-c:a", "aac", "-b:a", "192k"],
        ),
        "webm" => (
            "V:0",
            &["-c:v", "libvpx-vp9", "-crf", "30", "-b:v", "0", "-row-mt", "1", "-deadline", "good", "-cpu-used", "4", "-c:a", "libopus", "-ac", "2"],
        ),
        "avi" => ("V:0", &["-c:v", "mpeg4", "-q:v", "3", "-c:a", "libmp3lame", "-q:a", "2"]),
        "gif" => (
            "V:0",
            &["-vf", "fps=15,scale='min(480,iw)':-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse", "-loop", "0"],
        ),
        _ => return Err(format!("unsupported format: {fmt}")),
    };
    if !has_stream(input, needs)? {
        return Err(if needs == "V:0" {
            "this file has no video"
        } else {
            "this file has no audio"
        }
        .into());
    }
    let out = output_for(input, "", fmt);
    let mut c = ffmpeg()?;
    c.arg("-i").arg(input);
    if needs == "V:0" {
        c.args(["-map", "0:V:0"]);
        if fmt != "gif" {
            c.args(["-map", "0:a:0?"]);
        }
    }
    c.args(args).arg(&out);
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
    let video = codec(input, "V:0")?;
    if video.is_empty() {
        return Err("this file has no video".into());
    }
    let copy_ok = fmt == "mkv" || {
        let audio = codec(input, "a:0")?;
        video == "h264" && ["", "aac", "mp3"].contains(&audio.as_str())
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
            .args(["-map", "0:V:0", "-map", "0:a:0?", "-c", "copy"])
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires FFmpeg and FFprobe"]
    fn album_art_is_not_video() {
        let dir = crate::tools::temp_folder(&std::env::temp_dir()).unwrap();
        let input = dir.join("audio with cover.mp3");
        run(ffmpeg()
            .unwrap()
            .args([
                "-f",
                "lavfi",
                "-i",
                "sine=duration=1",
                "-f",
                "lavfi",
                "-i",
                "color=size=64x64:duration=1",
                "-map",
                "0:a",
                "-map",
                "1:v",
                "-c:a",
                "libmp3lame",
                "-c:v",
                "mjpeg",
                "-frames:v",
                "1",
                "-disposition:v",
                "attached_pic",
            ])
            .arg(&input))
        .unwrap();
        assert!(has_stream(&input, "v:0").unwrap());
        assert_eq!(
            convert(&input, "mp4").unwrap_err(),
            "this file has no video"
        );
        assert_eq!(compress(&input, 1.0).unwrap_err(), "this file has no video");
        assert_eq!(
            remux_or_convert(&input, "mkv").unwrap_err(),
            "this file has no video"
        );
        assert!(convert(&input, "wav").unwrap().is_file());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "requires FFmpeg and FFprobe"]
    fn compress_silent_portrait_without_overwriting() {
        let dir = crate::tools::temp_folder(&std::env::temp_dir()).unwrap();
        let input = dir.join("portrait.mkv");
        run(ffmpeg()
            .unwrap()
            .args([
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=240x420:duration=3",
                "-c:v",
                "ffv1",
            ])
            .arg(&input))
        .unwrap();
        let existing = dir.join("portrait_1mb.mp4");
        fs::write(&existing, b"original").unwrap();
        let out = compress(&input, 1.0).unwrap();
        assert_eq!(fs::read(existing).unwrap(), b"original");
        assert!(fs::metadata(&out).unwrap().len() <= 1024 * 1024);
        assert!(has_stream(&out, "V:0").unwrap());
        assert!(!has_stream(&out, "a:0").unwrap());
        assert_eq!(compress(&out, 1.0).unwrap(), out);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "requires FFmpeg and FFprobe"]
    fn surround_and_missing_duration() {
        let dir = crate::tools::temp_folder(&std::env::temp_dir()).unwrap();
        let surround = dir.join("surround.wav");
        let tone = "sine=duration=1,aformat=channel_layouts=5.1(side)";
        run(ffmpeg()
            .unwrap()
            .args(["-f", "lavfi", "-i", tone])
            .arg(&surround))
        .unwrap();
        assert!(convert(&surround, "opus").is_ok());

        // -live leaves the duration out, like browser recordings do
        let live = dir.join("live.webm");
        let video = "testsrc2=size=160x120:duration=2";
        run(ffmpeg()
            .unwrap()
            .args(["-f", "lavfi", "-i", video, "-live", "1"])
            .arg(&live))
        .unwrap();
        assert!((duration(&live).unwrap() - 2.0).abs() < 0.2);

        // a big limit must not blow the file up to that size
        let out = compress(&live, 100.0).unwrap();
        assert!(fs::metadata(out).unwrap().len() < 5 * 1024 * 1024);
        fs::remove_dir_all(dir).unwrap();
    }
}
