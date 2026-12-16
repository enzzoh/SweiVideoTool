use crate::tools::{cmd, ffmpeg, output_for, run, Res};
use crate::ui::{menu, CYAN, GREEN, RED, RESET};
use std::fs;
use std::path::{Path, PathBuf};

/// Tamanhos-alvo oferecidos nos menus de compressão (limites comuns de Discord e afins).
pub const SIZE_PRESETS_MB: [f64; 3] = [25.0, 10.0, 8.0];

fn probe(input: &Path, args: &[&str]) -> Res<String> {
    let o = cmd("ffprobe")?
        .args(["-v", "error"])
        .args(args)
        .args(["-of", "csv=p=0"])
        .arg(input)
        .output()
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn has_stream(input: &Path, kind: &str) -> Res<bool> {
    Ok(!probe(
        input,
        &["-select_streams", kind, "-show_entries", "stream=index"],
    )?
    .is_empty())
}

/// Comprime pra caber em `mb` megabytes com x264 em 2 passadas.
/// Se o resultado passar do limite, reduz o bitrate e tenta de novo (até 4 vezes).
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
        println!("{GREEN}já cabe em {mb}MB, não precisa comprimir{RESET}");
        return Ok(input.to_path_buf());
    }
    if !has_stream(input, "v:0")? {
        return Err("esse arquivo não tem vídeo".into());
    }
    let dur: f64 = probe(input, &["-show_entries", "format=duration"])?
        .parse()
        .map_err(|_| "não consegui ler a duração do vídeo".to_string())?;
    let audio = has_stream(input, "a:0")?;
    let out = output_for(input, &format!("_{mb}mb"), "mp4");
    let log = std::env::temp_dir().join(format!("SweiVideoTool-{}", std::process::id()));
    fs::create_dir_all(&log).map_err(|e| e.to_string())?;
    let passlog = log.join("pass");

    let mut budget = limit as f64 * 0.94;
    let result = (|| {
        for attempt in 1..=4 {
            let total_k = budget * 8.0 / dur / 1000.0;
            let audio_k = if !audio {
                0.0
            } else {
                (total_k * 0.15).clamp(24.0, 128.0).floor()
            };
            let video_k = (total_k - audio_k).floor();
            if video_k < 20.0 {
                return Err(format!(
                    "vídeo longo demais pra caber em {mb}MB, tenta um limite maior"
                ));
            }
            let h = match video_k as u32 {
                0..=199 => 240,
                200..=449 => 360,
                450..=999 => 480,
                1000..=2499 => 720,
                _ => 1080,
            };
            // limita o lado menor, então funciona com vídeo vertical também
            let vf = format!(
                "scale=w='if(gt(iw,ih),-2,min({h},trunc(iw/2)*2))':h='if(gt(iw,ih),min({h},trunc(ih/2)*2),-2)'"
            );
            println!("{CYAN}comprimindo (tentativa {attempt}) → {h}p, {video_k}k vídeo, {audio_k}k áudio{RESET}");
            for pass in ["1", "2"] {
                let mut c = ffmpeg()?;
                c.arg("-i").arg(input);
                c.args([
                    "-map", "0:v:0", "-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p",
                ]);
                c.args([
                    "-vf",
                    &vf,
                    "-b:v",
                    &format!("{video_k}k"),
                    "-pass",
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
            println!("{RED}passou do limite, tentando de novo...{RESET}");
            budget *= limit as f64 / got as f64 * 0.92;
        }
        Err(format!("não consegui chegar em {mb}MB"))
    })();
    fs::remove_dir_all(&log).ok();
    if result.is_err() {
        fs::remove_file(&out).ok();
    }
    result
}

fn convert_with(input: &Path, ext: &str, args: &[&str]) -> Res<PathBuf> {
    let out = output_for(input, "", ext);
    let mut c = ffmpeg()?;
    c.arg("-i").arg(input).args(args).arg(&out);
    if let Err(e) = run(&mut c) {
        fs::remove_file(&out).ok();
        return Err(e);
    }
    Ok(out)
}

pub fn to_audio(input: &Path) -> Res<Option<PathBuf>> {
    let fmts = ["mp3", "m4a", "wav", "flac", "ogg", "opus"];
    let Some(i) = menu("formato de áudio", &fmts, "voltar") else {
        return Ok(None);
    };
    if !has_stream(input, "a:0")? {
        return Err("esse arquivo não tem áudio".into());
    }
    let args: &[&str] = match fmts[i] {
        "mp3" => &["-vn", "-c:a", "libmp3lame", "-q:a", "0"],
        "m4a" => &["-vn", "-c:a", "aac", "-b:a", "256k"],
        "wav" => &["-vn", "-c:a", "pcm_s16le"],
        "flac" => &["-vn", "-c:a", "flac"],
        "ogg" => &["-vn", "-c:a", "libvorbis", "-q:a", "6"],
        _ => &["-vn", "-c:a", "libopus", "-b:a", "160k"],
    };
    convert_with(input, fmts[i], args).map(Some)
}

pub fn to_video(input: &Path) -> Res<Option<PathBuf>> {
    let fmts = ["mp4", "mkv", "webm", "mov", "avi", "gif"];
    let Some(i) = menu("formato de vídeo", &fmts, "voltar") else {
        return Ok(None);
    };
    if !has_stream(input, "v:0")? {
        return Err("esse arquivo não tem vídeo".into());
    }
    const EVEN: &str = "scale=trunc(iw/2)*2:trunc(ih/2)*2";
    let args: &[&str] = match fmts[i] {
        "mp4" | "mov" | "mkv" => &["-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p", "-vf", EVEN, "-c:a", "aac", "-b:a", "192k"],
        "webm" => &["-c:v", "libvpx-vp9", "-crf", "30", "-b:v", "0", "-row-mt", "1", "-deadline", "good", "-cpu-used", "4", "-c:a", "libopus"],
        "avi" => &["-c:v", "mpeg4", "-q:v", "3", "-c:a", "libmp3lame", "-q:a", "2"],
        _ => &["-vf", "fps=15,scale='min(480,iw)':-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse", "-loop", "0"],
    };
    convert_with(input, fmts[i], args).map(Some)
}
