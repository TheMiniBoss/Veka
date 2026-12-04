//! Serveur MCP de Veka, sur l'entrée et la sortie standard (un message JSON par ligne).
//!
//! `cargo run -q -p veka-mcp` ; voir `crates/veka-mcp/README.md` pour le brancher à Claude.

use std::io::{BufRead, Write};

fn main() {
    let mut config = veka_mcp::Config::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--root" => match args.next() {
                Some(r) => config.root = r.into(),
                None => {
                    eprintln!("veka-mcp : `--root` attend un dossier");
                    std::process::exit(2);
                }
            },
            "--help" | "-h" => {
                eprintln!(
                    "veka-mcp [--root DOSSIER]\n  --root : seul dossier où Claude peut modifier des .vk (défaut : le dossier courant)"
                );
                return;
            }
            other => {
                eprintln!("veka-mcp : option inconnue `{other}`");
                std::process::exit(2);
            }
        }
    }
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = veka_mcp::handle_line_with(&config, &line)
            && writeln!(out, "{reply}").and_then(|_| out.flush()).is_err()
        {
            break;
        }
    }
}
