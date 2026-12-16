//! Sound of AUDIO_START, AUDIO and AUDIO_STOP played through winmm's waveOut.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr::{addr_of, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};

/// Milliseconds gathered after a start or an underrun before the first write.
const PREBUFFER_MS: usize = 100;
/// Milliseconds of sound the viewer holds at most; pieces beyond it are dropped, so the sound stays close to the picture.
const CAP_MS: usize = 300;
/// Bytes of one sample of one channel.
const SAMPLE_BYTES: usize = 2;

/// Pre-buffer and cap accounting for one sound, without a device.
#[derive(Debug)]
pub struct Pacer {
    align: usize,
    prebuffer: usize,
    cap: usize,
    pending: Vec<u8>,
    queued: usize,
    primed: bool,
    dropped: usize,
}

impl Pacer {
    /// A pacer for `rate` samples per second of `channels` 16-bit channels.
    pub fn new(rate: u32, channels: u8) -> Pacer {
        let align = SAMPLE_BYTES * channels.max(1) as usize;
        let per_sec = rate as usize * align;
        let round = |bytes: usize| (bytes / align).max(1) * align;
        Pacer {
            align,
            prebuffer: round(per_sec * PREBUFFER_MS / 1000),
            cap: round(per_sec * CAP_MS / 1000),
            pending: Vec::new(),
            queued: 0,
            primed: false,
            dropped: 0,
        }
    }

    /// Takes a piece and returns whole frames ready for the device, or `None` while gathering.
    pub fn push(&mut self, data: &[u8]) -> Option<Vec<u8>> {
        if self.queued + self.pending.len() + data.len() > self.cap {
            self.dropped += data.len();
            return None;
        }
        self.pending.extend_from_slice(data);
        if !self.primed && self.pending.len() >= self.prebuffer {
            self.primed = true;
        }
        if !self.primed {
            return None;
        }
        let whole = self.pending.len() / self.align * self.align;
        if whole == 0 {
            return None;
        }
        let rest = self.pending.split_off(whole);
        let chunk = std::mem::replace(&mut self.pending, rest);
        self.queued += chunk.len();
        Some(chunk)
    }

    /// Notes that the device finished a written chunk of `len` bytes; an empty device gathers again.
    pub fn finished(&mut self, len: usize) {
        self.queued = self.queued.saturating_sub(len);
        if self.queued == 0 {
            self.primed = false;
        }
    }

    /// Bytes written to the device and not yet finished.
    #[cfg(test)]
    pub fn queued(&self) -> usize {
        self.queued
    }

    /// Bytes dropped because the cap was reached.
    #[cfg(test)]
    pub fn dropped(&self) -> usize {
        self.dropped
    }
}

/// Removes the finished entries at the front of `queue` in order, stopping at the first unfinished one.
pub fn reap_front<T>(queue: &mut VecDeque<T>, mut done: impl FnMut(&T) -> bool) -> Vec<T> {
    let mut out = Vec::new();
    while queue.front().is_some_and(&mut done) {
        out.extend(queue.pop_front());
    }
    out
}

type Hwaveout = *mut c_void;

const WAVE_MAPPER: u32 = u32::MAX;
const WAVE_FORMAT_PCM: u16 = 1;
const CALLBACK_NULL: u32 = 0;
const WHDR_DONE: u32 = 1;
const MMSYSERR_NOERROR: u32 = 0;

#[repr(C, packed(1))]
struct WaveFormatEx {
    format_tag: u16,
    channels: u16,
    samples_per_sec: u32,
    avg_bytes_per_sec: u32,
    block_align: u16,
    bits_per_sample: u16,
    cb_size: u16,
}

#[repr(C)]
struct WaveHdr {
    data: *mut u8,
    buffer_length: u32,
    bytes_recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut WaveHdr,
    reserved: usize,
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn waveOutOpen(
        out: *mut Hwaveout,
        device: u32,
        format: *const WaveFormatEx,
        callback: usize,
        instance: usize,
        flags: u32,
    ) -> u32;
    fn waveOutPrepareHeader(out: Hwaveout, hdr: *mut WaveHdr, size: u32) -> u32;
    fn waveOutUnprepareHeader(out: Hwaveout, hdr: *mut WaveHdr, size: u32) -> u32;
    fn waveOutWrite(out: Hwaveout, hdr: *mut WaveHdr, size: u32) -> u32;
    fn waveOutReset(out: Hwaveout) -> u32;
    fn waveOutClose(out: Hwaveout) -> u32;
}

/// A written chunk whose header and samples stay at one heap address until the device is done.
struct Block {
    hdr: WaveHdr,
    data: Vec<u8>,
}

impl Block {
    fn done(&self) -> bool {
        // SAFETY: the device sets the flag from another thread, so it is read without caching.
        unsafe { std::ptr::read_volatile(addr_of!(self.hdr.flags)) & WHDR_DONE != 0 }
    }
}

const HDR_SIZE: u32 = size_of::<WaveHdr>() as u32;

/// Whether a failed open was already reported, so that reconnects do not repeat it.
static OPEN_FAILED: AtomicBool = AtomicBool::new(false);

/// One sound at a time on the default output device.
pub struct Player {
    out: Hwaveout,
    pacer: Option<Pacer>,
    blocks: VecDeque<Box<Block>>,
}

// SAFETY: the waveOut handle may be used from any thread, and the player is used by one at a time.
unsafe impl Send for Player {}

impl Player {
    /// A player with no sound running; nothing is opened yet.
    pub fn new() -> Player {
        Player {
            out: null_mut(),
            pacer: None,
            blocks: VecDeque::new(),
        }
    }

    /// Stops any running sound and opens the device for `rate` and `channels`; without a device the sound is ignored.
    pub fn start(&mut self, rate: u32, channels: u8) {
        self.stop();
        if rate == 0 || channels == 0 {
            return;
        }
        let align = SAMPLE_BYTES as u16 * channels as u16;
        let format = WaveFormatEx {
            format_tag: WAVE_FORMAT_PCM,
            channels: channels as u16,
            samples_per_sec: rate,
            avg_bytes_per_sec: rate.saturating_mul(align as u32),
            block_align: align,
            bits_per_sample: 16,
            cb_size: 0,
        };
        let mut out: Hwaveout = null_mut();
        // SAFETY: `out` and `format` are valid for the call, and CALLBACK_NULL needs no callback.
        let err = unsafe { waveOutOpen(&mut out, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
        if err != MMSYSERR_NOERROR || out.is_null() {
            if !OPEN_FAILED.swap(true, Ordering::Relaxed) {
                eprintln!("tamxos-view: no sound: waveOutOpen failed with {err}");
            }
            return;
        }
        self.out = out;
        self.pacer = Some(Pacer::new(rate, channels));
    }

    /// Queues a piece of samples for the running sound.
    pub fn feed(&mut self, data: &[u8]) {
        if self.out.is_null() {
            return;
        }
        self.reap();
        let Some(chunk) = self.pacer.as_mut().and_then(|p| p.push(data)) else {
            return;
        };
        self.write(chunk);
    }

    /// Ends the running sound at once and closes the device.
    pub fn stop(&mut self) {
        if self.out.is_null() {
            return;
        }
        // SAFETY: the handle is open; reset marks every header done, so each may be unprepared before the close.
        unsafe {
            waveOutReset(self.out);
            for block in self.blocks.iter_mut() {
                waveOutUnprepareHeader(self.out, &mut block.hdr, HDR_SIZE);
            }
            waveOutClose(self.out);
        }
        self.blocks.clear();
        self.out = null_mut();
        self.pacer = None;
    }

    fn write(&mut self, data: Vec<u8>) {
        let len = data.len();
        let mut block = Box::new(Block {
            hdr: WaveHdr {
                data: null_mut(),
                buffer_length: len as u32,
                bytes_recorded: 0,
                user: 0,
                flags: 0,
                loops: 0,
                next: null_mut(),
                reserved: 0,
            },
            data,
        });
        block.hdr.data = block.data.as_mut_ptr();
        // SAFETY: the header and its samples live in the box, which stays in `blocks` until the device is done.
        let ok = unsafe {
            waveOutPrepareHeader(self.out, &mut block.hdr, HDR_SIZE) == MMSYSERR_NOERROR
                && if waveOutWrite(self.out, &mut block.hdr, HDR_SIZE) == MMSYSERR_NOERROR {
                    true
                } else {
                    waveOutUnprepareHeader(self.out, &mut block.hdr, HDR_SIZE);
                    false
                }
        };
        if ok {
            self.blocks.push_back(block);
        } else if let Some(p) = self.pacer.as_mut() {
            p.finished(len);
        }
    }

    fn reap(&mut self) {
        for mut block in reap_front(&mut self.blocks, |b| b.done()) {
            // SAFETY: the device is done with the header, so it may be unprepared and freed.
            unsafe { waveOutUnprepareHeader(self.out, &mut block.hdr, HDR_SIZE) };
            if let Some(p) = self.pacer.as_mut() {
                p.finished(block.data.len());
            }
        }
    }
}

impl Default for Player {
    fn default() -> Self {
        Player::new()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gathers_100_ms_before_the_first_write() {
        let mut p = Pacer::new(48000, 2);
        let piece = [0u8; 4096];
        let mut written = 0;
        let mut first = None;
        for i in 0..10 {
            if let Some(chunk) = p.push(&piece) {
                written += chunk.len();
                first.get_or_insert(i);
            }
        }
        assert_eq!(first, Some(4));
        assert_eq!(written, 10 * 4096);
        assert_eq!(p.queued(), written);
    }

    #[test]
    fn writes_only_whole_frames() {
        let mut p = Pacer::new(1000, 2);
        assert_eq!(p.push(&[0; 401]).map(|c| c.len()), Some(400));
        assert_eq!(p.push(&[0; 3]).map(|c| c.len()), Some(4));
        assert_eq!(p.queued(), 404);
    }

    #[test]
    fn drops_pieces_beyond_300_ms() {
        let mut p = Pacer::new(1000, 1);
        assert_eq!(p.push(&[0; 500]).map(|c| c.len()), Some(500));
        assert_eq!(p.push(&[0; 200]), None);
        assert_eq!(p.dropped(), 200);
        assert_eq!(p.push(&[0; 100]).map(|c| c.len()), Some(100));
        p.finished(500);
        assert_eq!(p.push(&[0; 200]).map(|c| c.len()), Some(200));
        assert_eq!(p.queued(), 300);
    }

    #[test]
    fn an_empty_device_gathers_again() {
        let mut p = Pacer::new(1000, 1);
        let chunk = p.push(&[0; 200]).unwrap();
        p.finished(chunk.len());
        assert_eq!(p.push(&[0; 100]), None);
        assert_eq!(p.push(&[0; 100]).map(|c| c.len()), Some(200));
    }

    #[test]
    fn reaps_in_order_up_to_the_first_unfinished() {
        let mut q: VecDeque<(u32, bool)> = [(1, true), (2, true), (3, false), (4, true)].into();
        let reaped = reap_front(&mut q, |e| e.1);
        assert_eq!(reaped, vec![(1, true), (2, true)]);
        assert_eq!(q.len(), 2);
        assert!(reap_front(&mut q, |e| e.1).is_empty());
    }

    #[test]
    #[ignore = "needs a sound device; run with --ignored to hear a short tone"]
    fn plays_a_short_tone() {
        let mut player = Player::new();
        player.start(48000, 2);
        let mut piece = Vec::with_capacity(4096);
        for n in 0..48000 / 2 {
            let v: i16 = if (n / 55) % 2 == 0 { 3000 } else { -3000 };
            piece.extend_from_slice(&v.to_le_bytes());
            piece.extend_from_slice(&v.to_le_bytes());
            if piece.len() == 4096 {
                player.feed(&piece);
                piece.clear();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        player.stop();
    }
}
