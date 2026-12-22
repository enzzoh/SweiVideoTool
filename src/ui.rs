use crate::picker::{self, Kind};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const GREEN: &str = "\x1b[92m";
pub const RED: &str = "\x1b[91m";
pub const CYAN: &str = "\x1b[96m";
pub const DIM: &str = "\x1b[90m";
pub const RESET: &str = "\x1b[0m";

/// Enables ANSI colors and UTF-8 in the Windows console.
#[cfg(windows)]
pub fn enable_ansi() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(n: u32) -> *mut core::ffi::c_void;
        fn GetConsoleMode(h: *mut core::ffi::c_void, m: *mut u32) -> i32;
        fn SetConsoleMode(h: *mut core::ffi::c_void, m: u32) -> i32;
        fn SetConsoleOutputCP(cp: u32) -> i32;
        fn SetConsoleCP(cp: u32) -> i32;
    }
    unsafe {
        const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
        const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x4;
        const UTF8: u32 = 65001;
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut m = 0;
        if GetConsoleMode(h, &mut m) != 0 {
            SetConsoleMode(h, m | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
        }
        SetConsoleOutputCP(UTF8);
        SetConsoleCP(UTF8);
    }
}
#[cfg(not(windows))]
pub fn enable_ansi() {}

pub fn header(title: &str) {
    print!("\x1b[2J\x1b[H");
    println!("{GREEN}╔══════════════════════════════════════╗");
    println!("║        S W E I  V I D E O  T O O L   ║");
    println!("╚══════════════════════════════════════╝{RESET}");
    println!("{CYAN}  :: {title}{RESET}\n");
}

pub fn ask(prompt: &str) -> String {
    print!("{GREEN}SweiVideoTool{RESET} {DIM}({prompt}){RESET} {GREEN}>{RESET} ");
    io::stdout().flush().ok();
    let mut s = String::new();
    match io::stdin().read_line(&mut s) {
        // a broken character in a dragged name must not close the app
        Err(e) if e.kind() == io::ErrorKind::InvalidData => {
            println!("{RED}couldn't read that text{RESET}");
            String::new()
        }
        Ok(0) | Err(_) => std::process::exit(0),
        _ => s.trim().to_string(),
    }
}

/// Shows a numbered menu. Returns the chosen index, or `None` if the user types 0.
pub fn menu(title: &str, items: &[&str], zero: &str) -> Option<usize> {
    header(title);
    options(items, zero)
}

pub fn options(items: &[&str], zero: &str) -> Option<usize> {
    loop {
        for (i, it) in items.iter().enumerate() {
            println!("  {GREEN}{}{RESET} - {it}", i + 1);
        }
        println!("  {RED}0{RESET} - {zero}\n");
        match ask("option").parse::<usize>() {
            Ok(0) => return None,
            Ok(n) if n <= items.len() => return Some(n - 1),
            _ => println!("{RED}invalid option{RESET}\n"),
        }
    }
}

/// Cleans up a path dragged into the terminal:
/// quotes, PowerShell's `& 'it''s.mp4'` and the bash/macOS `video\ \(1\).mp4` escapes.
pub fn clean_path(raw: &str) -> PathBuf {
    let s = raw.trim();
    let s = s.strip_prefix("& ").unwrap_or(s).trim();
    let path = if let Some(inner) = s.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')) {
        // PowerShell escapes a ' inside '...' by doubling it
        inner.replace("''", "'")
    } else if let Some(inner) = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        inner.to_string()
    } else if cfg!(windows) {
        // backslash is the path separator on Windows, never an escape
        s.to_string()
    } else {
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            out.push(if c == '\\' {
                chars.next().unwrap_or(c)
            } else {
                c
            });
        }
        out
    };
    PathBuf::from(path)
}

/// Makes a real file name comparable with what the terminal typed for it.
/// On drag/paste, Windows consoles swap "—" for "-", curly quotes for straight ones and
/// no-break spaces for normal ones; emoji and invisible characters may get lost.
fn fold_name(name: &str) -> String {
    name.chars()
        .filter_map(|c| match c {
            '\u{2010}'..='\u{2015}' => Some('-'),
            '\u{2018}' | '\u{2019}' => Some('\''),
            '\u{201C}'..='\u{201E}' => Some('"'),
            '?' => None, // stands for a lost character; not allowed in Windows names
            c if c.is_whitespace() => Some(' '),
            c if c.is_ascii() || c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

/// Finds the path on disk even if the terminal changed special characters in it.
/// Gives up when more than one name matches, so it never picks the wrong file.
fn find_path(p: &Path) -> Option<PathBuf> {
    if p.exists() {
        return Some(p.to_path_buf());
    }
    let wanted = fold_name(&p.file_name()?.to_string_lossy());
    let parent = match p.parent()? {
        d if d.as_os_str().is_empty() => Path::new("."),
        d => d,
    };
    let mut matches = std::fs::read_dir(find_path(parent)?)
        .ok()?
        .flatten()
        .filter(|e| fold_name(&e.file_name().to_string_lossy()) == wanted);
    let found = matches.next()?.path();
    matches.next().is_none().then_some(found)
}

/// Opens the file window right away; if the user closes it, falls back to typing or dragging.
pub fn ask_file(kind: Kind) -> Option<PathBuf> {
    let prompt = if cfg!(windows) {
        "press enter to choose a file, or drag it here, or 0 to go back"
    } else {
        "drag the file here, or 0 to go back"
    };
    let mut raw = String::new();
    loop {
        if raw == "0" {
            return None;
        }
        let picked = if raw.is_empty() {
            picker::pick(kind)
        } else {
            let p = clean_path(&raw);
            let found = find_path(&p).filter(|f| f.is_file());
            if found.is_none() {
                println!("{RED}file not found: {}{RESET}", p.display());
            }
            found
        };
        if let Some(p) = picked {
            println!("{DIM}{}{RESET}", p.display());
            return Some(std::path::absolute(&p).unwrap_or(p));
        }
        raw = ask(prompt);
    }
}

/// Asks for a target size in MB ("8", "8mb", "7,5" all work). `None` means go back (0).
pub fn ask_mb() -> Option<f64> {
    loop {
        match parse_mb(&ask("target size in MB (e.g. 8, 10, 25), or 0 to go back")) {
            Some(0.0) => return None,
            Some(n) if n >= 1.0 => return Some(n),
            _ => println!("{RED}type a number of MB (minimum 1){RESET}"),
        }
    }
}

fn parse_mb(s: &str) -> Option<f64> {
    let s = s.trim().to_lowercase().replace(',', ".");
    s.strip_suffix("mb")
        .unwrap_or(&s)
        .trim()
        .parse()
        .ok()
        .filter(|n: &f64| n.is_finite())
}

#[cfg(test)]
mod tests {
    use super::{clean_path, find_path, parse_mb};

    #[test]
    fn parse_mb_accepts_common_spellings() {
        assert_eq!(parse_mb("8"), Some(8.0));
        assert_eq!(parse_mb(" 8MB "), Some(8.0));
        assert_eq!(parse_mb("7,5 mb"), Some(7.5));
        assert_eq!(parse_mb("abc"), None);
        assert_eq!(parse_mb("8mbmb"), None);
        assert_eq!(parse_mb("NaN"), None);
        assert_eq!(parse_mb("inf"), None);
    }
    use std::path::PathBuf;

    #[test]
    fn clean_path_strips_quotes_and_powershell_prefix() {
        assert_eq!(clean_path(r#"  "a b.mp4"  "#), PathBuf::from("a b.mp4"));
        assert_eq!(clean_path("& 'a b.mp4'"), PathBuf::from("a b.mp4"));
        assert_eq!(clean_path("& 'C:/it''s.mp4'"), PathBuf::from("C:/it's.mp4"));
        if !cfg!(windows) {
            assert_eq!(clean_path(r"a\ b.mp4"), PathBuf::from("a b.mp4"));
            assert_eq!(
                clean_path(r"/v/video\ \(1\).mp4"),
                PathBuf::from("/v/video (1).mp4")
            );
            assert_eq!(clean_path(r"/v/it\'s.mp4"), PathBuf::from("/v/it's.mp4"));
        }
    }

    #[test]
    fn find_path_survives_characters_changed_by_the_terminal() {
        let dir = crate::tools::temp_folder(&std::env::temp_dir()).unwrap();
        let sub = dir.join("Vídeos — 2026");
        std::fs::create_dir(&sub).unwrap();
        let real = sub.join("Entrar · Sanbig — Mozilla\u{a0}Firefox 🔥\u{200b}.mp4");
        std::fs::write(&real, "").unwrap();
        let typed = dir.join("Vídeos - 2026/Entrar · Sanbig - Mozilla Firefox ??.mp4");
        assert_eq!(find_path(&typed), Some(real.clone()));
        assert_eq!(find_path(&real), Some(real));
        assert_eq!(find_path(&sub.join("other.mp4")), None);
        // two candidates: refuse to guess
        std::fs::write(sub.join("a – b.mp4"), "").unwrap();
        std::fs::write(sub.join("a — b.mp4"), "").unwrap();
        assert_eq!(find_path(&sub.join("a - b.mp4")), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
