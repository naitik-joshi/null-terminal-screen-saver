mod app;
mod audio;
// The tribute scenes in docs/plan-v7.md are the first to need all of it.
#[allow(dead_code)]
mod canvas;
mod config;
mod cycle;
mod identity;
mod information;
#[cfg(test)]
mod lab;
mod metrics;
mod scene;
mod settings;
mod terminal;
mod theme;

use std::{
    io::{self, IsTerminal},
    process::ExitCode,
};

use clap::Parser;
use config::{Cli, Launch, Store};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let (store, saved) = Store::load();
    let config = cli.apply(saved.clone());
    if matches!(cli.command, Some(Launch::Doctor)) {
        println!("NULL {}", env!("CARGO_PKG_VERSION"));
        println!(
            "Platform  {} / {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        println!(
            "Terminal  {:?} colour, synchronized updates {}",
            theme::ColorMode::detect(config.ascii),
            terminal::sync_supported()
        );
        if let Ok((cols, rows)) = crossterm::terminal::size() {
            println!("Viewport  {cols} x {rows}");
        }
        if let Some(path) = &store.path {
            println!("Config    {}", path.display());
        }
        if let Some(warning) = &store.warning {
            println!("          {warning}");
        }
        audio::doctor(&config);
        return ExitCode::SUCCESS;
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        eprintln!("null: open an interactive terminal to launch an animation");
        return ExitCode::FAILURE;
    }

    match terminal::run_safely(|| app::run(&cli, store, saved)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("null: {error}");
            ExitCode::FAILURE
        }
    }
}
