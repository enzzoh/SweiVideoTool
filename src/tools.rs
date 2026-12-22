use std::path::{Path, PathBuf};
use std::process::Command;

/// Errors are user-facing messages; a CLI this size doesn't need its own error type.
pub type Res<T> = Result<T, String>;

/// Looks for a program next to the executable, in PATH and in known install folders.
pub fn find(name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    {
        dirs.push(d);
    }
    if let Some(p) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&p));
    }
    if name == "soffice" {
        dirs.push(r"C:\Program Files\LibreOffice\program".into());
        dirs.push(r"C:\Program Files (x86)\LibreOffice\program".into());
        dirs.push("/Applications/LibreOffice.app/Contents/MacOS".into());
    }
    dirs.into_iter()
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
}

pub fn cmd(name: &str) -> Res<Command> {
    find(name)
        .map(Command::new)
        .ok_or_else(|| format!("'{name}' is not installed (see README.md)"))
}

pub fn run(c: &mut Command) -> Res<()> {
    let s = c.status().map_err(|e| format!("failed to run: {e}"))?;
    if s.success() {
        Ok(())
    } else {
        Err(format!("the program exited with an error ({s})"))
    }
}

/// ImageMagick binary name: `magick` (v7) or `convert` (v6).
/// Always `magick` on Windows: it ships a system convert.exe that is NOT ImageMagick.
pub fn magick_bin() -> &'static str {
    if cfg!(windows) || find("magick").is_some() {
        "magick"
    } else {
        "convert"
    }
}

pub fn ffmpeg() -> Res<Command> {
    let mut c = cmd("ffmpeg")?;
    c.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-stats",
        "-nostdin",
        "-y",
    ]);
    Ok(c)
}

/// Never reuse a folder left by an interrupted process with the same PID.
pub fn temp_folder(parent: &Path) -> Res<PathBuf> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let work = parent.join(format!(".swei-{}-{nanos}", std::process::id()));
    std::fs::create_dir(&work).map_err(|e| format!("couldn't create a temp folder: {e}"))?;

    Ok(work)
}

/// Output path next to `input` that never overwrites an existing file.
pub fn output_for(input: &Path, suffix: &str, ext: &str) -> PathBuf {
    let mut stem = input
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    // a file name can't pass 255 characters; leave room for the suffix, "_2" and extension
    while stem.len() + suffix.len() + ext.len() > 245 {
        stem.pop();
    }
    let dir = input.parent().unwrap_or(Path::new("."));
    let dot = if ext.is_empty() {
        String::new()
    } else {
        format!(".{ext}")
    };
    let mut out = dir.join(format!("{stem}{suffix}{dot}"));
    let mut n = 2;
    while out.exists() {
        out = dir.join(format!("{stem}{suffix}_{n}{dot}"));
        n += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::output_for;
    use std::fs;

    #[test]
    fn output_for_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("svt-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let input = dir.join("clip.v2.mkv");
        assert_eq!(
            output_for(&input, "_8mb", "mp4"),
            dir.join("clip.v2_8mb.mp4")
        );
        fs::write(dir.join("clip.v2_8mb.mp4"), "").unwrap();
        assert_eq!(
            output_for(&input, "_8mb", "mp4"),
            dir.join("clip.v2_8mb_2.mp4")
        );
        assert_eq!(output_for(&input, "_pages", ""), dir.join("clip.v2_pages"));
        let long = output_for(
            &dir.join(format!("{}.mkv", "ã".repeat(125))),
            "_180mb",
            "mp4",
        );
        fs::write(&long, "").unwrap();
        assert!(long.to_string_lossy().ends_with("ã_180mb.mp4"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
