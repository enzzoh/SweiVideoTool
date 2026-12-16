mod media;
mod pdf;
mod tools;
mod ui;

use std::fs;
use std::path::PathBuf;
use tools::*;
use ui::*;

fn download_dir() -> PathBuf {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or(".".into());
    PathBuf::from(home).join("Downloads").join("SweiVideoTool")
}

const SIZES: [Option<f64>; 4] = [None, Some(25.0), Some(10.0), Some(8.0)];

fn download() -> Res<Option<PathBuf>> {
    header("baixar vídeo");
    let url = ask("cola o link, ou 0 pra voltar");
    if url == "0" || url.is_empty() {
        return Ok(None);
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("o link precisa começar com http:// ou https://".into());
    }
    let items = ["qualidade original (máxima)", "25 MB", "10 MB", "8 MB", "tamanho personalizado"];
    let Some(q) = menu("qualidade", &items, "voltar") else { return Ok(None) };
    let size = match SIZES.get(q) {
        Some(s) => *s,
        None => Some(ask_mb()),
    };
    let cookies = menu(
        "o site precisa de login? (usa os cookies do seu navegador)",
        &["não (tenta esse primeiro)", "sim, firefox", "sim, chrome", "sim, edge", "sim, brave"],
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
    c.args(["--no-playlist", "--windows-filenames", "--trim-filenames", "120", "--concurrent-fragments", "4"]);
    c.arg("-P").arg(&work).args(["-o", "%(title).100B [%(id).40B].%(ext)s"]);
    c.arg("--print-to-file").arg("after_move:filepath").arg(&list);
    if size.is_none() {
        // melhor vídeo + melhor áudio, sem reencodar
        c.args(["-f", "bv*+ba/b", "--merge-output-format", "mp4/mkv"]);
    } else {
        // vai ser comprimido, não faz sentido baixar 4K
        c.args(["-f", "bv*+ba/b", "-S", "res:1080", "--merge-output-format", "mp4/mkv"]);
    }
    if cookies > 0 {
        c.args(["--cookies-from-browser", ["firefox", "chrome", "edge", "brave"][cookies - 1]]);
    }
    c.arg("--").arg(&url);
    println!();
    let status = run(&mut c);
    let files = fs::read_to_string(&list).unwrap_or_default();
    fs::remove_file(&list).ok();
    let files: Vec<PathBuf> = files.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    if files.is_empty() {
        if size.is_some() {
            fs::remove_dir_all(&work).ok();
        }
        status?;
        return Err("nada foi baixado".into());
    }
    let Some(mb) = size else { return Ok(files.into_iter().last()) };
    let result = (|| {
        let mut last = None;
        for f in &files {
            let out = media::compress(f, mb)?;
            let stem = f.file_stem().unwrap_or_default().to_string_lossy();
            let dest = output_for(&dir.join(format!("{stem}.x")), &format!("_{mb}mb"), "mp4");
            fs::rename(&out, &dest).map_err(|e| e.to_string())?;
            last = Some(dest);
        }
        Ok(last)
    })();
    fs::remove_dir_all(&work).ok();
    result
}

fn ask_mb() -> f64 {
    loop {
        match ask("quantos MB?").replace(',', ".").parse::<f64>() {
            Ok(n) if n.is_finite() && n >= 1.0 => return n,
            _ => println!("{R}digita um número (mínimo 1){X}"),
        }
    }
}

fn compress_local() -> Res<Option<PathBuf>> {
    let items = ["25 MB", "10 MB", "8 MB", "tamanho personalizado"];
    let Some(q) = menu("comprimir vídeo", &items, "voltar") else { return Ok(None) };
    let mb = match q { 0 => 25.0, 1 => 10.0, 2 => 8.0, _ => ask_mb() };
    let Some(f) = ask_file() else { return Ok(None) };
    media::compress(&f, mb).map(Some)
}

fn status() -> Res<Option<PathBuf>> {
    header("dependências");
    for (bin, what) in [
        ("yt-dlp", "baixar vídeos"),
        ("ffmpeg", "converter / comprimir"),
        ("ffprobe", "ler info dos vídeos"),
        ("deno", "necessário pro YouTube"),
        ("pdftoppm", "PDF → imagem"),
        ("pdftotext", "PDF → texto"),
        (if cfg!(windows) || find("magick").is_some() { "magick" } else { "convert" }, "imagens → PDF"),
        ("soffice", "Office → PDF"),
    ] {
        match find(bin) {
            Some(_) => println!("  {G}[ok]{X}    {bin:<10} {D}{what}{X}"),
            None => println!("  {R}[falta]{X} {bin:<10} {D}{what}{X}"),
        }
    }
    Ok(None)
}

fn update() -> Res<Option<PathBuf>> {
    header("atualizar yt-dlp");
    run(cmd("yt-dlp")?.arg("-U"))?;
    Ok(None)
}

fn main() {
    enable_ansi();
    let items = [
        "baixar vídeo (youtube, tiktok, insta, x, reddit...)",
        "comprimir vídeo do pc (8 / 10 / 25 MB)",
        "vídeo → áudio",
        "converter formato de vídeo",
        "converter formato de áudio",
        "converter PDF",
        "ver o que tá instalado",
        "atualizar yt-dlp (se algum site parar de funcionar)",
    ];
    loop {
        let Some(op) = menu("o que vc quer fazer?", &items, "sair") else { break };
        let result = match op {
            0 => download(),
            1 => compress_local(),
            2 | 4 => {
                header(items[op]);
                match ask_file() {
                    Some(f) => media::to_audio(&f),
                    None => Ok(None),
                }
            }
            3 => {
                header(items[op]);
                match ask_file() {
                    Some(f) => media::to_video(&f),
                    None => Ok(None),
                }
            }
            5 => pdf::run_menu(),
            6 => status(),
            _ => update(),
        };
        match result {
            Ok(Some(p)) => println!("\n{G}✔ pronto: {}{X}", p.display()),
            Ok(None) => {}
            Err(e) => println!("\n{R}✘ {e}{X}"),
        }
        ask("enter pra voltar ao menu");
    }
    println!("{G}falou, SweiVideoTool desligando{X}");
}
