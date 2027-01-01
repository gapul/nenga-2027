//! A single output-only SSH session. No shell, PTY or subprocess is created.
use crate::{
    film::{Film, PLAIN_CARD, SIZE_WARNING, bounds, closing},
    server::{Stats, Wire},
};
use anyhow::{Result, anyhow};
use russh::{
    Channel, ChannelId, ChannelWriteHalf, MethodKind, MethodSet, Pty, SshId,
    keys::PrivateKey,
    server::{self, Auth, ChannelOpenHandle, Handler, Msg, Session},
};
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{oneshot, watch},
    time::{Instant, sleep_until, timeout_at},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    Color,
    Ascii,
    Plain,
}

struct Player {
    output: ChannelWriteHalf<Msg>,
    mode: Mode,
    size: watch::Receiver<(u32, u32)>,
}

#[derive(Default)]
struct Admission {
    mode: Option<Mode>,
    output: Option<ChannelWriteHalf<Msg>>,
    size: Option<watch::Sender<(u32, u32)>>,
    start: Option<oneshot::Sender<Player>>,
    closed: Option<oneshot::Sender<()>>,
}

impl Handler for Admission {
    type Error = russh::Error;

    async fn auth_none(&mut self, user: &str) -> Result<Auth, Self::Error> {
        self.mode = match user {
            "sheep" | "sleep" | "2027" => Some(Mode::Color),
            "ascii" => Some(Mode::Ascii),
            "plain" => Some(Mode::Plain),
            _ => return Ok(Auth::reject()),
        };
        Ok(Auth::Accept)
    }

    async fn auth_publickey_offered(
        &mut self,
        _: &str,
        _: server::PublicKeyOffer<'_>,
    ) -> Result<Auth, Self::Error> {
        Ok(Auth::reject())
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        // Dropping other channel-open handles rejects forwarding, X11, etc.
        if self.mode.is_some() && self.start.is_some() && self.output.is_none() {
            let (input, output) = channel.split();
            drop(input);
            self.output = Some(output);
            reply.accept().await;
        }
        Ok(())
    }

    async fn pty_request(
        &mut self,
        id: ChannelId,
        term: &str,
        cols: u32,
        rows: u32,
        _: u32,
        _: u32,
        modes: &[(Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.size.is_some()
            || self.output.as_ref().map(|ch| ch.id()) != Some(id)
            || term.len() + 25 + modes.len() * 5 > 4096
        {
            return session.channel_failure(id);
        }
        if matches!(term, "dumb" | "unknown") {
            self.mode = Some(Mode::Plain);
        }
        self.size = Some(watch::channel(bounds(cols, rows)).0);
        session.channel_success(id)
    }

    async fn shell_request(
        &mut self,
        id: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let (Some(mode), Some(size), Some(output), Some(start)) =
            (self.mode, &self.size, self.output.take(), self.start.take())
        else {
            session.channel_failure(id)?;
            return session.close(id);
        };
        session.channel_success(id)?;
        start
            .send(Player {
                output,
                mode,
                size: size.subscribe(),
            })
            .map_err(|_| russh::Error::Disconnect)
    }

    async fn window_change_request(
        &mut self,
        id: ChannelId,
        cols: u32,
        rows: u32,
        _: u32,
        _: u32,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if let Some(size) = &self.size {
            size.send_replace(bounds(cols, rows));
            session.channel_success(id)
        } else {
            session.channel_failure(id)
        }
    }

    async fn channel_close(&mut self, _: ChannelId, _: &mut Session) -> Result<(), Self::Error> {
        if let Some(closed) = self.closed.take() {
            let _ = closed.send(());
        }
        Ok(())
    }

    async fn env_request(
        &mut self,
        id: ChannelId,
        _: &str,
        _: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_failure(id)
    }

    async fn x11_request(
        &mut self,
        id: ChannelId,
        _: bool,
        _: &str,
        _: &str,
        _: u32,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_failure(id)
    }

    async fn exec_request(
        &mut self,
        id: ChannelId,
        _: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.mode = None;
        session.channel_failure(id)?;
        session.close(id)
    }

    async fn subsystem_request(
        &mut self,
        id: ChannelId,
        _: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.mode = None;
        session.channel_failure(id)?;
        session.close(id)
    }
}

impl Player {
    async fn play(&self, film: &Film, stats: &Stats) -> Result<&'static str> {
        let (cols, rows) = *self.size.borrow();
        stats.size(cols, rows);
        let (status, result) = if self.mode == Mode::Plain || cols < 80 || rows < 24 {
            let plain = self.mode == Mode::Plain;
            let text = if plain { PLAIN_CARD } else { SIZE_WARNING };
            stats.validate(text, cols, rows)?;
            self.output.data_bytes(text).await?;
            if plain {
                (0, "static")
            } else {
                (1, "rejected")
            }
        } else {
            stats.finish("start");
            let began = Instant::now();
            let mut last_size = (cols, rows);
            let mut previous = None;
            let mut partial = false;
            for i in 0..853 {
                sleep_until(began + Duration::from_nanos(i as u64 * 1_000_000_000 / 12)).await;
                let (w, h) = *self.size.borrow();
                if last_size != (w, h) {
                    last_size = (w, h);
                    stats.size(w, h);
                    previous = None;
                }
                let frame = film.render(i, previous, w, h, self.mode == Mode::Ascii);
                stats.validate(&frame, w, h)?;
                self.output.data_bytes(frame).await?;
                if w >= 80 && h >= 24 {
                    stats.frame();
                } else {
                    partial = true;
                }
                previous = Some(i);
            }
            let end = closing(last_size.1);
            stats.validate(&end, last_size.0, last_size.1)?;
            self.output.data_bytes(end).await?;
            (0, if partial { "partial" } else { "completed" })
        };
        self.output.exit_status(status).await?;
        self.output.eof().await?;
        self.output.close().await?;
        Ok(result)
    }
}

fn config(key: &PrivateKey) -> Arc<server::Config> {
    let mut cfg = server::Config::default();
    cfg.server_id = SshId::Standard("SSH-2.0-Calendar".into());
    cfg.keys.push(key.clone());
    cfg.methods = MethodSet::from(&[MethodKind::None][..]);
    cfg.max_auth_attempts = 1;
    cfg.max_channels = 1;
    // Negotiate only delayed compression when requested by OpenSSH (-C).
    cfg.preferred.compression =
        std::borrow::Cow::Borrowed(&[russh::compression::NONE, russh::compression::ZLIB_LEGACY]);
    cfg.window_size = 65536;
    // With a single queue slot, enqueueing CLOSE requires EOF to have
    // been consumed, after the final data and exit status were flushed.
    cfg.event_buffer_size = 1;
    cfg.auth_rejection_time = Duration::from_millis(200);
    Arc::new(cfg)
}

// Allow time for first-use host key confirmation without shortening playback.
const START_LIMIT: Duration = Duration::from_secs(30);
pub const SESSION_LIMIT: Duration = Duration::from_secs(START_LIMIT.as_secs() + 82);

pub async fn serve(
    io: Wire,
    key: Arc<PrivateKey>,
    film: Arc<Film>,
    stats: Arc<Stats>,
) -> Result<()> {
    let began = Instant::now();
    let deadline = began + START_LIMIT;
    let (start, started) = oneshot::channel();
    let (closed, mut closed_rx) = oneshot::channel();
    let handler = Admission {
        start: Some(start),
        closed: Some(closed),
        ..Default::default()
    };
    // Poll the transport ourselves so cancellation also drops Wire and its socket.
    let (_handle, transport) =
        timeout_at(deadline, server::start_stream(config(&key), io, handler)).await??;
    tokio::pin!(transport);
    let player = tokio::select! {
        r = &mut transport => return Ok(r?),
        r = timeout_at(deadline, started) => r??,
    };
    let result = tokio::select! {
        biased;
        r = &mut transport => return Ok(r?),
        _ = &mut closed_rx => return Err(anyhow!("channel closed")),
        r = timeout_at(began + SESSION_LIMIT, player.play(&film, &stats)) => r??,
    };
    // russh removes a locally closed channel immediately, so the peer's
    // reply cannot trigger channel_close. Drive the entire transport to a
    // clean shutdown. Neither a dropped sender nor a timeout means success.
    finish_transport(transport).await?;
    stats.finish(result);
    Ok(())
}

async fn finish_transport(transport: impl Future<Output = Result<(), russh::Error>>) -> Result<()> {
    timeout_at(Instant::now() + Duration::from_secs(2), transport).await??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn requires_clean_transport_shutdown() {
        use std::future::ready;
        assert!(
            finish_transport(ready(Err(russh::Error::Disconnect)))
                .await
                .is_err()
        );
        finish_transport(ready(Ok(()))).await.unwrap();
    }

    #[tokio::test]
    async fn only_screening_names_are_accepted() {
        for (name, mode) in [
            ("sheep", Some(Mode::Color)),
            ("sleep", Some(Mode::Color)),
            ("2027", Some(Mode::Color)),
            ("ascii", Some(Mode::Ascii)),
            ("plain", Some(Mode::Plain)),
            ("root", None),
            ("", None),
            ("2027 ", None),
        ] {
            let mut state = Admission::default();
            let auth = state.auth_none(name).await.unwrap();
            assert_eq!(matches!(auth, Auth::Accept), mode.is_some());
            assert_eq!(state.mode, mode);
            assert!(matches!(
                state.auth_password(name, "").await.unwrap(),
                Auth::Reject { .. }
            ));
        }
    }
}
