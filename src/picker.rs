//! The system's "open file" window and the user's Videos folder.
//! Windows only; elsewhere files are still dragged into the terminal.

use std::path::PathBuf;

/// (label, patterns) shown in the file window.
pub type Kind = (&'static str, &'static str);

pub const VIDEO: Kind = (
    "Videos",
    "*.mp4;*.mkv;*.webm;*.mov;*.avi;*.gif;*.wmv;*.flv;*.m4v;*.mpg;*.mpeg;*.ts;*.mts;*.m2ts;*.3gp",
);
pub const AUDIO: Kind = (
    "Audio",
    "*.mp3;*.m4a;*.wav;*.flac;*.ogg;*.opus;*.aac;*.wma;*.aiff;*.amr",
);
pub const PDF: Kind = ("PDF", "*.pdf");
pub const IMAGE: Kind = (
    "Images",
    "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif;*.tif;*.tiff;*.heic",
);
pub const OFFICE: Kind = (
    "Documents",
    "*.doc;*.docx;*.odt;*.rtf;*.ppt;*.pptx;*.odp;*.xls;*.xlsx;*.ods;*.csv",
);

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::{c_void, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::ptr::{null, null_mut};

    /// OPENFILENAMEW from commdlg.h
    #[repr(C)]
    struct OpenFileName {
        size: u32,
        owner: *mut c_void,
        instance: *mut c_void,
        filter: *const u16,
        custom_filter: *mut u16,
        max_custom_filter: u32,
        filter_index: u32,
        file: *mut u16,
        max_file: u32,
        file_title: *mut u16,
        max_file_title: u32,
        initial_dir: *const u16,
        title: *const u16,
        flags: u32,
        file_offset: u16,
        file_extension: u16,
        def_ext: *const u16,
        cust_data: isize,
        hook: *mut c_void,
        template_name: *const u16,
        reserved: *mut c_void,
        reserved2: u32,
        flags_ex: u32,
    }

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(o: *mut OpenFileName) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleWindow() -> *mut c_void;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetKnownFolderPath(
            id: *const Guid,
            flags: u32,
            token: *mut c_void,
            path: *mut *mut u16,
        ) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, model: u32) -> i32;
        fn CoTaskMemFree(p: *mut c_void);
    }

    pub fn pick((label, patterns): Kind) -> Option<PathBuf> {
        const HIDE_READONLY: u32 = 0x4;
        const NO_CHANGE_DIR: u32 = 0x8;
        const PATH_MUST_EXIST: u32 = 0x800;
        const FILE_MUST_EXIST: u32 = 0x1000;
        const EXPLORER: u32 = 0x80000;
        const APARTMENT_THREADED: u32 = 0x2;

        let filter: Vec<u16> = format!("{label}\0{patterns}\0All files\0*.*\0\0")
            .encode_utf16()
            .collect();
        let dir: Vec<u16> = videos_dir().as_os_str().encode_wide().chain([0]).collect();
        let mut file = vec![0u16; 32768]; // the longest path Windows allows
        let mut o = OpenFileName {
            size: std::mem::size_of::<OpenFileName>() as u32,
            owner: null_mut(),
            instance: null_mut(),
            filter: filter.as_ptr(),
            custom_filter: null_mut(),
            max_custom_filter: 0,
            filter_index: 1,
            file: file.as_mut_ptr(),
            max_file: file.len() as u32,
            file_title: null_mut(),
            max_file_title: 0,
            initial_dir: dir.as_ptr(),
            title: null(),
            flags: EXPLORER | FILE_MUST_EXIST | PATH_MUST_EXIST | HIDE_READONLY | NO_CHANGE_DIR,
            file_offset: 0,
            file_extension: 0,
            def_ext: null(),
            cust_data: 0,
            hook: null_mut(),
            template_name: null(),
            reserved: null_mut(),
            reserved2: 0,
            flags_ex: 0,
        };
        // SAFETY: every pointer above is null or outlives the call, and `file` is `max_file` long
        let ok = unsafe {
            CoInitializeEx(null_mut(), APARTMENT_THREADED); // needed by some Explorer extensions
            o.owner = GetConsoleWindow(); // keeps the window in front of the terminal
            GetOpenFileNameW(&mut o)
        };
        let len = file.iter().position(|&c| c == 0)?;
        (ok != 0 && len > 0).then(|| OsString::from_wide(&file[..len]).into())
    }

    /// Asks Windows, because the Videos folder can be moved to another drive.
    pub fn known_videos_dir() -> Option<PathBuf> {
        const VIDEOS: Guid = Guid(
            0x18989B1D,
            0x99B5,
            0x455B,
            [0x84, 0x1C, 0xAB, 0x7C, 0x74, 0xE4, 0xDD, 0xFC],
        );
        let mut p = null_mut();
        // SAFETY: on success `p` is a null-terminated string that we must free
        unsafe {
            let ok = SHGetKnownFolderPath(&VIDEOS, 0, null_mut(), &mut p) == 0;
            let dir = (ok && !p.is_null()).then(|| {
                let len = (0..).take_while(|&i| *p.add(i) != 0).count();
                OsString::from_wide(std::slice::from_raw_parts(p, len)).into()
            });
            CoTaskMemFree(p.cast());
            dir
        }
    }
}

/// Opens the file window. `None` if the user cancels or there is no such window here.
#[cfg(windows)]
pub fn pick(kind: Kind) -> Option<PathBuf> {
    win::pick(kind)
}
#[cfg(not(windows))]
pub fn pick(_: Kind) -> Option<PathBuf> {
    None
}

pub fn videos_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(dir) = win::known_videos_dir() {
        return dir;
    }
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or(".".into());
    PathBuf::from(home).join(if cfg!(target_os = "macos") {
        "Movies"
    } else {
        "Videos"
    })
}
