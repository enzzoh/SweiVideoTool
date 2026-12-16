use std::io::{self, Write};
use std::path::PathBuf;

pub const G: &str = "\x1b[92m";
pub const R: &str = "\x1b[91m";
pub const C: &str = "\x1b[96m";
pub const D: &str = "\x1b[90m";
pub const X: &str = "\x1b[0m";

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
        let h = GetStdHandle(-11i32 as u32);
        let mut m = 0;
        if GetConsoleMode(h, &mut m) != 0 {
            SetConsoleMode(h, m | 4);
        }
        SetConsoleOutputCP(65001);
        SetConsoleCP(65001);
    }
}
#[cfg(not(windows))]
pub fn enable_ansi() {}

pub fn header(title: &str) {
    print!("\x1b[2J\x1b[H");
    println!("{G}╔══════════════════════════════════════╗");
    println!("║        S W E I  V I D E O  T O O L   ║");
    println!("╚══════════════════════════════════════╝{X}");
    println!("{C}  :: {title}{X}\n");
}

pub fn ask(prompt: &str) -> String {
    print!("{G}SweiVideoTool{X} {D}({prompt}){X} {G}>{X} ");
    io::stdout().flush().ok();
    let mut s = String::new();
    match io::stdin().read_line(&mut s) {
        Ok(0) | Err(_) => std::process::exit(0),
        _ => s.trim().to_string(),
    }
}

/// Mostra um menu. Devolve o indice escolhido, ou None se digitar 0.
pub fn menu(title: &str, items: &[&str], zero: &str) -> Option<usize> {
    header(title);
    loop {
        for (i, it) in items.iter().enumerate() {
            println!("  {G}{}{X} - {it}", i + 1);
        }
        println!("  {R}0{X} - {zero}\n");
        match ask("opção").parse::<usize>() {
            Ok(0) => return None,
            Ok(n) if n <= items.len() => return Some(n - 1),
            _ => println!("{R}opção inválida{X}\n"),
        }
    }
}

pub fn clean_path(raw: &str) -> PathBuf {
    let mut s = raw.trim();
    // PowerShell cola arquivos arrastados como: & 'C:\...'
    s = s.strip_prefix("& ").unwrap_or(s).trim();
    let s = s.trim_matches(|c| c == '"' || c == '\'');
    let s = if cfg!(windows) { s.to_string() } else { s.replace("\\ ", " ") };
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
                return Some(if cfg!(windows) { std::path::absolute(&p).unwrap_or(p) } else { abs })
            }
            _ => println!("{R}arquivo não encontrado: {}{X}", p.display()),
        }
    }
}
