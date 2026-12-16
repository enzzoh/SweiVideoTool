use std::path::{Path, PathBuf};
use std::process::Command;

pub type Res<T> = Result<T, String>;

/// Procura o programa ao lado do executavel, no PATH e em pastas conhecidas.
pub fn find(name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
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
    dirs.into_iter().map(|d| d.join(&file)).find(|p| p.is_file())
}

pub fn cmd(name: &str) -> Res<Command> {
    find(name)
        .map(Command::new)
        .ok_or_else(|| format!("'{name}' não está instalado (veja o LEIA-ME.md)"))
}

pub fn run(c: &mut Command) -> Res<()> {
    let s = c.status().map_err(|e| format!("não consegui executar: {e}"))?;
    if s.success() { Ok(()) } else { Err(format!("o programa terminou com erro ({s})")) }
}

pub fn ffmpeg() -> Res<Command> {
    let mut c = cmd("ffmpeg")?;
    c.args(["-hide_banner", "-loglevel", "error", "-stats", "-nostdin", "-y"]);
    Ok(c)
}

/// Caminho de saida que nunca sobrescreve um arquivo existente.
pub fn output_for(input: &Path, suffix: &str, ext: &str) -> PathBuf {
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let dir = input.parent().unwrap_or(Path::new("."));
    let dot = if ext.is_empty() { String::new() } else { format!(".{ext}") };
    let mut out = dir.join(format!("{stem}{suffix}{dot}"));
    let mut n = 2;
    while out.exists() {
        out = dir.join(format!("{stem}{suffix}_{n}{dot}"));
        n += 1;
    }
    out
}
