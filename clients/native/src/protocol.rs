//! Remote desktop protocol of M4 over the raw transport of M5: framing, tile decoding, input encoding and the login of M16.

use std::fmt;
use std::io::{self, Read};

/// Server message: screen size.
pub const MSG_INFO: u8 = 0x01;
/// Server message: a rectangle of RLE runs.
pub const MSG_TILE: u8 = 0x02;
/// Server message: pointer position.
pub const MSG_CURSOR: u8 = 0x03;
/// Server message: iteration count, salt and nonce for the login proof.
pub const MSG_LOGIN_CHALLENGE: u8 = 0x04;
/// Server message: the login succeeded; the user name follows.
pub const MSG_LOGIN_OK: u8 = 0x05;
/// Server message: the login failed; a reason byte follows.
pub const MSG_LOGIN_FAIL: u8 = 0x06;
/// Server message: sound starts; the rate as a big-endian u32 and the channel count follow.
pub const MSG_AUDIO_START: u8 = 0x19;
/// Server message: the sound stops.
pub const MSG_AUDIO_STOP: u8 = 0x1A;
/// Server message: signed 16-bit little-endian interleaved samples.
pub const MSG_AUDIO: u8 = 0x1B;
/// Client message: one terminal input byte.
pub const MSG_KEY: u8 = 0x10;
/// A key's scan code with its press or release, for programs that ask for them (M77).
pub const MSG_KEYCODE: u8 = 0x1C;
/// A locked pointer's travel, to the server (M79).
pub const MSG_MOUSE_REL: u8 = 0x1D;
/// Whether a program on the desktop has the mouse, from the server (M79).
pub const MSG_CAPTURE: u8 = 0x1E;
/// Client message: pointer position and buttons.
pub const MSG_MOUSE: u8 = 0x11;
/// Client message: request every tile again.
pub const MSG_REFRESH: u8 = 0x12;
/// Client message: wheel notches as one signed byte, positive towards the user.
pub const MSG_WHEEL: u8 = 0x15;
/// Client message: the user name to log in as.
pub const MSG_LOGIN_USER: u8 = 0x13;
/// Client message: the 32-byte proof for the last challenge.
pub const MSG_LOGIN_PROOF: u8 = 0x14;

/// Login failure reason: unknown user, no password or wrong password.
pub const LOGIN_DENIED: u8 = 1;
/// Login failure reason: the desktop session belongs to another user.
pub const LOGIN_BUSY: u8 = 2;
/// Sent after LOGIN_OK just before the server closes the connection: `logout` ended the session.
pub const LOGIN_ENDED: u8 = 3;
/// The local login took the desktop (0.67.0).
pub const LOGIN_TAKEN: u8 = 4;
/// The text the proof's HMAC covers after the nonce.
pub const LOGIN_LABEL: &[u8] = b"tamxos-desktop-login";
/// Length of the salt and of the nonce in a challenge.
pub const LOGIN_SALT_LEN: usize = 16;

/// Largest payload a framed message may carry.
pub const MAX_PAYLOAD: usize = 65535;
/// Edge length of the server's dirty-tracking tiles in pixels.
pub const TILE_SIZE: usize = 32;

/// Mouse button bit for the left button.
pub const BUTTON_LEFT: u8 = 1;
/// Mouse button bit for the right button.
pub const BUTTON_RIGHT: u8 = 2;
/// Mouse button bit for the middle button.
pub const BUTTON_MIDDLE: u8 = 4;

/// A violation of the wire format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolError {
    /// The length prefix announced more than `MAX_PAYLOAD` bytes.
    TooLong(usize),
    /// A message without a type byte.
    Empty,
    /// A message shorter than the fixed header of its type.
    Truncated(u8),
    /// The run bytes of a tile are not a whole number of five-byte runs.
    PartialRun,
    /// The run counts of a tile do not add up to its pixel count.
    RunCoverage { expected: usize, actual: usize },
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProtocolError::TooLong(len) => {
                write!(f, "message of {len} bytes exceeds {MAX_PAYLOAD}")
            }
            ProtocolError::Empty => write!(f, "empty message"),
            ProtocolError::Truncated(kind) => write!(f, "message type {kind:#04x} is truncated"),
            ProtocolError::PartialRun => write!(f, "tile ends inside a run"),
            ProtocolError::RunCoverage { expected, actual } => {
                write!(f, "tile runs cover {actual} pixels instead of {expected}")
            }
        }
    }
}

impl std::error::Error for ProtocolError {}

/// A decoded server message borrowing from the receive buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message<'a> {
    Info {
        width: u16,
        height: u16,
    },
    Tile(Tile<'a>),
    Cursor {
        x: u16,
        y: u16,
    },
    Challenge(Challenge),
    LoginOk(&'a [u8]),
    LoginFail(u8),
    /// Sound starts with this sample rate and channel count.
    AudioStart {
        rate: u32,
        channels: u8,
    },
    /// A piece of samples for the running sound.
    Audio(&'a [u8]),
    /// The sound stops.
    AudioStop,
    /// A program takes the mouse (true) or lets it go (false).
    Capture(bool),
    /// A message type this client does not know; it is ignored.
    Other(u8),
}

/// A LOGIN_CHALLENGE message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Challenge {
    pub iterations: u32,
    pub salt: [u8; LOGIN_SALT_LEN],
    pub nonce: [u8; LOGIN_SALT_LEN],
}

/// A TILE message: the rectangle and its undecoded runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile<'a> {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub runs: &'a [u8],
}

/// A pixel rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

fn be16(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

/// Reads one length-prefixed message into `buf`, rejecting payloads above `MAX_PAYLOAD`.
pub fn read_message<R: Read>(reader: &mut R, buf: &mut Vec<u8>) -> io::Result<()> {
    let mut prefix = [0u8; 4];
    reader.read_exact(&mut prefix)?;
    let len = u32::from_be_bytes(prefix) as usize;
    if len > MAX_PAYLOAD {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            ProtocolError::TooLong(len),
        ));
    }
    buf.resize(len, 0);
    reader.read_exact(buf)
}

/// Appends `payload` to `out` behind its u32 big-endian length.
pub fn frame_into(out: &mut Vec<u8>, payload: &[u8]) {
    debug_assert!(payload.len() <= MAX_PAYLOAD);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
}

/// Splits a server payload into its message type and fixed fields.
pub fn parse(payload: &[u8]) -> Result<Message<'_>, ProtocolError> {
    let Some(&kind) = payload.first() else {
        return Err(ProtocolError::Empty);
    };
    let need = match kind {
        MSG_INFO | MSG_CURSOR => 5,
        MSG_TILE => 9,
        MSG_LOGIN_CHALLENGE => 5 + 2 * LOGIN_SALT_LEN,
        MSG_LOGIN_OK => 1,
        MSG_LOGIN_FAIL => 2,
        MSG_AUDIO_START => 6,
        MSG_AUDIO | MSG_AUDIO_STOP => 1,
        MSG_CAPTURE => 2,
        _ => return Ok(Message::Other(kind)),
    };
    if payload.len() < need {
        return Err(ProtocolError::Truncated(kind));
    }
    Ok(match kind {
        MSG_INFO => Message::Info {
            width: be16(payload, 1),
            height: be16(payload, 3),
        },
        MSG_CURSOR => Message::Cursor {
            x: be16(payload, 1),
            y: be16(payload, 3),
        },
        MSG_LOGIN_CHALLENGE => {
            let mut salt = [0; LOGIN_SALT_LEN];
            let mut nonce = [0; LOGIN_SALT_LEN];
            salt.copy_from_slice(&payload[5..5 + LOGIN_SALT_LEN]);
            nonce.copy_from_slice(&payload[5 + LOGIN_SALT_LEN..need]);
            Message::Challenge(Challenge {
                iterations: u32::from_be_bytes([payload[1], payload[2], payload[3], payload[4]]),
                salt,
                nonce,
            })
        }
        MSG_LOGIN_OK => Message::LoginOk(&payload[1..]),
        MSG_LOGIN_FAIL => Message::LoginFail(payload[1]),
        MSG_AUDIO_START => Message::AudioStart {
            rate: u32::from_be_bytes([payload[1], payload[2], payload[3], payload[4]]),
            channels: payload[5],
        },
        MSG_AUDIO => Message::Audio(&payload[1..]),
        MSG_AUDIO_STOP => Message::AudioStop,
        MSG_CAPTURE => Message::Capture(payload[1] != 0),
        _ => Message::Tile(Tile {
            x: be16(payload, 1),
            y: be16(payload, 3),
            w: be16(payload, 5),
            h: be16(payload, 7),
            runs: &payload[9..],
        }),
    })
}

impl Tile<'_> {
    /// The rectangle the tile claims, before clipping to the screen.
    pub fn rect(&self) -> Rect {
        Rect {
            x: self.x as usize,
            y: self.y as usize,
            w: self.w as usize,
            h: self.h as usize,
        }
    }
}

/// The client's copy of the screen as `0x00RRGGBB` pixels, row-major.
#[derive(Debug, Default)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
}

impl Frame {
    /// An empty frame that has not seen INFO yet.
    pub const fn new() -> Frame {
        Frame {
            width: 0,
            height: 0,
            pixels: Vec::new(),
        }
    }

    /// Sets the screen size, clearing the pixels when it changes; returns whether it changed.
    pub fn resize(&mut self, width: usize, height: usize) -> bool {
        if width == self.width && height == self.height && self.pixels.len() == width * height {
            return false;
        }
        self.width = width;
        self.height = height;
        self.pixels = vec![0; width * height];
        true
    }

    /// Decodes the tile's runs into the pixels, clipping at the screen edge, and returns the clipped rectangle.
    pub fn apply_tile(&mut self, tile: &Tile<'_>) -> Result<Rect, ProtocolError> {
        let w = tile.w as usize;
        let h = tile.h as usize;
        let (runs, rest) = tile.runs.as_chunks::<5>();
        if !rest.is_empty() {
            return Err(ProtocolError::PartialRun);
        }
        let actual: usize = runs.iter().map(|run| be16(run, 0) as usize).sum();
        if actual != w * h {
            return Err(ProtocolError::RunCoverage {
                expected: w * h,
                actual,
            });
        }
        let x0 = tile.x as usize;
        let y0 = tile.y as usize;
        let (mut col, mut row) = (0usize, 0usize);
        for run in runs {
            let mut count = be16(run, 0) as usize;
            let color = (run[2] as u32) << 16 | (run[3] as u32) << 8 | run[4] as u32;
            while count > 0 {
                let span = count.min(w - col);
                let py = y0 + row;
                if py < self.height {
                    let start = (x0 + col).min(self.width);
                    let end = (x0 + col + span).min(self.width);
                    let base = py * self.width;
                    self.pixels[base + start..base + end].fill(color);
                }
                col += span;
                count -= span;
                if col == w {
                    col = 0;
                    row += 1;
                }
            }
        }
        Ok(clip(tile.rect(), self.width, self.height))
    }
}

/// Clips a rectangle to a screen of the given size.
pub fn clip(r: Rect, width: usize, height: usize) -> Rect {
    let x = r.x.min(width);
    let y = r.y.min(height);
    Rect {
        x,
        y,
        w: (r.x + r.w).min(width) - x,
        h: (r.y + r.h).min(height) - y,
    }
}

/// Which screen tiles have been received at least once, on the server's 32-pixel grid.
#[derive(Debug)]
pub struct Coverage {
    width: usize,
    height: usize,
    tiles_x: usize,
    flags: Vec<bool>,
    covered: usize,
}

impl Coverage {
    /// A grid for a screen of the given size with no tile covered.
    pub fn new(width: usize, height: usize) -> Coverage {
        let tiles_x = width.div_ceil(TILE_SIZE);
        let tiles_y = height.div_ceil(TILE_SIZE);
        Coverage {
            width,
            height,
            tiles_x,
            flags: vec![false; tiles_x * tiles_y],
            covered: 0,
        }
    }

    /// Marks every grid tile that the rectangle covers completely within the screen.
    pub fn mark(&mut self, r: Rect) {
        let r = clip(r, self.width, self.height);
        if r.w == 0 || r.h == 0 {
            return;
        }
        for ty in r.y / TILE_SIZE..(r.y + r.h).div_ceil(TILE_SIZE) {
            for tx in r.x / TILE_SIZE..(r.x + r.w).div_ceil(TILE_SIZE) {
                let cell = clip(
                    Rect {
                        x: tx * TILE_SIZE,
                        y: ty * TILE_SIZE,
                        w: TILE_SIZE,
                        h: TILE_SIZE,
                    },
                    self.width,
                    self.height,
                );
                let inside = cell.x >= r.x
                    && cell.y >= r.y
                    && cell.x + cell.w <= r.x + r.w
                    && cell.y + cell.h <= r.y + r.h;
                let flag = &mut self.flags[ty * self.tiles_x + tx];
                if inside && !*flag {
                    *flag = true;
                    self.covered += 1;
                }
            }
        }
    }

    /// Number of grid tiles received at least once.
    pub fn covered(&self) -> usize {
        self.covered
    }

    /// Number of grid tiles on the screen.
    pub fn total(&self) -> usize {
        self.flags.len()
    }

    /// Whether every grid tile has been received.
    pub fn complete(&self) -> bool {
        self.covered == self.flags.len()
    }
}

/// KEY payload for one terminal input byte.
pub fn key(byte: u8) -> [u8; 2] {
    [MSG_KEY, byte]
}

/// KEYCODE payload: a scan code of set 1 with 0x100 for an extended key, and whether it went down.
pub fn keycode(code: u16, down: bool) -> [u8; 4] {
    let [h, l] = code.to_be_bytes();
    [MSG_KEYCODE, h, l, down as u8]
}

/// The scan code of a key message's lParam: bits 16 to 23, with 0x100 when bit 24 marks an extended key; 0 for none.
pub fn scan_code(lparam: isize) -> u16 {
    let sc = ((lparam >> 16) & 0xFF) as u16;
    if sc == 0 {
        return 0;
    }
    sc | ((((lparam >> 24) & 1) as u16) << 8)
}

/// MOUSE payload for a pointer position in screen pixels and the button bits.
pub fn mouse(x: u16, y: u16, buttons: u8) -> [u8; 6] {
    let [xh, xl] = x.to_be_bytes();
    let [yh, yl] = y.to_be_bytes();
    [MSG_MOUSE, xh, xl, yh, yl, buttons]
}

/// MOUSE_REL payload: the travel in desktop pixels, clamped to 16 bits, and the buttons.
pub fn mouse_rel(dx: i32, dy: i32, buttons: u8) -> [u8; 6] {
    let [xh, xl] = (dx.clamp(-32768, 32767) as i16).to_be_bytes();
    let [yh, yl] = (dy.clamp(-32768, 32767) as i16).to_be_bytes();
    [MSG_MOUSE_REL, xh, xl, yh, yl, buttons]
}

/// REFRESH payload.
pub fn refresh() -> [u8; 1] {
    [MSG_REFRESH]
}

/// LOGIN_USER payload for a user name.
pub fn login_user(name: &str) -> Vec<u8> {
    let mut p = vec![MSG_LOGIN_USER];
    p.extend_from_slice(name.as_bytes());
    p
}

/// LOGIN_PROOF payload: HMAC-SHA256 under the PBKDF2 hash over the nonce and `LOGIN_LABEL`.
pub fn login_proof(hash: &[u8; 32], nonce: &[u8; LOGIN_SALT_LEN]) -> [u8; 33] {
    let mut data = nonce.to_vec();
    data.extend_from_slice(LOGIN_LABEL);
    let mut p = [0u8; 33];
    p[0] = MSG_LOGIN_PROOF;
    p[1..].copy_from_slice(&crate::crypto::hmac_sha256(hash, &data));
    p
}

/// The user-facing text of a LOGIN_FAIL reason.
pub fn login_fail_text(reason: u8) -> &'static str {
    match reason {
        LOGIN_BUSY => "the desktop belongs to another user",
        LOGIN_DENIED => "wrong user or password",
        LOGIN_ENDED => "logout ended the session",
        LOGIN_TAKEN => "the local screen took the desktop",
        _ => "the server refused the login",
    }
}

/// An arrow key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrow {
    Up,
    Down,
    Right,
    Left,
}

/// The terminal bytes of an arrow key: ESC, `[`, then `A`..`D`, or `ESC [ 1 ; 2 A` and the like with the xterm modifier code when Shift or Ctrl is held.
pub fn arrow_bytes(arrow: Arrow, shift: bool, ctrl: bool) -> Vec<u8> {
    let last = match arrow {
        Arrow::Up => b'A',
        Arrow::Down => b'B',
        Arrow::Right => b'C',
        Arrow::Left => b'D',
    };
    let modifier = 1 + u8::from(shift) + 4 * u8::from(ctrl);
    if modifier > 1 {
        return vec![27, b'[', b'1', b';', b'0' + modifier, last];
    }
    vec![27, b'[', last]
}

/// The terminal bytes of Shift+Tab as xterm sends them, `ESC [ Z`.
pub fn back_tab_bytes() -> [u8; 3] {
    [27, b'[', b'Z']
}

/// WHEEL payload for a number of notches.
pub fn wheel(notches: i8) -> [u8; 2] {
    [MSG_WHEEL, notches as u8]
}

/// The navigation keys that have terminal sequences of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavKey {
    Home,
    End,
    PageUp,
    PageDown,
    Delete,
    Insert,
}

/// The terminal bytes of a navigation key, with the xterm modifier code when Shift or Ctrl is held:
/// `ESC [ H`, `ESC [ 1 ; 5 H`, `ESC [ 5 ~`, `ESC [ 5 ; 2 ~` and the like.
pub fn nav_bytes(key: NavKey, shift: bool, ctrl: bool) -> Vec<u8> {
    let modifier = 1 + u8::from(shift) + 4 * u8::from(ctrl);
    let mut bytes = vec![27, b'['];
    match key {
        NavKey::Home | NavKey::End => {
            if modifier > 1 {
                bytes.extend_from_slice(&[b'1', b';', b'0' + modifier]);
            }
            bytes.push(if key == NavKey::Home { b'H' } else { b'F' });
        }
        NavKey::PageUp | NavKey::PageDown | NavKey::Delete | NavKey::Insert => {
            bytes.push(match key {
                NavKey::PageUp => b'5',
                NavKey::PageDown => b'6',
                NavKey::Insert => b'2',
                _ => b'3',
            });
            if modifier > 1 && key != NavKey::Delete {
                bytes.extend_from_slice(&[b';', b'0' + modifier]);
            }
            bytes.push(b'~');
        }
    }
    bytes
}

/// The terminal bytes of a function key F1 to F11 as xterm sends them, `ESC [ 11 ~` to `ESC [ 23 ~`, with the modifier code for Shift or Ctrl.
pub fn fn_bytes(number: u8, shift: bool, ctrl: bool) -> Option<Vec<u8>> {
    let num = match number {
        1..=5 => 10 + number,
        6..=10 => 11 + number,
        11 => 23,
        _ => return None,
    };
    let modifier = 1 + u8::from(shift) + 4 * u8::from(ctrl);
    let mut bytes = vec![27, b'[', b'0' + num / 10, b'0' + num % 10];
    if modifier > 1 {
        bytes.extend_from_slice(&[b';', b'0' + modifier]);
    }
    bytes.push(b'~');
    Some(bytes)
}

/// The terminal bytes of Ctrl+Alt+F9 as xterm sends them, `ESC [ 20 ; 7 ~`, which open the emergency shell.
pub fn emergency_bytes() -> [u8; 7] {
    [27, b'[', b'2', b'0', b';', b'7', b'~']
}

/// Maps a translated character code to terminal bytes: printable ASCII, Escape and the control codes 1..26 as one byte, Latin-1 letters and signs from U+00A0 as UTF-8; anything else gives none.
pub fn char_to_keys(code: u32) -> Vec<u8> {
    match code {
        1..=26 | 27 | 32..=126 => vec![code as u8],
        0xa0..=0xff => vec![0xc0 | (code >> 6) as u8, 0x80 | (code & 0x3f) as u8],
        _ => Vec::new(),
    }
}

/// Scales a client-area point to a framebuffer pixel so that both edges map to edges, clamping to the screen.
pub fn map_point(
    cx: i32,
    cy: i32,
    client_w: i32,
    client_h: i32,
    fb_w: usize,
    fb_h: usize,
) -> Option<(u16, u16)> {
    if client_w <= 0 || client_h <= 0 || fb_w == 0 || fb_h == 0 {
        return None;
    }
    let scale = |c: i32, client: i32, fb: usize| -> u16 {
        let c = c.clamp(0, client - 1) as u64;
        let span = (client as u64 - 1).max(1);
        (c * (fb as u64 - 1) / span).min(u16::MAX as u64) as u16
    };
    Some((scale(cx, client_w, fb_w), scale(cy, client_h, fb_h)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile_payload(x: u16, y: u16, w: u16, h: u16, runs: &[(u16, [u8; 3])]) -> Vec<u8> {
        let mut p = vec![MSG_TILE];
        for v in [x, y, w, h] {
            p.extend_from_slice(&v.to_be_bytes());
        }
        for (count, rgb) in runs {
            p.extend_from_slice(&count.to_be_bytes());
            p.extend_from_slice(rgb);
        }
        p
    }

    #[test]
    fn relative_travel_and_capture() {
        assert_eq!(mouse_rel(-2, 3, 1), [MSG_MOUSE_REL, 0xFF, 0xFE, 0x00, 0x03, 1]);
        assert_eq!(mouse_rel(40000, -40000, 0), [MSG_MOUSE_REL, 0x7F, 0xFF, 0x80, 0x00, 0]);
        assert!(matches!(parse(&[MSG_CAPTURE, 1]), Ok(Message::Capture(true))));
        assert!(matches!(parse(&[MSG_CAPTURE, 0]), Ok(Message::Capture(false))));
        assert!(parse(&[MSG_CAPTURE]).is_err());
    }

    #[test]
    fn scan_codes_carry_the_extended_bit() {
        // A plain A key: scan code 0x1E in bits 16 to 23, no extended bit.
        assert_eq!(scan_code(0x001E_0001), 0x1E);
        // The arrow up of the arrow block is extended: 0x48 with bit 24.
        assert_eq!(scan_code(0x0148_0001), 0x148);
        assert_eq!(scan_code(0x0000_0001), 0);
        assert_eq!(keycode(0x148, true), [MSG_KEYCODE, 0x01, 0x48, 1]);
        assert_eq!(keycode(0x1D, false), [MSG_KEYCODE, 0x00, 0x1D, 0]);
    }

    #[test]
    fn framing_round_trip() {
        let mut wire = Vec::new();
        frame_into(&mut wire, &[MSG_INFO, 0x04, 0x00, 0x03, 0x00]);
        frame_into(&mut wire, &refresh());
        assert_eq!(&wire[..4], &[0, 0, 0, 5]);
        let mut reader = &wire[..];
        let mut buf = Vec::new();
        read_message(&mut reader, &mut buf).unwrap();
        assert_eq!(
            parse(&buf).unwrap(),
            Message::Info {
                width: 1024,
                height: 768
            }
        );
        read_message(&mut reader, &mut buf).unwrap();
        assert_eq!(buf, [MSG_REFRESH]);
        let err = read_message(&mut reader, &mut buf).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn navigation_keys_and_wheel() {
        assert_eq!(nav_bytes(NavKey::Home, false, false), [27, b'[', b'H']);
        assert_eq!(nav_bytes(NavKey::End, false, true), [27, b'[', b'1', b';', b'5', b'F']);
        assert_eq!(nav_bytes(NavKey::PageUp, true, false), [27, b'[', b'5', b';', b'2', b'~']);
        assert_eq!(nav_bytes(NavKey::PageDown, false, false), [27, b'[', b'6', b'~']);
        assert_eq!(nav_bytes(NavKey::Delete, true, true), [27, b'[', b'3', b'~']);
        assert_eq!(nav_bytes(NavKey::Insert, true, false), [27, b'[', b'2', b';', b'2', b'~']);
        assert_eq!(nav_bytes(NavKey::Insert, false, false), [27, b'[', b'2', b'~']);
        assert_eq!(fn_bytes(1, false, false).unwrap(), [27, b'[', b'1', b'1', b'~']);
        assert_eq!(fn_bytes(5, true, false).unwrap(), [27, b'[', b'1', b'5', b';', b'2', b'~']);
        assert_eq!(fn_bytes(6, false, true).unwrap(), [27, b'[', b'1', b'7', b';', b'5', b'~']);
        assert_eq!(fn_bytes(10, false, false).unwrap(), [27, b'[', b'2', b'1', b'~']);
        assert_eq!(fn_bytes(11, false, false).unwrap(), [27, b'[', b'2', b'3', b'~']);
        assert_eq!(fn_bytes(12, false, false), None);
        assert_eq!(wheel(-1), [MSG_WHEEL, 0xFF]);
        assert_eq!(wheel(3), [MSG_WHEEL, 3]);
    }

    #[test]
    fn audio_messages() {
        assert_eq!(
            parse(&[MSG_AUDIO_START, 0, 0, 0xBB, 0x80, 2]).unwrap(),
            Message::AudioStart {
                rate: 48000,
                channels: 2
            }
        );
        assert_eq!(
            parse(&[MSG_AUDIO_START, 0, 0, 0xBB, 0x80]),
            Err(ProtocolError::Truncated(MSG_AUDIO_START))
        );
        assert_eq!(
            parse(&[MSG_AUDIO, 1, 2, 3, 4]).unwrap(),
            Message::Audio(&[1, 2, 3, 4])
        );
        assert_eq!(parse(&[MSG_AUDIO]).unwrap(), Message::Audio(&[]));
        assert_eq!(parse(&[MSG_AUDIO_STOP]).unwrap(), Message::AudioStop);
    }

    #[test]
    fn oversized_message_is_rejected() {
        let wire = 65536u32.to_be_bytes();
        let mut buf = Vec::new();
        let err = read_message(&mut &wire[..], &mut buf).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        let mut ok = 65535u32.to_be_bytes().to_vec();
        ok.resize(4 + 65535, 7);
        read_message(&mut &ok[..], &mut buf).unwrap();
        assert_eq!(buf.len(), 65535);
    }

    #[test]
    fn parse_rejects_short_messages() {
        assert_eq!(parse(&[]), Err(ProtocolError::Empty));
        assert_eq!(
            parse(&[MSG_INFO, 0, 1]),
            Err(ProtocolError::Truncated(MSG_INFO))
        );
        assert_eq!(
            parse(&[MSG_TILE, 0, 0, 0, 0, 0, 1, 0]),
            Err(ProtocolError::Truncated(MSG_TILE))
        );
        assert_eq!(
            parse(&[MSG_CURSOR, 0, 10, 0, 20]).unwrap(),
            Message::Cursor { x: 10, y: 20 }
        );
        assert_eq!(parse(&[0x7f, 1, 2]).unwrap(), Message::Other(0x7f));
        assert_eq!(
            parse(&[MSG_LOGIN_CHALLENGE, 0, 0, 1]),
            Err(ProtocolError::Truncated(MSG_LOGIN_CHALLENGE))
        );
        assert_eq!(
            parse(&[MSG_LOGIN_FAIL]),
            Err(ProtocolError::Truncated(MSG_LOGIN_FAIL))
        );
    }

    #[test]
    fn login_messages() {
        let mut challenge = vec![MSG_LOGIN_CHALLENGE, 0, 0, 0x03, 0xe8];
        challenge.extend(0..16u8);
        challenge.extend(16..32u8);
        let Message::Challenge(c) = parse(&challenge).unwrap() else {
            panic!("not a challenge")
        };
        assert_eq!(c.iterations, 1000);
        assert_eq!(c.salt[15], 15);
        assert_eq!(c.nonce[0], 16);
        assert_eq!(
            parse(&[MSG_LOGIN_OK, b't', b'a', b'm']).unwrap(),
            Message::LoginOk(b"tam")
        );
        assert_eq!(
            parse(&[MSG_LOGIN_FAIL, LOGIN_BUSY]).unwrap(),
            Message::LoginFail(LOGIN_BUSY)
        );
        assert_eq!(
            parse(&[MSG_LOGIN_FAIL, LOGIN_ENDED]).unwrap(),
            Message::LoginFail(LOGIN_ENDED)
        );
        assert_eq!(login_user("ann"), [MSG_LOGIN_USER, b'a', b'n', b'n']);
        let mut hash = [0u8; 32];
        crate::crypto::pbkdf2_sha256(b"secret password", &c.salt, c.iterations, &mut hash);
        let proof = login_proof(&hash, &c.nonce);
        assert_eq!(proof[0], MSG_LOGIN_PROOF);
        assert_eq!(
            proof[1..5],
            [0xfd, 0xe4, 0x5a, 0xc1],
            "matches the vector from Python's hashlib and hmac"
        );
        assert_eq!(login_fail_text(LOGIN_DENIED), "wrong user or password");
    }

    #[test]
    fn tile_runs_span_rows() {
        let mut frame = Frame::new();
        frame.resize(4, 3);
        let payload = tile_payload(1, 1, 3, 2, &[(4, [0x11, 0x22, 0x33]), (2, [0xff, 0, 0x80])]);
        let Message::Tile(tile) = parse(&payload).unwrap() else {
            panic!("not a tile")
        };
        let rect = frame.apply_tile(&tile).unwrap();
        assert_eq!(
            rect,
            Rect {
                x: 1,
                y: 1,
                w: 3,
                h: 2
            }
        );
        let a = 0x112233;
        let b = 0xff0080;
        assert_eq!(frame.pixels, vec![0, 0, 0, 0, 0, a, a, a, 0, a, b, b]);
    }

    #[test]
    fn tile_is_clipped_at_the_screen_edge() {
        let mut frame = Frame::new();
        frame.resize(3, 2);
        let payload = tile_payload(2, 1, 2, 2, &[(4, [0, 0, 9])]);
        let Message::Tile(tile) = parse(&payload).unwrap() else {
            panic!("not a tile")
        };
        let rect = frame.apply_tile(&tile).unwrap();
        assert_eq!(
            rect,
            Rect {
                x: 2,
                y: 1,
                w: 1,
                h: 1
            }
        );
        assert_eq!(frame.pixels, vec![0, 0, 0, 0, 0, 9]);
    }

    #[test]
    fn malformed_runs_are_rejected() {
        let mut frame = Frame::new();
        frame.resize(8, 8);
        let short = tile_payload(0, 0, 2, 2, &[(3, [1, 2, 3])]);
        let Message::Tile(tile) = parse(&short).unwrap() else {
            panic!("not a tile")
        };
        assert_eq!(
            frame.apply_tile(&tile),
            Err(ProtocolError::RunCoverage {
                expected: 4,
                actual: 3
            })
        );
        let mut partial = tile_payload(0, 0, 1, 1, &[(1, [1, 2, 3])]);
        partial.push(0);
        let Message::Tile(tile) = parse(&partial).unwrap() else {
            panic!("not a tile")
        };
        assert_eq!(frame.apply_tile(&tile), Err(ProtocolError::PartialRun));
        assert!(frame.pixels.iter().all(|&p| p == 0));
    }

    #[test]
    fn resize_keeps_pixels_when_unchanged() {
        let mut frame = Frame::new();
        assert!(frame.resize(2, 2));
        frame.pixels[3] = 5;
        assert!(!frame.resize(2, 2));
        assert_eq!(frame.pixels[3], 5);
        assert!(frame.resize(3, 2));
        assert_eq!(frame.pixels, vec![0; 6]);
    }

    #[test]
    fn coverage_counts_whole_tiles() {
        let mut cov = Coverage::new(70, 40);
        assert_eq!(cov.total(), 3 * 2);
        cov.mark(Rect {
            x: 0,
            y: 0,
            w: 32,
            h: 32,
        });
        cov.mark(Rect {
            x: 0,
            y: 0,
            w: 32,
            h: 32,
        });
        assert_eq!(cov.covered(), 1);
        cov.mark(Rect {
            x: 64,
            y: 32,
            w: 6,
            h: 8,
        });
        assert_eq!(cov.covered(), 2);
        cov.mark(Rect {
            x: 32,
            y: 0,
            w: 16,
            h: 32,
        });
        assert_eq!(cov.covered(), 2);
        cov.mark(Rect {
            x: 32,
            y: 0,
            w: 38,
            h: 40,
        });
        cov.mark(Rect {
            x: 0,
            y: 32,
            w: 32,
            h: 8,
        });
        assert!(cov.complete());
        assert_eq!(cov.covered(), 6);
    }

    #[test]
    fn input_messages_encode() {
        assert_eq!(key(b'a'), [0x10, 0x61]);
        assert_eq!(
            mouse(1023, 767, BUTTON_LEFT | BUTTON_MIDDLE),
            [0x11, 0x03, 0xff, 0x02, 0xff, 5]
        );
        assert_eq!(refresh(), [0x12]);
        assert_eq!(arrow_bytes(Arrow::Up, false, false), [27, 91, 65]);
        assert_eq!(arrow_bytes(Arrow::Left, false, false), [27, 91, 68]);
        assert_eq!(arrow_bytes(Arrow::Right, true, false), [27, 91, b'1', b';', b'2', 67]);
        assert_eq!(arrow_bytes(Arrow::Down, true, true), [27, 91, b'1', b';', b'6', 66]);
        assert_eq!(back_tab_bytes(), [27, 91, b'Z']);
        let mut wire = Vec::new();
        frame_into(&mut wire, &key(13));
        assert_eq!(wire, [0, 0, 0, 2, 0x10, 13]);
    }

    #[test]
    fn characters_map_to_terminal_bytes() {
        assert_eq!(char_to_keys('a' as u32), vec![b'a']);
        assert_eq!(char_to_keys('~' as u32), vec![b'~']);
        assert_eq!(char_to_keys(13), vec![13]);
        assert_eq!(char_to_keys(8), vec![8]);
        assert_eq!(char_to_keys(9), vec![9]);
        assert_eq!(char_to_keys(27), vec![27]);
        assert_eq!(char_to_keys(3), vec![3]);
        assert!(char_to_keys(0).is_empty());
        assert!(char_to_keys(127).is_empty());
        assert!(char_to_keys(0x9f).is_empty());
        assert_eq!(char_to_keys(0xe4), vec![0xc3, 0xa4]);
        assert_eq!(char_to_keys(0xdf), vec![0xc3, 0x9f]);
        assert!(char_to_keys(0x20ac).is_empty());
    }

    #[test]
    fn points_scale_to_the_framebuffer() {
        assert_eq!(map_point(0, 0, 2048, 1536, 1024, 768), Some((0, 0)));
        assert_eq!(
            map_point(2047, 1535, 2048, 1536, 1024, 768),
            Some((1023, 767))
        );
        assert_eq!(
            map_point(1024, 768, 2048, 1536, 1024, 768),
            Some((511, 383))
        );
        assert_eq!(map_point(300, 200, 1024, 768, 1024, 768), Some((300, 200)));
        assert_eq!(map_point(5, 5, 1, 1, 1024, 768), Some((0, 0)));
        assert_eq!(map_point(-5, 9999, 512, 384, 1024, 768), Some((0, 767)));
        assert_eq!(map_point(10, 10, 0, 384, 1024, 768), None);
        assert_eq!(map_point(10, 10, 512, 384, 0, 0), None);
    }
}
