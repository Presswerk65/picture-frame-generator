use crate::design::Design;
use crate::params::Params;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

/// Writes all STL files, the instructions and the configuration.
pub fn export(d: &Design, p: &Params, dir: &Path) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(dir)?;
    let mut files = Vec::new();
    for part in &d.parts {
        let path = dir.join(&part.file);
        let mut w = BufWriter::new(File::create(&path)?);
        part.mesh.write_stl(&part.name, &mut w)?;
        w.flush()?;
        files.push(path);
    }
    let path = dir.join("instructions.txt");
    fs::write(&path, &d.instructions)?;
    files.push(path);
    let path = dir.join("config.json");
    fs::write(&path, serde_json::to_string_pretty(p).map_err(io::Error::other)?)?;
    files.push(path);
    Ok(files)
}
