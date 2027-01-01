mod bot;
mod commands;
mod config;
mod logging;
mod text;
mod voice;

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::{ExitCode, Stdio},
    time::Duration,
};

use anyhow::{Context, bail};

use crate::config::Config;

const USAGE: &str = "usage: cratedeck [--config <file>] | --version";

#[tokio::main]
async fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    let path = match (arguments.next(), arguments.next(), arguments.next()) {
        (None, ..) => PathBuf::from("config.toml"),
        (Some(flag), Some(path), None) if flag == *"--config" => PathBuf::from(path),
        (Some(flag), None, _) if flag == *"--version" => {
            println!("cratedeck {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    logging::start();
    match run(&path).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run(path: &Path) -> anyhow::Result<()> {
    let config = Config::load(path)?;
    let credentials = std::env::var_os("CREDENTIALS_DIRECTORY").map(PathBuf::from);
    let token = config::token(&config, credentials.as_deref())?;

    tracing::info!("yt-dlp {}", version(&config.ytdlp_path, "--version").await?);
    tracing::info!("{}", version(&config.ffmpeg_path, "-version").await?);
    let deno = config.deno_path.clone().unwrap_or_else(|| "deno".into());
    match version(&deno, "--version").await {
        Ok(deno) => tracing::info!("{deno}"),
        Err(error) => tracing::warn!("YouTube will not work without Deno: {error:#}"),
    }

    bot::run(config, token).await
}

/// The first line a program prints about itself.
async fn version(program: &Path, flag: &str) -> anyhow::Result<String> {
    let mut command = tokio::process::Command::new(program);
    command
        .arg(OsString::from(flag))
        .stdin(Stdio::null())
        .kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(30), command.output())
        .await
        .with_context(|| format!("{} did not answer", program.display()))?
        .with_context(|| format!("cannot run {}", program.display()))?;
    if !output.status.success() {
        bail!("{} {flag} failed: {}", program.display(), output.status);
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text.lines().next().unwrap_or_default().to_owned())
}
