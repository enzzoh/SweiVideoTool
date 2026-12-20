use std::io::{self, Write};
use std::path::PathBuf;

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

pub fn ask_file() -> Option<PathBuf> {
    loop {
        let raw = ask("drag the file here, or 0 to go back");
        if raw == "0" {
            return None;
        }
        let p = clean_path(&raw);
        match p.canonicalize() {
            // canonicalize on Windows returns \\?\ paths, which some programs reject
            Ok(abs) if abs.is_file() => {
                return Some(if cfg!(windows) {
                    std::path::absolute(&p).unwrap_or(p)
                } else {
                    abs
                })
            }
            _ => println!("{RED}file not found: {}{RESET}", p.display()),
        }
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
    use super::{clean_path, parse_mb};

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
}
