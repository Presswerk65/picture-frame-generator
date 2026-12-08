mod design;
mod export;
mod extrude;
mod gui;
mod mesh;
mod params;
mod slicer;
mod theme;
mod widgets;
mod texture;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// Picture frame generator: creates 3D-printable picture frames as STL files
/// that assemble without tools or glue.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Start the graphical user interface (default)
    Gui,
    /// Generate STL files without the user interface
    Export {
        /// Configuration as JSON (see `default-config`); defaults if omitted
        #[arg(short, long)]
        config: Option<PathBuf>,
        /// Output directory
        #[arg(short, long, default_value = "picture_frame_stl")]
        output: PathBuf,
        /// Picture width in mm (overrides the configuration)
        #[arg(long)]
        width: Option<f64>,
        /// Picture height in mm (overrides the configuration)
        #[arg(long)]
        height: Option<f64>,
        /// Language of the messages and instructions (overrides the configuration)
        #[arg(short, long, value_enum)]
        language: Option<params::Language>,
    },
    /// Print the default configuration as JSON
    DefaultConfig,
}

fn main() {
    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Gui) {
        Command::Gui => {
            if let Err(e) = gui::run() {
                eprintln!("Failed to start the user interface: {e}");
                std::process::exit(1);
            }
        }
        Command::DefaultConfig => {
            println!(
                "{}",
                serde_json::to_string_pretty(&params::Params::default()).unwrap()
            );
        }
        Command::Export {
            config,
            output,
            width,
            height,
            language,
        } => {
            let mut p = match config {
                Some(f) => {
                    let txt = std::fs::read_to_string(&f).unwrap_or_else(|e| {
                        eprintln!("Cannot read {}: {e}", f.display());
                        std::process::exit(1)
                    });
                    serde_json::from_str(&txt).unwrap_or_else(|e| {
                        eprintln!("Invalid configuration: {e}");
                        std::process::exit(1)
                    })
                }
                None => params::Params::default(),
            };
            if let Some(w) = width {
                p.picture_width = w;
            }
            if let Some(h) = height {
                p.picture_height = h;
            }
            if let Some(l) = language {
                p.language = l;
            }
            match design::generate(&p) {
                Ok(d) => {
                    for w in &d.warnings {
                        eprintln!("Warning: {w}");
                    }
                    for i in &d.info {
                        println!("{i}");
                    }
                    match export::export(&d, &p, &output) {
                        Ok(files) => {
                            for f in files {
                                println!("written: {}", f.display());
                            }
                        }
                        Err(e) => {
                            eprintln!("Export failed: {e}");
                            std::process::exit(1);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            }
        }
    }
}
