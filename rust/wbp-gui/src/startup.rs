//! "Open the pup when Windows starts" (Java `WinStartup`): a small script in the Windows Startup folder that opens
//! the pup with no console window when you sign in. Its own name, so the Java pup's switch stays its own.

use std::path::PathBuf;

const NAME: &str = "Rust Puppy.vbs";
/// The name it had before the pup was called Rust Puppy (moved to the new name when it's on).
const OLD_NAME: &str = "White Bag Puppy (Rust).vbs";

/// The Startup folder (%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup).
fn folder() -> Option<PathBuf> {
    let app_data = std::env::var_os("APPDATA").filter(|a| !a.is_empty())?;
    Some(
        PathBuf::from(app_data)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Startup"),
    )
}

pub fn supported() -> bool {
    cfg!(windows) && folder().is_some() && std::env::current_exe().is_ok()
}

pub fn is_on() -> bool {
    folder().is_some_and(|f| f.join(NAME).is_file())
}

/// The script: open the pup from its own folder, with no window.
fn script() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.display().to_string().replace('"', "\"\"");
    let run = exe.display().to_string().replace('"', "\"\"");
    Some(format!(
        "' Opens Rust Puppy when Windows starts. Turn it off in the pup (Settings), or delete this file.\r\n\
         Set sh = CreateObject(\"WScript.Shell\")\r\n\
         sh.CurrentDirectory = \"{dir}\"\r\n\
         sh.Run \"\"\"{run}\"\" --startup\", 0, False\r\n"
    ))
}

/// Turns it on or off; an error to show, or None when it worked.
pub fn set(on: bool) -> Option<String> {
    let Some(dir) = folder() else {
        return Some("I can't find the Windows Startup folder.".into());
    };
    let file = dir.join(NAME);
    if !on {
        return std::fs::remove_file(&file)
            .err()
            .filter(|e| e.kind() != std::io::ErrorKind::NotFound)
            .map(|e| e.to_string());
    }
    if std::fs::create_dir_all(&dir).is_err() {
        return Some("I can't make the Windows Startup folder.".into());
    }
    let Some(s) = script() else {
        return Some("I can't tell where the pup is.".into());
    };
    // UTF-16 with its byte-order mark, so folders with any letters in their names work
    let mut out = vec![0xFF, 0xFE];
    for u in s.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    std::fs::write(&file, out).err().map(|e| e.to_string())
}

/// At start-up: if it's on, point it at where the pup is now (in case its folder moved).
pub fn refresh() {
    if let Some(old) = folder().map(|f| f.join(OLD_NAME)).filter(|f| f.is_file()) {
        let _ = std::fs::remove_file(old);
        if supported() {
            let _ = set(true);
        }
    }
    if supported() && is_on() {
        let _ = set(true);
    }
}
