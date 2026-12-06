//! Opening a folder in the system's file manager: a folder itself, or the folder a file was saved
//! to with the file selected where the platform can (a toast's Show, the viewer design's feedback
//! section). The command is built apart from running it, so each platform's can be tested.

use std::ffi::OsString;
use std::path::Path;

/// The platforms whose file managers open differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Platform {
    Windows,
    MacOs,
    /// Linux and the other Unix-likes: `xdg-open`, which opens a folder but can't select a file.
    Other,
}

impl Platform {
    fn this() -> Platform {
        if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::MacOs
        } else {
            Platform::Other
        }
    }
}

/// A file manager command, before it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FolderCommand {
    program: &'static str,
    /// Its arguments. On Windows they're passed as written, unquoted by Rust: Explorer reads
    /// `/select,"path"` itself and doesn't take it quoted whole.
    args: Vec<OsString>,
}

/// The command that opens `dir`.
fn open_command(platform: Platform, dir: &Path) -> FolderCommand {
    let program = match platform {
        Platform::Windows => "explorer",
        Platform::MacOs => "open",
        Platform::Other => "xdg-open",
    };
    let arg = match platform {
        Platform::Windows => quoted(dir),
        Platform::MacOs | Platform::Other => dir.as_os_str().to_owned(),
    };
    FolderCommand {
        program,
        args: vec![arg],
    }
}

/// The command that opens the folder holding `file`, with `file` selected where it can.
fn show_command(platform: Platform, file: &Path) -> FolderCommand {
    match platform {
        Platform::Windows => {
            let mut arg = OsString::from("/select,");
            arg.push(quoted(file));
            FolderCommand {
                program: "explorer",
                args: vec![arg],
            }
        }
        Platform::MacOs => FolderCommand {
            program: "open",
            args: vec!["-R".into(), file.as_os_str().to_owned()],
        },
        Platform::Other => {
            let dir = file.parent().unwrap_or(Path::new("."));
            open_command(platform, dir)
        }
    }
}

/// `path` in double quotes, for Explorer's own reading of its command line.
fn quoted(path: &Path) -> OsString {
    let mut arg = OsString::from("\"");
    arg.push(path.as_os_str());
    arg.push("\"");
    arg
}

impl FolderCommand {
    fn spawn(&self) -> std::io::Result<()> {
        let mut command = std::process::Command::new(self.program);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            for arg in &self.args {
                command.raw_arg(arg);
            }
        }
        #[cfg(not(windows))]
        command.args(&self.args);
        // Explorer exits with 1 even when it opened the folder, so only starting it counts.
        command.spawn().map(drop)
    }
}

/// Opens `dir` in the system's file manager.
pub fn open_folder(dir: &Path) -> Result<(), String> {
    open_command(Platform::this(), dir)
        .spawn()
        .map_err(|e| format!("Couldn't open {}: {e}", dir.display()))
}

/// Opens the folder holding `file`, with `file` selected where the platform can.
pub fn show_file(file: &Path) -> Result<(), String> {
    show_command(Platform::this(), file)
        .spawn()
        .map_err(|e| format!("Couldn't show {}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(command: &FolderCommand) -> Vec<&str> {
        command.args.iter().map(|a| a.to_str().unwrap()).collect()
    }

    #[test]
    fn show_selects_the_file_on_windows_and_macos() {
        let file = Path::new("C:/maps/my map.png");
        let windows = show_command(Platform::Windows, file);
        assert_eq!(windows.program, "explorer");
        assert_eq!(args(&windows), ["/select,\"C:/maps/my map.png\""]);
        let mac = show_command(Platform::MacOs, file);
        assert_eq!(mac.program, "open");
        assert_eq!(args(&mac), ["-R", "C:/maps/my map.png"]);
    }

    #[test]
    fn show_opens_the_folder_elsewhere() {
        let other = show_command(Platform::Other, Path::new("/home/me/maps/map.png"));
        assert_eq!(other.program, "xdg-open");
        assert_eq!(args(&other), ["/home/me/maps"]);
    }

    #[test]
    fn open_quotes_the_folder_only_for_explorer() {
        let dir = Path::new("/a b");
        assert_eq!(args(&open_command(Platform::Windows, dir)), ["\"/a b\""]);
        assert_eq!(args(&open_command(Platform::MacOs, dir)), ["/a b"]);
        assert_eq!(args(&open_command(Platform::Other, dir)), ["/a b"]);
    }
}
