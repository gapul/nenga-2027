//! Shared admission, durable egress accounting and privacy-preserving access logs.
use crate::{film, ssh, web};
use anyhow::{Result, ensure};
use chrono::{DateTime, FixedOffset, Utc};
use ring::{
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use serde_json::json;
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, AtomicU64, Ordering::Relaxed},
    },
    task::{Context, Poll},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::{TcpListener, TcpStream},
    sync::watch,
};

pub struct Options {
    pub listen: String,
    pub key: Option<PathBuf>,
    pub cert: Option<PathBuf>,
    pub state: PathBuf,
    pub until: DateTime<FixedOffset>,
    pub budget: u64,
    pub curl_only: bool,
}

fn private(path: &Path) -> io::Result<File> {
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
}
fn random<const N: usize>() -> Result<[u8; N]> {
    let mut buf = [0; N];
    SystemRandom::new()
        .fill(&mut buf)
        .map_err(|_| anyhow::anyhow!("randomness unavailable"))?;
    Ok(buf)
}
fn hex(data: &[u8]) -> String {
    use std::fmt::Write;
    data.iter().fold(String::new(), |mut s, b| {
        write!(&mut s, "{b:02x}").unwrap();
        s
    })
}
fn jst() -> DateTime<FixedOffset> {
    Utc::now().with_timezone(&FixedOffset::east_opt(32400).unwrap())
}
struct Budget {
    path: PathBuf,
    limit: u64,
    reserved: u64,
    credit: u64,
}
impl Budget {
    fn open(path: &Path, limit: u64) -> Result<Self> {
        let reserved = match fs::read_to_string(path.join("reserved")) {
            Ok(s) => s.parse()?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => 0,
            Err(e) => return Err(e.into()),
        };
        ensure!(limit > 0, "invalid budget");
        Ok(Self {
            path: path.into(),
            limit,
            reserved,
            credit: 0,
        })
    }
    fn take(&mut self, n: u64) -> io::Result<bool> {
        if self.credit < n {
            let amount = (n - self.credit)
                .max(65536)
                .min(self.limit.saturating_sub(self.reserved));
            if amount < n - self.credit {
                return Ok(false);
            }
            let next = self.reserved + amount;
            let tmp = self.path.join("reserved.tmp");
            match fs::remove_file(&tmp) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
            let mut f = private(&tmp)?;
            write!(f, "{next}")?;
            f.sync_all()?;
            drop(f);
            fs::rename(tmp, self.path.join("reserved"))?;
            #[cfg(unix)]
            File::open(&self.path)?.sync_all()?;
            for pct in [80, 95] {
                let threshold = (u128::from(self.limit) * pct).div_ceil(100) as u64;
                if self.reserved < threshold && threshold <= next {
                    eprintln!("{}", json!({"event":"budget_warning","percent":pct as u64}));
                }
            }
            self.reserved = next;
            self.credit += amount;
        }
        self.credit -= n;
        Ok(true)
    }
}
struct Shared {
    budget: Mutex<Budget>,
    stop: watch::Sender<Option<&'static str>>,
}
impl Shared {
    fn fail(&self, reason: &'static str) {
        self.stop.send_replace(Some(reason));
    }
    fn emit(&self, data: serde_json::Value) {
        if writeln!(io::stdout().lock(), "{data}").is_err() {
            self.fail("log_error")
        }
    }
}
pub struct Stats {
    shared: Arc<Shared>,
    began: Instant,
    session: String,
    id: String,
    event: Mutex<&'static str>,
    width: AtomicU32,
    height: AtomicU32,
    frames: AtomicU32,
    sent: AtomicU64,
    body: AtomicU64,
    kind: Mutex<&'static str>,
}
impl Stats {
    fn new(shared: Arc<Shared>, key: &hmac::Key, ip: IpAddr) -> Result<Self> {
        let stamp = format!("{}\0{ip}", jst().format("%F"));
        Ok(Self {
            shared,
            began: Instant::now(),
            session: hex(&random::<12>()?),
            id: hex(&hmac::sign(key, stamp.as_bytes()).as_ref()[..12]),
            event: Mutex::new("rejected"),
            width: 0.into(),
            height: 0.into(),
            frames: 0.into(),
            sent: 0.into(),
            body: 0.into(),
            kind: Mutex::new("ssh"),
        })
    }
    pub fn size(&self, w: u32, h: u32) {
        self.width.store(w, Relaxed);
        self.height.store(h, Relaxed)
    }
    pub fn frame(&self) {
        self.frames.fetch_add(1, Relaxed);
    }
    pub fn finish(&self, e: &'static str) {
        if e == "start" {
            self.record(e);
            *self.event.lock().unwrap() = "disconnected"
        } else {
            *self.event.lock().unwrap() = e
        }
    }
    pub fn validate(&self, data: &str, w: u32, h: u32) -> Result<()> {
        if !film::valid_output(data, w, h) {
            self.shared.fail("invalid_terminal_output");
            anyhow::bail!("invalid terminal output")
        }
        Ok(())
    }
    pub fn http(&self, kind: &'static str) {
        *self.kind.lock().unwrap() = kind;
        self.finish("disconnected")
    }
    pub fn bytes(&self, n: usize) {
        self.body.fetch_add(n as u64, Relaxed);
    }
    fn record(&self, e: &str) {
        let kind = *self.kind.lock().unwrap();
        if kind == "pending" {
            return;
        }
        let mut data = json!({"event":e,"session":self.session,"client_id":self.id,"time":jst().to_rfc3339(),"elapsed_ms":self.began.elapsed().as_millis() as u64});
        if kind == "ssh" {
            data["width"] = self.width.load(Relaxed).into();
            data["height"] = self.height.load(Relaxed).into();
            data["frames"] = self.frames.load(Relaxed).into();
            data["ssh_bytes"] = self.sent.load(Relaxed).into();
        } else {
            data["transport"] = kind.into();
            data["body_bytes"] = self.body.load(Relaxed).into();
        }
        self.shared.emit(data)
    }
}
pub struct Wire {
    stream: TcpStream,
    stats: Arc<Stats>,
    received: usize,
}
impl AsyncRead for Wire {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let remaining = 524288usize.saturating_sub(self.received);
        if remaining == 0 {
            return Poll::Ready(Err(io::Error::other("input limit")));
        }
        let mut part = buf.take(remaining);
        std::task::ready!(Pin::new(&mut self.stream).poll_read(cx, &mut part))?;
        let n = part.filled().len();
        self.received += n;
        // The sub-buffer shares this prefix and the socket has initialized it.
        unsafe { buf.assume_init(n) };
        buf.advance(n);
        Poll::Ready(Ok(()))
    }
}
impl AsyncWrite for Wire {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let shared = &self.stats.shared;
        loop {
            std::task::ready!(self.stream.poll_write_ready(cx))?;
            if shared.stop.borrow().is_some() {
                return Poll::Ready(Err(io::Error::other("closing")));
            }
            let mut q = shared.budget.lock().unwrap();
            match q.take(buf.len() as u64) {
                Ok(true) => {}
                r => {
                    shared.fail(if r.is_err() {
                        "state_error"
                    } else {
                        "budget_exhausted"
                    });
                    return Poll::Ready(Err(io::Error::other("budget unavailable")));
                }
            }
            let written = self.stream.try_write(buf);
            let n = written.as_ref().copied().unwrap_or(0);
            q.credit += (buf.len() - n) as u64;
            self.stats.sent.fetch_add(n as u64, Relaxed);
            if !matches!(&written,Err(e) if e.kind()==io::ErrorKind::WouldBlock) {
                return Poll::Ready(written);
            }
        }
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}
fn peer(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(a) => IpAddr::V6((u128::from(a) & (u128::MAX << 64)).into()),
        x => x,
    }
}
struct Window {
    since: Instant,
    attempts: u32,
    active: u32,
}
impl Window {
    fn new(now: Instant) -> Self {
        Self {
            since: now,
            attempts: 0,
            active: 0,
        }
    }
    fn refresh(&mut self, now: Instant) {
        if now.duration_since(self.since) >= Duration::from_secs(60) {
            self.since = now;
            self.attempts = 0
        }
    }
}
struct Gate {
    global: Window,
    peers: HashMap<IpAddr, Window>,
}
impl Gate {
    fn admit(&mut self, ip: IpAddr, now: Instant) -> bool {
        self.global.refresh(now);
        if self.global.active >= 20 || self.global.attempts >= 120 {
            return false;
        }
        self.peers
            .retain(|_, p| p.active > 0 || now.duration_since(p.since) < Duration::from_secs(60));
        let p = self.peers.entry(ip).or_insert_with(|| Window::new(now));
        p.refresh(now);
        if p.active >= 3 || p.attempts >= 8 {
            return false;
        }
        p.active += 1;
        p.attempts += 1;
        self.global.active += 1;
        self.global.attempts += 1;
        true
    }
}
struct Session {
    stats: Arc<Stats>,
    gate: Arc<Mutex<Gate>>,
    ip: IpAddr,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stats.record(*self.stats.event.lock().unwrap());
        let mut gate = self.gate.lock().unwrap();
        gate.global.active -= 1;
        gate.peers.get_mut(&self.ip).unwrap().active -= 1;
    }
}

fn listener(addr: &str) -> Result<TcpListener> {
    if addr != "systemd" {
        let a: SocketAddr = addr.parse()?;
        ensure!(a.ip().is_loopback(), "use loopback or systemd");
        let l = std::net::TcpListener::bind(a)?;
        l.set_nonblocking(true)?;
        return Ok(TcpListener::from_std(l)?);
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::FromRawFd;
        ensure!(
            std::env::var("LISTEN_PID")? == std::process::id().to_string()
                && std::env::var("LISTEN_FDS")? == "1",
            "expected one systemd socket"
        );
        // systemd transfers ownership of the listener on fd 3.
        let l = unsafe { std::net::TcpListener::from_raw_fd(3) };
        l.set_nonblocking(true)?;
        Ok(TcpListener::from_std(l)?)
    }
    #[cfg(not(target_os = "linux"))]
    anyhow::bail!("systemd requires Linux")
}
pub async fn run(opts: Options, film: Arc<film::Film>) -> Result<()> {
    let Ok(remaining) = (opts.until.with_timezone(&Utc) - Utc::now()).to_std() else {
        eprintln!(r#"{{"event":"screening_expired"}}"#);
        return Ok(());
    };
    let deadline = tokio::time::Instant::now()
        .checked_add(remaining)
        .ok_or_else(|| anyhow::anyhow!("invalid deadline"))?;
    let dir = &opts.state;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)?;
    let lock = OpenOptions::new()
        .write(true)
        .read(true)
        .create(true)
        .truncate(false)
        .open(dir.join("lock"))?;
    lock.try_lock()?;
    let path = dir.join("log-key");
    let secret = match fs::read(&path) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let b = random::<32>()?;
            let mut file = private(&path)?;
            file.write_all(&b)?;
            file.sync_all()?;
            b.to_vec()
        }
        Err(e) => return Err(e.into()),
    };
    ensure!(secret.len() == 32, "invalid log key");
    let logkey = hmac::Key::new(hmac::HMAC_SHA256, &secret);
    let budget = Budget::open(dir, opts.budget)?;
    if budget.reserved >= budget.limit {
        eprintln!(r#"{{"event":"budget_exhausted"}}"#);
        return Ok(());
    }
    let (stop, mut halt) = watch::channel(None);
    let shared = Arc::new(Shared {
        budget: Mutex::new(budget),
        stop,
    });
    let gate = Arc::new(Mutex::new(Gate {
        global: Window::new(Instant::now()),
        peers: HashMap::new(),
    }));
    let (tls, key) = match (&opts.cert, &opts.key) {
        (Some(cert), Some(key)) => (Some(web::tls(cert, key)?), None),
        (None, Some(key)) => (
            None,
            Some(Arc::new(russh::keys::load_secret_key(key, None)?)),
        ),
        (None, None) => (None, None),
        _ => anyhow::bail!("missing TLS key"),
    };
    let ln = listener(&opts.listen)?;
    #[cfg(unix)]
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    #[cfg(unix)]
    let shutdown = async move {
        terminate.recv().await;
    };
    #[cfg(not(unix))]
    let shutdown = std::future::pending::<()>();
    tokio::pin!(shutdown);
    if opts.listen == "systemd" {
        crate::lockdown::install()?;
        eprintln!(r#"{{"event":"lockdown_active"}}"#)
    }
    if let Some(k) = &key {
        eprintln!(
            "listening {} host key {}",
            ln.local_addr()?,
            k.public_key().fingerprint(russh::keys::HashAlg::Sha256)
        )
    } else {
        eprintln!(
            "{} {}",
            if tls.is_some() { "https" } else { "http-hint" },
            ln.local_addr()?
        )
    }
    let mut last_drop = None;
    let mut tasks = tokio::task::JoinSet::new();
    loop {
        let (stream, source) = tokio::select! {
        biased;
        _=halt.changed()=>break,
        _=tokio::time::sleep_until(deadline)=>break,
        _=&mut shutdown=>break,
        _=tokio::signal::ctrl_c()=>break,
        Some(result)=tasks.join_next()=>{result?;continue},
        conn=ln.accept()=>conn?
        };
        let now = Instant::now();
        let ip = peer(source.ip());
        if !gate.lock().unwrap().admit(ip, now) {
            if last_drop.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(1)) {
                shared.emit(json!({"time":jst().to_rfc3339(),"event":"rate_limited"}));
                last_drop = Some(now)
            }
            continue;
        }
        let stats = Arc::new(Stats::new(shared.clone(), &logkey, ip)?);
        let session = Session {
            stats: stats.clone(),
            gate: gate.clone(),
            ip,
        };
        let wire = Wire {
            stream,
            stats: stats.clone(),
            received: 0,
        };
        let film = film.clone();
        let key = key.clone();
        let tls = tls.clone();
        tasks.spawn(async move {
            let _guard = session;
            let limit = if key.is_some() {
                ssh::SESSION_LIMIT
            } else {
                Duration::from_secs(90)
            };
            let future = async {
                if let Some(key) = key {
                    ssh::serve(wire, key, film, stats.clone()).await
                } else if let Some(tls) = tls {
                    stats.http("pending");
                    web::serve(wire, tls, film, stats.clone(), opts.curl_only).await
                } else {
                    web::hint(wire, &stats).await
                }
            };
            if tokio::time::timeout(limit, future).await.is_err() {
                stats.finish("timeout")
            }
        });
    }
    drop(ln);
    drain_sessions(&mut tasks).await?;
    if let Some(reason) = *halt.borrow() {
        eprintln!("{}", json!({"event":reason}));
        ensure!(reason == "budget_exhausted", "screening stopped")
    }
    Ok(())
}

async fn drain_sessions(tasks: &mut tokio::task::JoinSet<()>) -> Result<()> {
    tasks.abort_all();
    let mut failure = None;
    while let Some(result) = tasks.join_next().await {
        if let Err(error) = result
            && !error.is_cancelled()
        {
            failure = Some(error);
        }
    }
    match failure {
        Some(error) => Err(error.into()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn shutdown_reports_panics_but_allows_cancellation() {
        let mut tasks = tokio::task::JoinSet::new();
        tasks.spawn(std::future::pending());
        drain_sessions(&mut tasks).await.unwrap();
        let panicked = tasks.spawn(async { panic!("test failure") });
        tasks.spawn(std::future::pending());
        while !panicked.is_finished() {
            tokio::task::yield_now().await;
        }
        assert!(drain_sessions(&mut tasks).await.is_err());
        assert!(tasks.is_empty());
    }

    #[test]
    fn limits() {
        let t = Instant::now();
        let mut g = Gate {
            global: Window::new(t),
            peers: HashMap::new(),
        };
        let ip = peer("2001:db8::3".parse().unwrap());
        assert_eq!(ip, peer("2001:db8::44".parse().unwrap()));
        for _ in 0..3 {
            assert!(g.admit(ip, t))
        }
        assert!(!g.admit(ip, t));
        assert!(!g.admit(ip, t + Duration::from_secs(61)));
    }
    #[test]
    fn persists_before_sending() {
        let dir = std::env::temp_dir().join(hex(&random::<16>().unwrap()));
        fs::create_dir(&dir).unwrap();
        let mut q = Budget::open(&dir, 66000).unwrap();
        assert!(q.take(1).unwrap());
        let mut again = Budget::open(&dir, 66000).unwrap();
        assert!(!again.take(465).unwrap());
        assert!(again.take(464).unwrap());
        assert!(!again.take(1).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }
}
