mod composite;
mod export;
mod film;
mod local;
mod lockdown;
mod score;
mod server;
mod ssh;
mod web;

use anyhow::{Context, Result, bail, ensure};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mut start = 0.;
    let mut repeat = false;
    let mut still = None;
    let mut listen = None;
    let mut cert = None;
    let mut key = None;
    let mut until = None;
    let mut state = PathBuf::from("state");
    let mut budget = 700_000_000;
    let mut curl_only = false;
    let mut hint = false;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .with_context(|| format!("missing value for {arg}"))
        };
        match arg.as_str() {
            "--help" | "-h" => {
                println!(
                    "nenga [--start SEC] [--loop] | --frame SEC | export | --html
nenga serve -until RFC3339 (-key PATH | -http-hint) [-listen 127.0.0.1:2222|systemd]
            [-cert PATH] [-curl-only] [-state DIR] [-budget BYTES]"
                );
                return Ok(());
            }
            "--start" => start = value()?.parse::<f64>()?,
            "--loop" => repeat = true,
            "--frame" => still = Some(value()?.parse::<f64>()?),
            "export" => {
                ensure!(args.next().is_none(), "run export from project root");
                ensure!(
                    Path::new("assets/score.json").is_file(),
                    "run export from project root"
                );
                return export::export(Path::new("."));
            }
            "--html" | "-html" => {
                film::Film::load()?;
                print!("{}", export::page());
                return Ok(());
            }
            "serve" => {
                listen.get_or_insert_with(|| "127.0.0.1:2222".to_owned());
            }
            "-listen" | "--listen" => listen = Some(value()?),
            "-state" | "--state" => state = value()?.into(),
            "-cert" | "--cert" => cert = Some(PathBuf::from(value()?)),
            "-key" | "--key" => key = Some(PathBuf::from(value()?)),
            "-budget" | "--budget" => budget = value()?.parse()?,
            "-until" | "--until" => until = Some(chrono::DateTime::parse_from_rfc3339(&value()?)?),
            "-http-hint" => hint = true,
            "-curl-only" | "--curl-only" => curl_only = true,
            _ => bail!("unknown argument: {arg}"),
        }
    }
    let film = film::Film::load()?;
    if let Some(listen) = listen {
        ensure!(
            still.is_none() && !repeat && start == 0.,
            "invalid service arguments"
        );
        ensure!(!curl_only || cert.is_some(), "curl requires TLS");
        ensure!(
            hint == key.is_none() && !(hint && cert.is_some()),
            "specify a key or -http-hint, exclusively"
        );
        let opts = server::Options {
            listen,
            state,
            key,
            cert,
            budget,
            until: until.context("missing -until")?,
            curl_only,
        };
        return tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(server::run(opts, Arc::new(film)));
    }
    ensure!(
        cert.is_none() && key.is_none() && until.is_none() && !curl_only && !hint,
        "use nenga serve"
    );
    ensure!(
        start.is_finite() && still.is_none_or(f64::is_finite),
        "invalid time"
    );
    if let Some(sec) = still {
        println!("{}", local::still(&film, sec));
        return Ok(());
    }
    local::play(&film, start, repeat)
}
