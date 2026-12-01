//! TamXOs native viewer: a Win32 window, a probe and a snapshot tool for the raw remote desktop port.

mod audio;
mod crypto;
mod png;
mod protocol;
mod win32;

use std::cell::{Cell, OnceCell};
use std::fmt;
use std::io::{self, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use protocol::{Arrow, Challenge, Coverage, Frame, Message};
use win32::{Hwnd, WindowHandle};

const DEFAULT_PORT: u16 = 5900;
const DEFAULT_USER: &str = "tam";
const PASSWORD_ENV: &str = "TAMXOS_VIEW_PASSWORD";
const USER_MAX: usize = 16;
const MAX_ITERATIONS: u32 = 10_000_000;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const INFO_TIMEOUT: Duration = Duration::from_secs(10);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(15);
const BUSY_RETRY_DELAY: Duration = Duration::from_secs(10);
const IDLE_TIMEOUT: Duration = Duration::from_secs(15);
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const RECONNECT_DELAY: Duration = Duration::from_secs(2);
const PROBE_TIME: Duration = Duration::from_secs(3);
const PROBE_MIN_TILES: usize = 10;
const SNAPSHOT_TIME: Duration = Duration::from_secs(5);
const FRAME_INTERVAL: Duration = Duration::from_millis(33);
const INITIAL_CLIENT: (i32, i32) = (1024, 768);

const WM_APP_FRAME: u32 = win32::WM_USER;
const WM_APP_INFO: u32 = win32::WM_USER + 1;
const WM_APP_STATE: u32 = win32::WM_USER + 2;
const WM_APP_CAPTURE: u32 = win32::WM_USER + 3;
const TIMER_PAINT: usize = 1;
const TIMER_MOUSE: usize = 2;
const STATE_CONNECTING: usize = 0;
const STATE_CONNECTED: usize = 1;
const STATE_DISCONNECTED: usize = 2;
const STATE_REFUSED: usize = 3;
const STATE_BUSY: usize = 4;
const STATE_LOGGED_OUT: usize = 5;

const USAGE: &str = "\
usage: tamxos-view [--user <name>] <host>[:port]                        open a viewer window
       tamxos-view [--user <name>] --probe <host>[:port]                print the screen size and count tiles for 3 s
       tamxos-view [--user <name>] --snapshot <file.png> <host>[:port]  save the screen as a PNG
The default port is 5900 and the default user tam. The password comes from the
environment variable TAMXOS_VIEW_PASSWORD, or from a prompt when it is unset.";

/// A server address as given on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Target {
    host: String,
    port: u16,
}

impl Target {
    /// Parses `host`, `host:port`, `[v6]`, `[v6]:port` or a bare IPv6 address.
    fn parse(arg: &str) -> Result<Target, String> {
        let (host, port) = if let Some(rest) = arg.strip_prefix('[') {
            let (host, after) = rest
                .split_once(']')
                .ok_or_else(|| format!("missing ']' in '{arg}'"))?;
            if after.is_empty() {
                (host, None)
            } else {
                let port = after
                    .strip_prefix(':')
                    .ok_or_else(|| format!("unexpected text after ']' in '{arg}'"))?;
                (host, Some(port))
            }
        } else {
            match arg.split_once(':') {
                Some((host, port)) if !port.contains(':') => (host, Some(port)),
                _ => (arg, None),
            }
        };
        if host.is_empty() {
            return Err(format!("missing host in '{arg}'"));
        }
        let port = match port {
            None => DEFAULT_PORT,
            Some(p) => p
                .parse::<u16>()
                .ok()
                .filter(|&p| p != 0)
                .ok_or_else(|| format!("invalid port in '{arg}'"))?,
        };
        Ok(Target {
            host: host.to_string(),
            port,
        })
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.host.contains(':') {
            write!(f, "[{}]:{}", self.host, self.port)
        } else {
            write!(f, "{}:{}", self.host, self.port)
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn is_timeout(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    )
}

/// Connects to the first reachable address of the target within the connect timeout.
fn connect(target: &Target) -> io::Result<TcpStream> {
    let mut last = None;
    for addr in (target.host.as_str(), target.port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(stream) => {
                let _ = stream.set_nodelay(true);
                return Ok(stream);
            }
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| io::Error::new(io::ErrorKind::NotFound, "host has no address")))
}

/// Reads one message unless the deadline passes first; `Ok(false)` means it passed.
fn read_before(stream: &TcpStream, buf: &mut Vec<u8>, deadline: Instant) -> io::Result<bool> {
    let now = Instant::now();
    if now >= deadline {
        return Ok(false);
    }
    stream.set_read_timeout(Some((deadline - now).max(Duration::from_millis(1))))?;
    let mut reader = stream;
    match protocol::read_message(&mut reader, buf) {
        Ok(()) => Ok(true),
        Err(e) if is_timeout(&e) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The login name and password, and the PBKDF2 hash derived for the last iteration count and salt.
struct Credentials {
    user: String,
    password: String,
    derived: Option<(u32, [u8; protocol::LOGIN_SALT_LEN], [u8; 32])>,
}

impl Credentials {
    fn new(user: &str, password: &str) -> Credentials {
        Credentials {
            user: user.to_string(),
            password: password.to_string(),
            derived: None,
        }
    }

    /// The PBKDF2 hash the challenge asks for, derived once per iteration count and salt.
    fn hash_for(&mut self, challenge: &Challenge) -> [u8; 32] {
        if let Some((iterations, salt, hash)) = self.derived
            && iterations == challenge.iterations
            && salt == challenge.salt
        {
            return hash;
        }
        let mut hash = [0u8; 32];
        crypto::pbkdf2_sha256(
            self.password.as_bytes(),
            &challenge.salt,
            challenge.iterations,
            &mut hash,
        );
        self.derived = Some((challenge.iterations, challenge.salt, hash));
        hash
    }
}

/// Why a login did not succeed.
#[derive(Debug)]
enum LoginError {
    /// The server answered LOGIN_FAIL with this reason.
    Refused(u8),
    /// The connection failed, timed out or broke the protocol.
    Failed(io::Error),
}

impl fmt::Display for LoginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoginError::Refused(reason) => {
                write!(f, "login failed: {}", protocol::login_fail_text(*reason))
            }
            LoginError::Failed(e) => write!(f, "login failed: {e}"),
        }
    }
}

/// Reads the next login message before the deadline; other messages are skipped.
fn read_login<'a>(
    stream: &TcpStream,
    buf: &'a mut Vec<u8>,
    deadline: Instant,
) -> Result<Message<'a>, LoginError> {
    loop {
        match read_before(stream, buf, deadline) {
            Ok(true) => {}
            Ok(false) => {
                return Err(LoginError::Failed(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!("no answer within {} s", LOGIN_TIMEOUT.as_secs()),
                )));
            }
            Err(e) => return Err(LoginError::Failed(e)),
        }
        match protocol::parse(buf) {
            Ok(Message::Challenge(_) | Message::LoginOk(_) | Message::LoginFail(_)) => break,
            Ok(_) => {}
            Err(e) => {
                return Err(LoginError::Failed(io::Error::new(
                    io::ErrorKind::InvalidData,
                    e,
                )));
            }
        }
    }
    protocol::parse(buf)
        .map_err(|e| LoginError::Failed(io::Error::new(io::ErrorKind::InvalidData, e)))
}

/// Sends LOGIN_USER, answers the challenge with the proof and waits for LOGIN_OK.
fn login(stream: &TcpStream, buf: &mut Vec<u8>, creds: &mut Credentials) -> Result<(), LoginError> {
    let send = |payload: &[u8]| {
        let mut wire = Vec::new();
        protocol::frame_into(&mut wire, payload);
        let mut writer = stream;
        writer.write_all(&wire).map_err(LoginError::Failed)
    };
    send(&protocol::login_user(&creds.user))?;
    let challenge = match read_login(stream, buf, Instant::now() + LOGIN_TIMEOUT)? {
        Message::Challenge(c) => c,
        Message::LoginFail(reason) => return Err(LoginError::Refused(reason)),
        _ => {
            return Err(LoginError::Failed(io::Error::new(
                io::ErrorKind::InvalidData,
                "LOGIN_OK before the challenge",
            )));
        }
    };
    if challenge.iterations == 0 || challenge.iterations > MAX_ITERATIONS {
        return Err(LoginError::Failed(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("the server asked for {} iterations", challenge.iterations),
        )));
    }
    let hash = creds.hash_for(&challenge);
    send(&protocol::login_proof(&hash, &challenge.nonce))?;
    match read_login(stream, buf, Instant::now() + LOGIN_TIMEOUT)? {
        Message::LoginOk(_) => Ok(()),
        Message::LoginFail(reason) => Err(LoginError::Refused(reason)),
        _ => Err(LoginError::Failed(io::Error::new(
            io::ErrorKind::InvalidData,
            "a second challenge instead of the result",
        ))),
    }
}

/// Waits for the INFO message that opens every connection and returns the screen size.
fn wait_for_info(stream: &mut TcpStream, buf: &mut Vec<u8>) -> Result<(usize, usize), String> {
    let deadline = Instant::now() + INFO_TIMEOUT;
    loop {
        match read_before(stream, buf, deadline) {
            Ok(true) => {}
            Ok(false) => return Err(format!("no INFO within {} s", INFO_TIMEOUT.as_secs())),
            Err(e) => return Err(format!("connection failed before INFO: {e}")),
        }
        match protocol::parse(buf) {
            Ok(Message::Info { width, height }) if width > 0 && height > 0 => {
                return Ok((width as usize, height as usize));
            }
            Ok(Message::Info { width, height }) => {
                return Err(format!("invalid screen size {width}x{height}"));
            }
            Ok(_) => {}
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// What a short-lived connection collected.
struct Capture {
    frame: Frame,
    coverage: Coverage,
    tiles: usize,
    error: Option<String>,
}

/// Connects, waits for INFO, logs in and decodes tiles until `duration` passes or, with `until_complete`, every tile arrived.
fn capture(
    target: &Target,
    creds: &mut Credentials,
    duration: Duration,
    until_complete: bool,
) -> Result<Capture, String> {
    let mut stream = connect(target).map_err(|e| format!("cannot connect to {target}: {e}"))?;
    let mut buf = Vec::new();
    let (width, height) = wait_for_info(&mut stream, &mut buf)?;
    login(&stream, &mut buf, creds).map_err(|e| e.to_string())?;
    let mut cap = Capture {
        frame: Frame::new(),
        coverage: Coverage::new(width, height),
        tiles: 0,
        error: None,
    };
    cap.frame.resize(width, height);
    let deadline = Instant::now() + duration;
    while !(until_complete && cap.coverage.complete()) {
        match read_before(&mut stream, &mut buf, deadline) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => {
                cap.error = Some(format!("connection failed: {e}"));
                break;
            }
        }
        match protocol::parse(&buf) {
            Ok(Message::Tile(tile)) => match cap.frame.apply_tile(&tile) {
                Ok(rect) => {
                    cap.tiles += 1;
                    cap.coverage.mark(rect);
                }
                Err(e) => {
                    cap.error = Some(e.to_string());
                    break;
                }
            },
            Ok(_) => {}
            Err(e) => {
                cap.error = Some(e.to_string());
                break;
            }
        }
    }
    let _ = stream.shutdown(Shutdown::Both);
    Ok(cap)
}

/// `--probe`: prints the screen size and the number of tiles received in three seconds.
fn probe(target: Target, creds: &mut Credentials) -> ExitCode {
    let cap = match capture(&target, creds, PROBE_TIME, false) {
        Ok(cap) => cap,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!("info {}x{}", cap.frame.width, cap.frame.height);
    println!("tiles {}", cap.tiles);
    if let Some(e) = &cap.error {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    if cap.tiles >= PROBE_MIN_TILES {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `--snapshot`: receives the whole screen once (or for five seconds) and writes it as a PNG.
fn snapshot(path: &str, target: Target, creds: &mut Credentials) -> ExitCode {
    let cap = match capture(&target, creds, SNAPSHOT_TIME, true) {
        Ok(cap) => cap,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let png = png::encode(cap.frame.width, cap.frame.height, &cap.frame.pixels);
    if let Err(e) = std::fs::write(path, &png) {
        eprintln!("error: cannot write {path}: {e}");
        return ExitCode::FAILURE;
    }
    println!(
        "wrote {path} ({}x{}, {} bytes)",
        cap.frame.width,
        cap.frame.height,
        png.len()
    );
    println!(
        "coverage {}/{} tiles",
        cap.coverage.covered(),
        cap.coverage.total()
    );
    if let Some(e) = &cap.error {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// State shared between the reader thread and the window thread.
struct Shared {
    frame: Mutex<Frame>,
    writer: Mutex<Option<TcpStream>>,
    dirty: AtomicBool,
}

impl Shared {
    /// Frames the payloads and writes them in one go; a failed write drops the connection.
    fn send(&self, payloads: &[&[u8]]) {
        let mut bytes = Vec::new();
        for payload in payloads {
            protocol::frame_into(&mut bytes, payload);
        }
        let mut writer = lock(&self.writer);
        let failed = match writer.as_mut() {
            Some(stream) => stream.write_all(&bytes).is_err(),
            None => false,
        };
        if failed && let Some(stream) = writer.take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    /// Closes the current connection so that a blocked read returns.
    fn drop_connection(&self) {
        if let Some(stream) = lock(&self.writer).take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    /// Flags new pixels and posts a repaint request unless one is already pending.
    fn mark_dirty(&self, window: WindowHandle) {
        if !self.dirty.swap(true, Ordering::AcqRel) && !window.post(WM_APP_FRAME, 0, 0) {
            self.dirty.store(false, Ordering::Release);
        }
    }
}

/// How a connection of the window mode ended.
enum SessionEnd {
    /// The connection failed; the flag tells whether INFO had arrived.
    Lost(io::Error, bool),
    /// The server refused the login with this reason.
    Refused(u8),
    /// `logout` ended the desktop session; the viewer must not log in again by itself.
    LoggedOut,
}

/// Connects, logs in, receives and reconnects every two seconds until a login is refused for a wrong user or password or `logout` ends the session.
fn reader_loop(target: Target, shared: Arc<Shared>, window: WindowHandle, mut creds: Credentials) {
    let mut last_error = String::new();
    loop {
        let end = match connect(&target) {
            Ok(stream) => session(stream, &shared, window, &mut creds),
            Err(e) => SessionEnd::Lost(e, false),
        };
        shared.drop_connection();
        let (error, reached_info) = match end {
            SessionEnd::Refused(reason) => {
                eprintln!(
                    "tamxos-view: {target}: login failed: {}",
                    protocol::login_fail_text(reason)
                );
                if reason != protocol::LOGIN_BUSY {
                    window.post(WM_APP_STATE, STATE_REFUSED, 0);
                    return;
                }
                window.post(WM_APP_STATE, STATE_BUSY, 0);
                last_error.clear();
                thread::sleep(BUSY_RETRY_DELAY);
                continue;
            }
            SessionEnd::LoggedOut => {
                eprintln!("tamxos-view: {target}: logged out");
                window.post(WM_APP_STATE, STATE_LOGGED_OUT, 0);
                return;
            }
            SessionEnd::Lost(error, reached_info) => (error, reached_info),
        };
        window.post(WM_APP_STATE, STATE_DISCONNECTED, 0);
        let text = if is_timeout(&error) {
            "timed out".to_string()
        } else {
            error.to_string()
        };
        if reached_info || text != last_error {
            eprintln!("tamxos-view: {target}: {text}");
        }
        last_error = text;
        thread::sleep(RECONNECT_DELAY);
    }
}

/// Receives messages on one connection until it fails, logging in when INFO arrives.
fn session(
    stream: TcpStream,
    shared: &Shared,
    window: WindowHandle,
    creds: &mut Credentials,
) -> SessionEnd {
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
    let invalid = |e: protocol::ProtocolError| io::Error::new(io::ErrorKind::InvalidData, e);
    let mut reader = &stream;
    let mut buf = Vec::new();
    let mut reached_info = false;
    let mut sound = audio::Player::new();
    loop {
        if let Err(e) = protocol::read_message(&mut reader, &mut buf) {
            return SessionEnd::Lost(e, reached_info);
        }
        match protocol::parse(&buf) {
            Ok(Message::Info { width, height }) => {
                lock(&shared.frame).resize(width as usize, height as usize);
                reached_info = true;
                window.post(WM_APP_INFO, width as usize, height as isize);
                match login(&stream, &mut buf, creds) {
                    Ok(()) => {}
                    Err(LoginError::Refused(reason)) => return SessionEnd::Refused(reason),
                    Err(LoginError::Failed(e)) => return SessionEnd::Lost(e, reached_info),
                }
                match stream.try_clone() {
                    Ok(writer) => *lock(&shared.writer) = Some(writer),
                    Err(e) => return SessionEnd::Lost(e, reached_info),
                }
                let _ = stream.set_read_timeout(Some(IDLE_TIMEOUT));
                window.post(WM_APP_STATE, STATE_CONNECTED, 0);
                shared.mark_dirty(window);
            }
            Ok(Message::Tile(tile)) => {
                if let Err(e) = lock(&shared.frame).apply_tile(&tile) {
                    return SessionEnd::Lost(invalid(e), reached_info);
                }
                shared.mark_dirty(window);
            }
            Ok(Message::AudioStart { rate, channels }) => sound.start(rate, channels),
            Ok(Message::Audio(samples)) => sound.feed(samples),
            Ok(Message::AudioStop) => sound.stop(),
            Ok(Message::Capture(on)) => {
                window.post(WM_APP_CAPTURE, on as usize, 0);
            }
            Ok(Message::LoginFail(protocol::LOGIN_ENDED)) => return SessionEnd::LoggedOut,
            Ok(_) => {}
            Err(e) => return SessionEnd::Lost(invalid(e), reached_info),
        }
    }
}

/// Window-thread state, reachable from the window procedure.
struct App {
    shared: Arc<Shared>,
    label: String,
    fb_size: Cell<(usize, usize)>,
    last_paint: Cell<Option<Instant>>,
    last_move: Cell<Option<Instant>>,
    pending_move: Cell<Option<[u8; 6]>>,
    minimized: Cell<bool>,
    /// A program on the desktop has the mouse (M79); the cursor is kept in the window while it has the focus.
    capture_wanted: Cell<bool>,
    clipped: Cell<bool>,
    /// The travel's remainders in window pixels times the desktop's size, so slow moves add up.
    rel_rest: Cell<(i32, i32)>,
}

thread_local! {
    static APP: OnceCell<App> = const { OnceCell::new() };
}

fn millis_left(since: Instant, now: Instant) -> u32 {
    (FRAME_INTERVAL
        .saturating_sub(now.duration_since(since))
        .as_millis() as u32)
        .max(1)
}

fn mouse_buttons(wparam: usize) -> u8 {
    let mut buttons = 0;
    if wparam & win32::MK_LBUTTON != 0 {
        buttons |= protocol::BUTTON_LEFT;
    }
    if wparam & win32::MK_RBUTTON != 0 {
        buttons |= protocol::BUTTON_RIGHT;
    }
    if wparam & win32::MK_MBUTTON != 0 {
        buttons |= protocol::BUTTON_MIDDLE;
    }
    buttons
}

fn arrow_for(vk: usize) -> Option<Arrow> {
    match vk {
        win32::VK_UP => Some(Arrow::Up),
        win32::VK_DOWN => Some(Arrow::Down),
        win32::VK_RIGHT => Some(Arrow::Right),
        win32::VK_LEFT => Some(Arrow::Left),
        _ => None,
    }
}

fn nav_for(vk: usize) -> Option<protocol::NavKey> {
    match vk {
        win32::VK_HOME => Some(protocol::NavKey::Home),
        win32::VK_END => Some(protocol::NavKey::End),
        win32::VK_PRIOR => Some(protocol::NavKey::PageUp),
        win32::VK_NEXT => Some(protocol::NavKey::PageDown),
        win32::VK_DELETE => Some(protocol::NavKey::Delete),
        win32::VK_INSERT => Some(protocol::NavKey::Insert),
        _ => None,
    }
}

impl App {
    fn title(&self, state: usize) -> String {
        match state {
            STATE_CONNECTED => format!("TamXOs \u{2013} {}", self.label),
            STATE_CONNECTING => format!("TamXOs \u{2013} {} (connecting)", self.label),
            STATE_REFUSED => format!("TamXOs \u{2013} {} (login failed)", self.label),
            STATE_BUSY => format!("TamXOs \u{2013} {} (desktop busy)", self.label),
            STATE_LOGGED_OUT => format!("TamXOs \u{2013} {} (logged out)", self.label),
            _ => format!("TamXOs \u{2013} {} (disconnected)", self.label),
        }
    }

    fn paint(&self, hwnd: Hwnd) {
        let paint = win32::Paint::begin(hwnd);
        let (cw, ch) = win32::client_size(hwnd);
        let frame = lock(&self.shared.frame);
        if frame.width == 0 || frame.height == 0 {
            paint.fill_black(cw, ch);
        } else {
            paint.stretch(cw, ch, frame.width, frame.height, &frame.pixels);
        }
    }

    fn repaint(&self, hwnd: Hwnd, now: Instant) {
        self.shared.dirty.store(false, Ordering::Release);
        self.last_paint.set(Some(now));
        win32::invalidate(hwnd);
    }

    fn on_frame(&self, hwnd: Hwnd) {
        let now = Instant::now();
        match self.last_paint.get() {
            Some(t) if now.duration_since(t) < FRAME_INTERVAL => {
                win32::set_timer(hwnd, TIMER_PAINT, millis_left(t, now))
            }
            _ => self.repaint(hwnd, now),
        }
    }

    fn on_info(&self, hwnd: Hwnd, width: usize, height: usize) {
        if self.fb_size.replace((width, height)) != (width, height) {
            win32::resize_client(hwnd, width as i32, height as i32);
        }
        win32::invalidate(hwnd);
    }

    fn on_size(&self, wparam: usize) {
        if wparam == win32::SIZE_MINIMIZED {
            self.minimized.set(true);
        } else if self.minimized.replace(false) {
            self.shared.send(&[&protocol::refresh()]);
        }
    }

    fn mouse_payload(&self, hwnd: Hwnd, wparam: usize, lparam: isize) -> Option<[u8; 6]> {
        let (fw, fh) = self.fb_size.get();
        let (cw, ch) = win32::client_size(hwnd);
        let (cx, cy) = win32::lparam_point(lparam);
        let (x, y) = protocol::map_point(cx, cy, cw, ch, fw, fh)?;
        Some(protocol::mouse(x, y, mouse_buttons(wparam)))
    }

    fn send_mouse(&self, payload: [u8; 6], now: Instant) {
        self.pending_move.set(None);
        self.last_move.set(Some(now));
        self.shared.send(&[&payload]);
    }

    fn on_mouse_move(&self, hwnd: Hwnd, wparam: usize, lparam: isize) {
        let Some(payload) = self.mouse_payload(hwnd, wparam, lparam) else {
            return;
        };
        let now = Instant::now();
        match self.last_move.get() {
            Some(t) if now.duration_since(t) < FRAME_INTERVAL => {
                self.pending_move.set(Some(payload));
                win32::set_timer(hwnd, TIMER_MOUSE, millis_left(t, now));
            }
            _ => self.send_mouse(payload, now),
        }
    }

    /// Keeps the cursor hidden in the middle of the window, where each move's travel is measured.
    fn clip(&self, hwnd: Hwnd) {
        if !self.clipped.replace(true) {
            win32::show_cursor(false);
        }
        win32::clip_cursor_to_client(hwnd);
        let (cw, ch) = win32::client_size(hwnd);
        win32::set_cursor_client(hwnd, cw / 2, ch / 2);
    }

    fn unclip(&self) {
        if self.clipped.replace(false) {
            win32::unclip_cursor();
            win32::show_cursor(true);
        }
    }

    fn on_capture(&self, hwnd: Hwnd, on: bool) {
        self.capture_wanted.set(on);
        if on {
            self.clip(hwnd);
        } else {
            self.unclip();
        }
    }

    /// Sends the travel from the window's middle, scaled to desktop pixels, and puts the cursor back there.
    fn on_locked_move(&self, hwnd: Hwnd, wparam: usize, lparam: isize) {
        let (cw, ch) = win32::client_size(hwnd);
        let (x, y) = win32::lparam_point(lparam);
        let (dx, dy) = (x - cw / 2, y - ch / 2);
        if dx == 0 && dy == 0 {
            return;
        }
        let (fw, fh) = self.fb_size.get();
        let (rx, ry) = self.rel_rest.get();
        let nx = rx + dx * fw as i32;
        let ny = ry + dy * fh as i32;
        let (sx, sy) = (nx / cw.max(1), ny / ch.max(1));
        self.rel_rest.set((nx - sx * cw.max(1), ny - sy * ch.max(1)));
        if sx != 0 || sy != 0 {
            self.shared.send(&[&protocol::mouse_rel(sx, sy, mouse_buttons(wparam))]);
        }
        win32::set_cursor_client(hwnd, cw / 2, ch / 2);
    }

    fn on_button(&self, hwnd: Hwnd, wparam: usize, lparam: isize) {
        if self.clipped.get() {
            self.shared.send(&[&protocol::mouse_rel(0, 0, mouse_buttons(wparam))]);
            return;
        }
        if let Some(payload) = self.mouse_payload(hwnd, wparam, lparam) {
            self.send_mouse(payload, Instant::now());
        }
    }

    fn on_timer(&self, hwnd: Hwnd, id: usize) {
        win32::kill_timer(hwnd, id);
        let now = Instant::now();
        if id == TIMER_PAINT {
            self.repaint(hwnd, now);
        } else if let Some(payload) = self.pending_move.take() {
            self.send_mouse(payload, now);
        }
    }

    /// Handles a window message; `None` leaves it to the default window procedure.
    fn handle(&self, hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> Option<isize> {
        if matches!(msg, win32::WM_KEYDOWN | win32::WM_KEYUP | win32::WM_SYSKEYDOWN | win32::WM_SYSKEYUP) {
            let code = protocol::scan_code(lparam);
            if code != 0 {
                let down = msg == win32::WM_KEYDOWN || msg == win32::WM_SYSKEYDOWN;
                self.shared.send(&[&protocol::keycode(code, down)]);
            }
        }
        match msg {
            win32::WM_PAINT => self.paint(hwnd),
            win32::WM_ERASEBKGND => return Some(1),
            win32::WM_SIZE => {
                self.on_size(wparam);
                if self.clipped.get() {
                    self.clip(hwnd);
                }
            }
            win32::WM_CHAR => {
                // Shift+Tab went out as ESC [ Z with its key-down.
                if wparam == 9 && win32::key_down(win32::VK_SHIFT) {
                    return Some(0);
                }
                let payloads: Vec<[u8; 2]> = protocol::char_to_keys(wparam as u32).iter().map(|&b| protocol::key(b)).collect();
                if !payloads.is_empty() {
                    let refs: Vec<&[u8]> = payloads.iter().map(|p| &p[..]).collect();
                    self.shared.send(&refs);
                }
            }
            win32::WM_SYSKEYDOWN => {
                if wparam != win32::VK_F9 || !win32::key_down(win32::VK_CONTROL) || !win32::key_down(win32::VK_MENU) {
                    return None;
                }
                let payloads: Vec<[u8; 2]> = protocol::emergency_bytes().iter().map(|&b| protocol::key(b)).collect();
                let refs: Vec<&[u8]> = payloads.iter().map(|p| &p[..]).collect();
                self.shared.send(&refs);
            }
            win32::WM_KEYDOWN => {
                let shift = win32::key_down(win32::VK_SHIFT);
                let ctrl = win32::key_down(win32::VK_CONTROL);
                let bytes = match arrow_for(wparam) {
                    Some(arrow) => protocol::arrow_bytes(arrow, shift, ctrl),
                    None if wparam == win32::VK_TAB && shift => protocol::back_tab_bytes().to_vec(),
                    None if (win32::VK_F1..=win32::VK_F11).contains(&wparam) => {
                        protocol::fn_bytes((wparam - win32::VK_F1 + 1) as u8, shift, ctrl)?
                    }
                    None => protocol::nav_bytes(nav_for(wparam)?, shift, ctrl),
                };
                let payloads: Vec<[u8; 2]> = bytes.iter().map(|&b| protocol::key(b)).collect();
                let refs: Vec<&[u8]> = payloads.iter().map(|p| &p[..]).collect();
                self.shared.send(&refs);
            }
            win32::WM_MOUSEWHEEL => {
                let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16 as i32;
                let notches = (-delta / win32::WHEEL_DELTA).clamp(-8, 8) as i8;
                if notches != 0 {
                    self.shared.send(&[&protocol::wheel(notches)]);
                }
            }
            win32::WM_MOUSEMOVE if self.clipped.get() => self.on_locked_move(hwnd, wparam, lparam),
            win32::WM_MOUSEMOVE => self.on_mouse_move(hwnd, wparam, lparam),
            win32::WM_SETFOCUS if self.capture_wanted.get() => self.clip(hwnd),
            win32::WM_KILLFOCUS => self.unclip(),
            win32::WM_MOVE if self.clipped.get() => self.clip(hwnd),
            WM_APP_CAPTURE => self.on_capture(hwnd, wparam != 0),
            win32::WM_LBUTTONDOWN | win32::WM_RBUTTONDOWN | win32::WM_MBUTTONDOWN => {
                win32::set_capture(hwnd);
                self.on_button(hwnd, wparam, lparam);
            }
            win32::WM_LBUTTONUP | win32::WM_RBUTTONUP | win32::WM_MBUTTONUP => {
                self.on_button(hwnd, wparam, lparam);
                if mouse_buttons(wparam) == 0 {
                    win32::release_capture();
                }
            }
            win32::WM_TIMER if wparam == TIMER_PAINT || wparam == TIMER_MOUSE => {
                self.on_timer(hwnd, wparam)
            }
            WM_APP_FRAME => self.on_frame(hwnd),
            WM_APP_INFO => self.on_info(hwnd, wparam, lparam as usize),
            WM_APP_STATE => win32::set_title(hwnd, &self.title(wparam)),
            win32::WM_DESTROY => win32::post_quit(0),
            _ => return None,
        }
        Some(0)
    }
}

unsafe extern "system" fn wndproc(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize {
    let handled = APP.try_with(|cell| {
        cell.get()
            .and_then(|app| app.handle(hwnd, msg, wparam, lparam))
    });
    match handled {
        Ok(Some(result)) => result,
        _ => unsafe { win32::def_window_proc(hwnd, msg, wparam, lparam) },
    }
}

/// Window mode: shows the remote screen and forwards keyboard and mouse input.
fn run_window(target: Target, label: &str, creds: Credentials) -> ExitCode {
    let shared = Arc::new(Shared {
        frame: Mutex::new(Frame::new()),
        writer: Mutex::new(None),
        dirty: AtomicBool::new(false),
    });
    let app = App {
        shared: Arc::clone(&shared),
        label: label.to_string(),
        fb_size: Cell::new((0, 0)),
        last_paint: Cell::new(None),
        last_move: Cell::new(None),
        pending_move: Cell::new(None),
        minimized: Cell::new(false),
        capture_wanted: Cell::new(false),
        clipped: Cell::new(false),
        rel_rest: Cell::new((0, 0)),
    };
    let title = app.title(STATE_CONNECTING);
    APP.with(|cell| {
        let _ = cell.set(app);
    });
    let Some(hwnd) = win32::create_window(
        "TamXOsView",
        &title,
        wndproc,
        INITIAL_CLIENT.0,
        INITIAL_CLIENT.1,
    ) else {
        eprintln!("error: cannot create the window");
        return ExitCode::FAILURE;
    };
    let window = WindowHandle::new(hwnd);
    thread::spawn(move || reader_loop(target, shared, window, creds));
    win32::show_window(hwnd);
    win32::message_loop();
    ExitCode::SUCCESS
}

/// Splits `--user <name>` or `--user=<name>` off the arguments; the rest keeps its order.
fn split_user(args: &[String]) -> Result<(Option<String>, Vec<&str>), String> {
    let mut user = None;
    let mut rest = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let name = if arg == "--user" {
            iter.next().ok_or("--user needs a name")?.as_str()
        } else if let Some(name) = arg.strip_prefix("--user=") {
            name
        } else {
            rest.push(arg.as_str());
            continue;
        };
        if name.is_empty() || name.len() > USER_MAX || name.starts_with('-') {
            return Err(format!("invalid user name '{name}'"));
        }
        user = Some(name.to_string());
    }
    Ok((user, rest))
}

/// Reads one line from standard input with the console echo switched off.
fn prompt_password(prompt: &str) -> io::Result<String> {
    eprint!("{prompt}");
    io::stderr().flush()?;
    let mut line = String::new();
    let read = {
        let _quiet = win32::NoEcho::new();
        io::stdin().read_line(&mut line)
    };
    eprintln!();
    if read? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "no password on standard input",
        ));
    }
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

/// The user and the password from `TAMXOS_VIEW_PASSWORD` or, when it is unset, from a prompt.
fn credentials(user: &str, target: &Target) -> Result<Credentials, String> {
    let password = match std::env::var(PASSWORD_ENV) {
        Ok(password) => password,
        Err(std::env::VarError::NotPresent) => {
            prompt_password(&format!("password for {user} at {target}: "))
                .map_err(|e| format!("cannot read the password: {e}"))?
        }
        Err(e) => return Err(format!("{PASSWORD_ENV}: {e}")),
    };
    Ok(Credentials::new(user, &password))
}

/// What the command line asks for.
enum Mode<'a> {
    Window,
    Probe,
    Snapshot(&'a str),
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (user, rest) = match split_user(&args) {
        Ok(split) => split,
        Err(e) => {
            eprintln!("error: {e}");
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let user = user.unwrap_or_else(|| DEFAULT_USER.to_string());
    let (mode, arg) = match rest.as_slice() {
        ["-h" | "--help"] => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        ["--probe", target] => (Mode::Probe, *target),
        ["--snapshot", path, target] => (Mode::Snapshot(path), *target),
        [target] if !target.starts_with('-') => (Mode::Window, *target),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let target = match Target::parse(arg) {
        Ok(target) => target,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let mut creds = match credentials(&user, &target) {
        Ok(creds) => creds,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    match mode {
        Mode::Probe => probe(target, &mut creds),
        Mode::Snapshot(path) => snapshot(path, target, &mut creds),
        Mode::Window => run_window(target, &format!("{user}@{arg}"), creds),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn target(host: &str, port: u16) -> Target {
        Target {
            host: host.to_string(),
            port,
        }
    }

    #[test]
    fn targets_parse() {
        assert_eq!(
            Target::parse("example.org"),
            Ok(target("example.org", 5900))
        );
        assert_eq!(Target::parse("10.0.0.2:5901"), Ok(target("10.0.0.2", 5901)));
        assert_eq!(Target::parse("[::1]:6000"), Ok(target("::1", 6000)));
        assert_eq!(Target::parse("[::1]"), Ok(target("::1", 5900)));
        assert_eq!(Target::parse("fe80::1"), Ok(target("fe80::1", 5900)));
        assert!(Target::parse("").is_err());
        assert!(Target::parse(":5900").is_err());
        assert!(Target::parse("host:").is_err());
        assert!(Target::parse("host:0").is_err());
        assert!(Target::parse("host:99999").is_err());
        assert!(Target::parse("[::1]x").is_err());
        assert_eq!(target("::1", 5900).to_string(), "[::1]:5900");
        assert_eq!(target("host", 1).to_string(), "host:1");
    }

    fn solid_tile(x: u16, y: u16, w: u16, h: u16, rgb: [u8; 3]) -> Vec<u8> {
        let mut p = vec![protocol::MSG_TILE];
        for v in [x, y, w, h, w * h] {
            p.extend_from_slice(&v.to_be_bytes());
        }
        p.extend_from_slice(&rgb);
        p
    }

    const TEST_PASSWORD: &str = "correct horse";
    const TEST_SALT: [u8; 16] = [0x5a; 16];
    const TEST_ITERATIONS: u32 = 64;

    fn creds(password: &str) -> Credentials {
        Credentials::new("tam", password)
    }

    /// Plays the server side of the login for user tam with `TEST_PASSWORD`; true when the proof matched.
    fn serve_login(stream: &mut TcpStream, nonce: [u8; 16]) -> bool {
        let mut buf = Vec::new();
        protocol::read_message(stream, &mut buf).unwrap();
        assert_eq!(buf[0], protocol::MSG_LOGIN_USER);
        let user_ok = &buf[1..] == b"tam";
        let mut challenge = vec![protocol::MSG_LOGIN_CHALLENGE];
        challenge.extend_from_slice(&TEST_ITERATIONS.to_be_bytes());
        challenge.extend_from_slice(&TEST_SALT);
        challenge.extend_from_slice(&nonce);
        let mut wire = Vec::new();
        protocol::frame_into(&mut wire, &challenge);
        stream.write_all(&wire).unwrap();
        protocol::read_message(stream, &mut buf).unwrap();
        let mut hash = [0u8; 32];
        crypto::pbkdf2_sha256(
            TEST_PASSWORD.as_bytes(),
            &TEST_SALT,
            TEST_ITERATIONS,
            &mut hash,
        );
        let ok = user_ok && buf[..] == protocol::login_proof(&hash, &nonce)[..];
        wire.clear();
        if ok {
            protocol::frame_into(&mut wire, b"\x05tam");
        } else {
            protocol::frame_into(
                &mut wire,
                &[protocol::MSG_LOGIN_FAIL, protocol::LOGIN_DENIED],
            );
        }
        stream.write_all(&wire).unwrap();
        ok
    }

    /// Serves one connection: the first framed message of `wire` (INFO), the login, the rest of the wire, then stays open for `linger`.
    fn serve(wire: Vec<u8>, linger: Duration) -> Target {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let first = 4 + u32::from_be_bytes([wire[0], wire[1], wire[2], wire[3]]) as usize;
            stream.write_all(&wire[..first]).unwrap();
            if serve_login(&mut stream, [0x33; 16]) {
                stream.write_all(&wire[first..]).unwrap();
            }
            thread::sleep(linger);
        });
        target("127.0.0.1", port)
    }

    fn screen_wire(width: u16, height: u16, extra: &[Vec<u8>]) -> Vec<u8> {
        let mut wire = Vec::new();
        let [wh, wl] = width.to_be_bytes();
        let [hh, hl] = height.to_be_bytes();
        protocol::frame_into(&mut wire, &[protocol::MSG_INFO, wh, wl, hh, hl]);
        protocol::frame_into(&mut wire, &[protocol::MSG_CURSOR, 0, 1, 0, 2]);
        for ty in (0..height).step_by(32) {
            for tx in (0..width).step_by(32) {
                let tile = solid_tile(
                    tx,
                    ty,
                    32.min(width - tx),
                    32.min(height - ty),
                    [tx as u8, ty as u8, 7],
                );
                protocol::frame_into(&mut wire, &tile);
            }
        }
        for message in extra {
            protocol::frame_into(&mut wire, message);
        }
        wire
    }

    #[test]
    fn capture_stops_when_the_screen_is_covered() {
        let server = serve(screen_wire(70, 40, &[]), Duration::from_secs(3));
        let start = Instant::now();
        let cap = capture(
            &server,
            &mut creds(TEST_PASSWORD),
            Duration::from_secs(5),
            true,
        )
        .unwrap();
        assert!(start.elapsed() < Duration::from_secs(3));
        assert_eq!(cap.error, None);
        assert_eq!((cap.frame.width, cap.frame.height), (70, 40));
        assert_eq!(cap.tiles, 6);
        assert!(cap.coverage.complete());
        assert_eq!(cap.frame.pixels[0], 0x000007);
        assert_eq!(cap.frame.pixels[39 * 70 + 69], 0x402007);
        let png = png::encode(cap.frame.width, cap.frame.height, &cap.frame.pixels);
        assert!(png.len() > 70 * 40 * 3);
    }

    #[test]
    fn capture_counts_tiles_until_the_deadline() {
        let server = serve(screen_wire(128, 96, &[]), Duration::from_secs(2));
        let cap = capture(
            &server,
            &mut creds(TEST_PASSWORD),
            Duration::from_millis(400),
            false,
        )
        .unwrap();
        assert_eq!(cap.error, None);
        assert_eq!(cap.tiles, 12);
    }

    #[test]
    fn capture_reports_protocol_errors() {
        let mut wire = screen_wire(32, 32, &[]);
        wire.extend_from_slice(&70_000u32.to_be_bytes());
        let server = serve(wire, Duration::from_secs(2));
        let cap = capture(
            &server,
            &mut creds(TEST_PASSWORD),
            Duration::from_secs(1),
            false,
        )
        .unwrap();
        assert_eq!(cap.tiles, 1);
        let error = cap.error.unwrap();
        assert!(error.contains("70000"), "{error}");
    }

    #[test]
    fn capture_fails_without_a_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let error = capture(
            &target("127.0.0.1", port),
            &mut creds(TEST_PASSWORD),
            Duration::from_secs(1),
            false,
        )
        .err()
        .unwrap();
        assert!(error.starts_with("cannot connect"), "{error}");
    }

    #[test]
    fn capture_reports_a_refused_login() {
        let server = serve(screen_wire(32, 32, &[]), Duration::from_secs(2));
        let error = capture(
            &server,
            &mut creds("wrong horse"),
            Duration::from_secs(1),
            false,
        )
        .err()
        .unwrap();
        assert_eq!(error, "login failed: wrong user or password");
    }

    #[test]
    fn logout_ends_the_session_for_good() {
        let wire = screen_wire(
            32,
            32,
            &[vec![protocol::MSG_LOGIN_FAIL, protocol::LOGIN_ENDED]],
        );
        let server = serve(wire, Duration::from_secs(2));
        let shared = Shared {
            frame: Mutex::new(Frame::new()),
            writer: Mutex::new(None),
            dirty: AtomicBool::new(false),
        };
        let stream = connect(&server).unwrap();
        let window = WindowHandle::new(std::ptr::null_mut());
        let end = session(stream, &shared, window, &mut creds(TEST_PASSWORD));
        assert!(matches!(end, SessionEnd::LoggedOut));
        assert_eq!(lock(&shared.frame).width, 32);
    }

    #[test]
    fn the_hash_is_derived_once_per_salt() {
        let mut c = creds(TEST_PASSWORD);
        let challenge = Challenge {
            iterations: TEST_ITERATIONS,
            salt: TEST_SALT,
            nonce: [1; 16],
        };
        let first = c.hash_for(&challenge);
        c.password.clear();
        assert_eq!(c.hash_for(&challenge), first);
        let other = Challenge {
            salt: [0; 16],
            ..challenge
        };
        assert_ne!(c.hash_for(&other), first);
    }

    #[test]
    fn user_option_splits_off() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let a = args(&["--user", "ann", "--probe", "h:1"]);
        assert_eq!(
            split_user(&a).unwrap(),
            (Some("ann".to_string()), vec!["--probe", "h:1"])
        );
        let b = args(&["--snapshot", "x.png", "--user=bob", "h"]);
        assert_eq!(
            split_user(&b).unwrap(),
            (Some("bob".to_string()), vec!["--snapshot", "x.png", "h"])
        );
        assert_eq!(split_user(&args(&["h"])).unwrap(), (None, vec!["h"]));
        assert!(split_user(&args(&["h", "--user"])).is_err());
        assert!(split_user(&args(&["--user", "", "h"])).is_err());
        assert!(split_user(&args(&["--user", "seventeen_letters", "h"])).is_err());
    }

    #[test]
    fn mouse_buttons_follow_the_key_state() {
        assert_eq!(mouse_buttons(0), 0);
        assert_eq!(mouse_buttons(win32::MK_LBUTTON | win32::MK_MBUTTON), 5);
        assert_eq!(mouse_buttons(win32::MK_RBUTTON | 0x0004), 2);
    }
}
