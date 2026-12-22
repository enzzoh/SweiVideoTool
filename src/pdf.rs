use crate::picker;
use crate::tools::{cmd, magick_bin, output_for, run, temp_folder, Res};
use crate::ui::{ask_file, menu, GREEN, RESET};
use std::fs;
use std::path::{Path, PathBuf};

pub fn run_menu() -> Res<Option<PathBuf>> {
    let items = [
        "PDF → PNG (one image per page)",
        "PDF → JPG (one image per page)",
        "PDF → TXT",
        "images → PDF",
        "Word / PowerPoint / Excel / ODT → PDF",
    ];
    let Some(i) = menu("pdf", &items, "back") else {
        return Ok(None);
    };
    match i {
        0 | 1 => {
            let Some(f) = ask_file(picker::PDF) else {
                return Ok(None);
            };
            let dir = output_for(&f, "_pages", "");
            fs::create_dir(&dir).map_err(|e| e.to_string())?;
            let kind = if i == 0 { "-png" } else { "-jpeg" };
            let r = cmd("pdftoppm")
                .and_then(|mut c| run(c.args([kind, "-r", "200"]).arg(&f).arg(dir.join("page"))));
            if let Err(e) = r {
                fs::remove_dir_all(&dir).ok();
                return Err(e);
            }
            Ok(Some(dir))
        }
        2 => {
            let Some(f) = ask_file(picker::PDF) else {
                return Ok(None);
            };
            let out = output_for(&f, "", "txt");
            run(cmd("pdftotext")?
                .args(["-layout", "-enc", "UTF-8"])
                .arg(&f)
                .arg(&out))
            .inspect_err(|_| {
                fs::remove_file(&out).ok();
            })?;
            Ok(Some(out))
        }
        3 => {
            println!("choose the images in order, one at a time. type 0 when done");
            let mut imgs = Vec::new();
            while let Some(f) = ask_file(picker::IMAGE) {
                imgs.push(f);
                println!("{GREEN}+ {} image(s){RESET}", imgs.len());
            }
            let Some(first) = imgs.first() else {
                return Ok(None);
            };
            images_to_pdf(&imgs, first).map(Some)
        }
        _ => {
            let Some(f) = ask_file(picker::OFFICE) else {
                return Ok(None);
            };
            // convert into a temp folder so an existing PDF is never overwritten
            let tmp = output_for(&f, "_tmp_pdf", "");
            fs::create_dir(&tmp).map_err(|e| e.to_string())?;
            let r = (|| {
                run(cmd("soffice")?
                    .args(["--headless", "--convert-to", "pdf", "--outdir"])
                    .arg(&tmp)
                    .arg(&f))?;
                // soffice keeps the full name: "report.v2.docx" becomes "report.v2.pdf"
                let mut name = f.file_stem().unwrap_or_default().to_os_string();
                name.push(".pdf");
                let made = tmp.join(name);
                if !made.exists() {
                    return Err(
                        "LibreOffice did not create the PDF (close it if it is open)".to_string(),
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

/// ImageMagick expands things like %d in output names ("50%d.pdf" becomes "500.pdf"),
/// so it writes to a plain name first.
fn images_to_pdf(imgs: &[PathBuf], first: &Path) -> Res<PathBuf> {
    let tmp = temp_folder(&std::env::temp_dir())?;
    let made = tmp.join("out.pdf");
    let r = cmd(magick_bin())
        .and_then(|mut c| run(c.args(imgs).arg("-auto-orient").arg(&made)))
        .and_then(|()| {
            let out = output_for(first, "", "pdf");
            // copy, not rename: the temp folder may be on another drive
            fs::copy(&made, &out).map_err(|e| e.to_string())?;
            Ok(out)
        });
    fs::remove_dir_all(&tmp).ok();
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires ImageMagick and FFmpeg"]
    fn images_to_pdf_keeps_odd_names() {
        let dir = temp_folder(&std::env::temp_dir()).unwrap();
        let plain = dir.join("a.png");
        run(crate::tools::ffmpeg()
            .unwrap()
            .args(["-f", "lavfi", "-i", "color=size=64x64", "-frames:v", "1"])
            .arg(&plain))
        .unwrap();
        let odd = dir.join("50%d [1] — ação.png");
        fs::rename(plain, &odd).unwrap();
        let out = images_to_pdf(std::slice::from_ref(&odd), &odd).unwrap();
        assert_eq!(out, odd.with_extension("pdf"));
        assert!(out.is_file());
        fs::remove_dir_all(dir).unwrap();
    }
}
