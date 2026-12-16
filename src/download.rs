use crate::media::{self, SIZE_PRESETS_MB};
use crate::tools::{cmd, output_for, run, Res};
use crate::ui::{ask, ask_mb, header, menu};
use std::fs;
use std::path::PathBuf;

const BROWSERS: [&str; 4] = ["firefox", "chrome", "edge", "brave"];

fn download_dir() -> PathBuf {
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or(".".into());
    PathBuf::from(home).join("Downloads").join("SweiVideoTool")
}

/// Baixa um vídeo com yt-dlp e, se o usuário pediu um tamanho, comprime.
pub fn run_menu() -> Res<Option<PathBuf>> {
    header("baixar vídeo");
    let url = ask("cola o link, ou 0 pra voltar");
    if url == "0" || url.is_empty() {
        return Ok(None);
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("o link precisa começar com http:// ou https://".into());
    }
    let items = [
        "qualidade original (máxima)",
        "25 MB",
        "10 MB",
        "8 MB",
        "tamanho personalizado",
    ];
    let Some(q) = menu("qualidade", &items, "voltar") else {
        return Ok(None);
    };
    let size = match q {
        0 => None,
        i => Some(SIZE_PRESETS_MB.get(i - 1).copied().unwrap_or_else(ask_mb)),
    };
    let cookies = menu(
        "o site precisa de login? (usa os cookies do seu navegador)",
        &[
            "não (tenta esse primeiro)",
            "sim, firefox",
            "sim, chrome",
            "sim, edge",
            "sim, brave",
        ],
        "não",
    )
    .unwrap_or(0);

    let dir = download_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let list = std::env::temp_dir().join(format!("SweiVideoTool-{}.txt", std::process::id()));
    fs::remove_file(&list).ok();
    // pra comprimir baixa numa pasta temporária, assim nunca mexe num original já baixado
    let work = match size {
        Some(_) => dir.join(format!(".tmp-{}", std::process::id())),
        None => dir.clone(),
    };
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
    c.arg("--print-to-file")
        .arg("after_move:filepath")
        .arg(&list);
    // melhor vídeo + melhor áudio, sem reencodar
    c.args(["-f", "bv*+ba/b", "--merge-output-format", "mp4/mkv"]);
    if size.is_some() {
        // vai ser comprimido, não faz sentido baixar 4K
        c.args(["-S", "res:1080"]);
    }
    if cookies > 0 {
        c.args(["--cookies-from-browser", BROWSERS[cookies - 1]]);
    }
    c.arg("--").arg(&url);
    println!();
    let status = run(&mut c);
    let files = fs::read_to_string(&list).unwrap_or_default();
    fs::remove_file(&list).ok();
    let files: Vec<PathBuf> = files
        .lines()
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .collect();
    if files.is_empty() {
        if size.is_some() {
            fs::remove_dir_all(&work).ok();
        }
        status?;
        return Err("nada foi baixado".into());
    }
    let Some(mb) = size else {
        return Ok(files.into_iter().last());
    };
    let result = (|| {
        let mut last = None;
        for f in &files {
            let out = media::compress(f, mb)?;
            let stem = f.file_stem().unwrap_or_default().to_string_lossy();
            // output_for usa o stem, então a extensão ".x" é só um marcador
            let dest = output_for(&dir.join(format!("{stem}.x")), &format!("_{mb}mb"), "mp4");
            fs::rename(&out, &dest).map_err(|e| e.to_string())?;
            last = Some(dest);
        }
        Ok(last)
    })();
    fs::remove_dir_all(&work).ok();
    result
}
