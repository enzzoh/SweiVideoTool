use crate::tools::{cmd, magick_bin, output_for, run, Res};
use crate::ui::{ask_file, menu, GREEN, RESET};
use std::fs;
use std::path::PathBuf;

pub fn run_menu() -> Res<Option<PathBuf>> {
    let items = [
        "PDF → PNG (uma imagem por página)",
        "PDF → JPG (uma imagem por página)",
        "PDF → TXT",
        "imagens → PDF",
        "Word / PowerPoint / Excel / ODT → PDF",
    ];
    let Some(i) = menu("pdf", &items, "voltar") else {
        return Ok(None);
    };
    match i {
        0 | 1 => {
            let Some(f) = ask_file() else { return Ok(None) };
            let dir = output_for(&f, "_paginas", "");
            fs::create_dir(&dir).map_err(|e| e.to_string())?;
            let kind = if i == 0 { "-png" } else { "-jpeg" };
            let r = cmd("pdftoppm")
                .and_then(|mut c| run(c.args([kind, "-r", "200"]).arg(&f).arg(dir.join("pagina"))));
            if let Err(e) = r {
                fs::remove_dir_all(&dir).ok();
                return Err(e);
            }
            Ok(Some(dir))
        }
        2 => {
            let Some(f) = ask_file() else { return Ok(None) };
            let out = output_for(&f, "", "txt");
            run(cmd("pdftotext")?
                .args(["-layout", "-enc", "UTF-8"])
                .arg(&f)
                .arg(&out))?;
            Ok(Some(out))
        }
        3 => {
            println!("manda as imagens na ordem, uma por vez. quando acabar digita 0");
            let mut imgs = Vec::new();
            while let Some(f) = ask_file() {
                imgs.push(f);
                println!("{GREEN}+ {} imagem(ns){RESET}", imgs.len());
            }
            let Some(first) = imgs.first() else {
                return Ok(None);
            };
            let out = output_for(first, "", "pdf");
            run(cmd(magick_bin())?.args(&imgs).arg("-auto-orient").arg(&out))?;
            Ok(Some(out))
        }
        _ => {
            let Some(f) = ask_file() else { return Ok(None) };
            // converte numa pasta temporária pra não sobrescrever um PDF existente
            let tmp = output_for(&f, "_tmp_pdf", "");
            fs::create_dir(&tmp).map_err(|e| e.to_string())?;
            let r = (|| {
                run(cmd("soffice")?
                    .args(["--headless", "--convert-to", "pdf", "--outdir"])
                    .arg(&tmp)
                    .arg(&f))?;
                // soffice mantém o nome inteiro: "rel.v2.docx" vira "rel.v2.pdf"
                let mut name = f.file_stem().unwrap_or_default().to_os_string();
                name.push(".pdf");
                let made = tmp.join(name);
                if !made.exists() {
                    return Err(
                        "o LibreOffice não gerou o PDF (feche ele se estiver aberto)".to_string(),
                    );
                }
                let out = output_for(&f, "", "pdf");
                fs::rename(&made, &out).map_err(|e| e.to_string())?;
                Ok(Some(out))
            })();
            fs::remove_dir_all(&tmp).ok();
            r
        }
    }
}
