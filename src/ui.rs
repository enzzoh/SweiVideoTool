use std::io::{self, Write};
use std::path::PathBuf;

pub const GREEN: &str = "\x1b[92m";
pub const RED: &str = "\x1b[91m";
pub const CYAN: &str = "\x1b[96m";
pub const DIM: &str = "\x1b[90m";
pub const RESET: &str = "\x1b[0m";

/// Liga cores ANSI e UTF-8 no console do Windows.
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

/// Mostra um menu numerado. Devolve o índice escolhido, ou `None` se digitar 0.
pub fn menu(title: &str, items: &[&str], zero: &str) -> Option<usize> {
    header(title);
    loop {
        for (i, it) in items.iter().enumerate() {
            println!("  {GREEN}{}{RESET} - {it}", i + 1);
        }
        println!("  {RED}0{RESET} - {zero}\n");
        match ask("opção").parse::<usize>() {
            Ok(0) => return None,
            Ok(n) if n <= items.len() => return Some(n - 1),
            _ => println!("{RED}opção inválida{RESET}\n"),
        }
    }
}

/// Normaliza um caminho arrastado pro terminal (aspas, `& '...'` do PowerShell, `\\ ` do bash).
pub fn clean_path(raw: &str) -> PathBuf {
    let mut s = raw.trim();
    // PowerShell cola arquivos arrastados como: & 'C:\...'
    s = s.strip_prefix("& ").unwrap_or(s).trim();
    let s = s.trim_matches(|c| c == '"' || c == '\'');
    let s = if cfg!(windows) {
        s.to_string()
    } else {
        s.replace("\\ ", " ")
    };
    PathBuf::from(s)
}

pub fn ask_file() -> Option<PathBuf> {
    loop {
        let raw = ask("arraste o arquivo pra cá, ou 0 pra voltar");
        if raw == "0" {
            return None;
        }
        let p = clean_path(&raw);
        match p.canonicalize() {
            // canonicalize no Windows devolve \\?\, que alguns programas não aceitam
            Ok(abs) if abs.is_file() => {
                return Some(if cfg!(windows) {
                    std::path::absolute(&p).unwrap_or(p)
                } else {
                    abs
                })
            }
            _ => println!("{RED}arquivo não encontrado: {}{RESET}", p.display()),
        }
    }
}

pub fn ask_mb() -> f64 {
    loop {
        match ask("quantos MB?").replace(',', ".").parse::<f64>() {
            Ok(n) if n.is_finite() && n >= 1.0 => return n,
            _ => println!("{RED}digita um número (mínimo 1){RESET}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::clean_path;
    use std::path::PathBuf;

    #[test]
    fn clean_path_strips_quotes_and_powershell_prefix() {
        assert_eq!(clean_path(r#"  "a b.mp4"  "#), PathBuf::from("a b.mp4"));
        assert_eq!(clean_path("& 'a b.mp4'"), PathBuf::from("a b.mp4"));
        if !cfg!(windows) {
            assert_eq!(clean_path(r"a\ b.mp4"), PathBuf::from("a b.mp4"));
        }
    }
}
