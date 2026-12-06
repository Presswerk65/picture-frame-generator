//! Finding installed slicers and opening the exported STL files in one.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A slicer that can be started with STL files as arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct Slicer {
    pub name: String,
    /// program and leading arguments; the files are appended
    pub command: Vec<String>,
}

impl Slicer {
    /// A slicer chosen by the user (path of the program).
    pub fn custom(path: &Path) -> Slicer {
        let name = path
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let p = path.to_string_lossy().into_owned();
        let command = if cfg!(target_os = "macos") && p.ends_with(".app") {
            vec!["open".into(), "-a".into(), p]
        } else {
            vec![p]
        };
        Slicer { name, command }
    }

    /// Start the slicer with the given files (does not wait for it).
    pub fn open(&self, files: &[PathBuf]) -> std::io::Result<()> {
        let mut cmd = Command::new(&self.command[0]);
        cmd.args(&self.command[1..]).args(file_args(self, files));
        let mut child = cmd.spawn()?;
        // reap the process when it ends
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

/// (display name, program names in PATH, Flatpak id, Windows path below
/// Program Files, macOS app name)
const KNOWN: &[(&str, &[&str], &str, &str, &str)] = &[
    (
        "PrusaSlicer",
        &["prusa-slicer", "PrusaSlicer"],
        "com.prusa3d.PrusaSlicer",
        r"Prusa3D\PrusaSlicer\prusa-slicer.exe",
        "PrusaSlicer",
    ),
    (
        "OrcaSlicer",
        &["orca-slicer", "OrcaSlicer", "orcaslicer"],
        "io.github.softfever.OrcaSlicer",
        r"OrcaSlicer\orca-slicer.exe",
        "OrcaSlicer",
    ),
    (
        "Bambu Studio",
        &["bambu-studio", "BambuStudio"],
        "com.bambulab.BambuStudio",
        r"Bambu Studio\bambu-studio.exe",
        "BambuStudio",
    ),
    (
        "UltiMaker Cura",
        &["cura", "UltiMaker-Cura", "ultimaker-cura"],
        "com.ultimaker.cura",
        "",
        "UltiMaker Cura",
    ),
    (
        "SuperSlicer",
        &["superslicer", "SuperSlicer"],
        "com.github.supermerill.SuperSlicer",
        r"SuperSlicer\superslicer.exe",
        "SuperSlicer",
    ),
];

fn in_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

fn flatpak_installed(id: &str) -> bool {
    let mut dirs = vec![PathBuf::from("/var/lib/flatpak/app")];
    if let Some(h) = std::env::home_dir() {
        dirs.push(h.join(".local/share/flatpak/app"));
    }
    dirs.iter().any(|d| d.join(id).join("current").exists())
}

/// Cura installs into a versioned folder ("UltiMaker Cura 5.8.1").
fn windows_cura(pf: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(pf)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            n.starts_with("ultimaker cura")
        })
        .map(|p| p.join("UltiMaker-Cura.exe"))
        .filter(|p| p.is_file())
        .collect();
    found.sort();
    found.pop()
}

/// All slicers found on this computer.
pub fn detect() -> Vec<Slicer> {
    let mut out = Vec::new();
    for &(name, bins, flatpak, win, mac) in KNOWN {
        let command: Option<Vec<String>> = if cfg!(target_os = "windows") {
            ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
                .iter()
                .filter_map(std::env::var_os)
                .map(PathBuf::from)
                .find_map(|pf| {
                    if win.is_empty() {
                        windows_cura(&pf)
                    } else {
                        Some(pf.join(win)).filter(|p| p.is_file())
                    }
                })
                .or_else(|| bins.iter().find_map(|b| in_path(&format!("{b}.exe"))))
                .map(|p| vec![p.to_string_lossy().into_owned()])
        } else if cfg!(target_os = "macos") {
            let mut apps = vec![PathBuf::from("/Applications")];
            if let Some(h) = std::env::home_dir() {
                apps.push(h.join("Applications"));
            }
            apps.iter()
                .map(|d| d.join(format!("{mac}.app")))
                .find(|p| p.exists())
                .map(|p| vec!["open".into(), "-a".into(), p.to_string_lossy().into_owned()])
        } else {
            bins.iter()
                .find_map(|b| in_path(b))
                .map(|p| vec![p.to_string_lossy().into_owned()])
                .or_else(|| {
                    flatpak_installed(flatpak).then(|| {
                        // file forwarding gives the sandboxed app access to the files
                        ["flatpak", "run", "--file-forwarding", flatpak, "@@"]
                            .iter()
                            .map(|s| s.to_string())
                            .collect()
                    })
                })
        };
        if let Some(command) = command {
            out.push(Slicer { name: name.into(), command });
        }
    }
    out
}

/// Arguments for the files: Flatpak file forwarding needs them enclosed in "@@".
fn file_args(slicer: &Slicer, files: &[PathBuf]) -> Vec<PathBuf> {
    let mut v = files.to_vec();
    if slicer.command.last().map(|s| s == "@@").unwrap_or(false) {
        v.push(PathBuf::from("@@"));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatpak_files_are_forwarded() {
        let s = Slicer {
            name: "x".into(),
            command: ["flatpak", "run", "--file-forwarding", "a.b.C", "@@"].map(String::from).to_vec(),
        };
        let f = vec![PathBuf::from("/tmp/a.stl")];
        assert_eq!(file_args(&s, &f), vec![PathBuf::from("/tmp/a.stl"), PathBuf::from("@@")]);
        let s = Slicer::custom(Path::new("/usr/bin/prusa-slicer"));
        assert_eq!(s.name, "prusa-slicer");
        assert_eq!(file_args(&s, &f), f);
    }

    #[test]
    fn detect_does_not_panic() {
        for s in detect() {
            assert!(!s.command.is_empty());
        }
    }
}
