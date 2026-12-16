use std::path::{Path, PathBuf};
use std::process::Command;

/// Erros viram mensagem pro usuário; num CLI desse tamanho não precisa de tipo próprio.
pub type Res<T> = Result<T, String>;

/// Procura o programa ao lado do executável, no PATH e em pastas de instalação conhecidas.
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
        .ok_or_else(|| format!("'{name}' não está instalado (veja o README.md)"))
}

pub fn run(c: &mut Command) -> Res<()> {
    let s = c
        .status()
        .map_err(|e| format!("não consegui executar: {e}"))?;
    if s.success() {
        Ok(())
    } else {
        Err(format!("o programa terminou com erro ({s})"))
    }
}

/// Nome do ImageMagick: `magick` (v7) ou `convert` (v6).
/// No Windows sempre `magick`: lá existe um convert.exe do sistema que NÃO é o ImageMagick.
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

/// Caminho de saída ao lado de `input` que nunca sobrescreve um arquivo existente.
pub fn output_for(input: &Path, suffix: &str, ext: &str) -> PathBuf {
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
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
        assert_eq!(
            output_for(&input, "_paginas", ""),
            dir.join("clip.v2_paginas")
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
