//! Android's video decoder (`MediaCodec`) for [`crate::hw_video`], on a thread of its own.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel, sync_channel};
use std::time::{Duration, Instant};

use ndk::media::media_codec::{DequeuedInputBufferResult, DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection};
use ndk::media::media_format::MediaFormat;

use crate::hw_video::{Cmd, Layout, Link, Out, Setup};

/// Samples waiting for the thread at most.
const QUEUE: usize = 4;
/// `BUFFER_FLAG_END_OF_STREAM`.
const END: u32 = 4;
/// `COLOR_FormatYUV420Flexible`: every decoder writes its own 4:2:0 layout and describes it.
const FLEXIBLE: i32 = 0x7F42_0888;
/// Added to the timestamps, which some decoders don't take when negative.
const PTS_BIAS: i64 = 1 << 32;

/// Decode with the phone's video chip from now on where it can.
pub fn register() {
    crate::hw_video::register(spawn);
}

fn spawn(setup: Setup, run: Arc<AtomicU64>) -> Option<Link> {
    let (cmds, rx) = sync_channel(QUEUE);
    let (tx, out) = channel();
    let (opened, ready) = channel();
    // The codec is opened by the thread that uses it: it may not change threads.
    let thread = std::thread::Builder::new().name("video-chip".into()).spawn(move || match open(&setup) {
        Ok(codec) => {
            let _ = opened.send(true);
            if let Err(e) = work(&codec, &setup, &run, &rx, &tx) {
                log::warn!("{}: {e}", setup.mime);
            }
            let _ = codec.stop();
        }
        Err(e) => {
            log::warn!("{}: no hardware decoder: {e}", setup.mime);
            let _ = opened.send(false);
        }
    });
    thread.ok()?;
    ready.recv_timeout(Duration::from_secs(3)).ok()?.then_some(Link { cmds, out })
}

fn open(s: &Setup) -> Result<MediaCodec, String> {
    let codec = MediaCodec::from_decoder_type(s.mime).ok_or("none")?;
    let mut f = MediaFormat::new();
    f.set_str("mime", s.mime);
    f.set_i32("width", i32::try_from(s.width).map_err(|e| e.to_string())?);
    f.set_i32("height", i32::try_from(s.height).map_err(|e| e.to_string())?);
    f.set_i32("color-format", FLEXIBLE);
    // Half a raw picture: more than a compressed one ever takes.
    let largest = (u64::from(s.width) * u64::from(s.height) * 3 / 4).max(1 << 20);
    f.set_i32("max-input-size", i32::try_from(largest).map_err(|e| e.to_string())?);
    for (i, csd) in s.csd.iter().enumerate() {
        f.set_buffer(&format!("csd-{i}"), csd);
    }
    codec.configure(&f, None, MediaCodecDirection::Decoder).map_err(|e| e.to_string())?;
    codec.start().map_err(|e| e.to_string())?;
    log::info!("{} {}x{}: decoding on the video chip", s.mime, s.width, s.height);
    Ok(codec)
}

/// Feed and drain the codec until the other side hangs up.
fn work(codec: &MediaCodec, setup: &Setup, run: &AtomicU64, cmds: &Receiver<Cmd>, out: &Sender<Out>) -> Result<(), String> {
    let (w, h) = (setup.width as usize, setup.height as usize);
    let mut layout: Option<Layout> = None;
    let mut waiting: Option<Cmd> = None;
    // The run the codec works on, and whether it holds samples since its last flush.
    let (mut current, mut fed) = (0u64, false);
    let mut active = Instant::now();
    loop {
        // 1. Everything that is decoded.
        loop {
            // A codec with work and no more input is worth a short wait.
            let wait = Duration::from_millis(if waiting.is_some() { 3 } else { 0 });
            match codec.dequeue_output_buffer(wait).map_err(|e| e.to_string())? {
                DequeuedOutputBufferInfoResult::TryAgainLater => break,
                DequeuedOutputBufferInfoResult::OutputBuffersChanged => {}
                DequeuedOutputBufferInfoResult::OutputFormatChanged => layout = None,
                DequeuedOutputBufferInfoResult::Buffer(b) => {
                    active = Instant::now();
                    let (size, flags, pts) = (b.info().size(), b.info().flags(), b.info().presentation_time_us() - PTS_BIAS);
                    if size > 0 && current == run.load(Ordering::Acquire) {
                        let l = match layout {
                            Some(l) => l,
                            None => *layout.insert(layout_of(codec, setup)?),
                        };
                        let planes = l.planes(b.buffer(), w, h).ok_or("short picture")?;
                        if out.send(Out::Frame { run: current, pts, planes }).is_err() {
                            return Ok(());
                        }
                    }
                    codec.release_output_buffer(b, false).map_err(|e| e.to_string())?;
                    if flags & END != 0 && out.send(Out::Ended { run: current }).is_err() {
                        return Ok(());
                    }
                }
            }
        }
        // 2. The next thing to do.
        if waiting.is_none() {
            // Pictures it still holds come out by themselves; nothing new for a while means idle.
            let nap = if fed && active.elapsed() < Duration::from_millis(300) { Duration::from_millis(2) } else { Duration::from_secs(3600) };
            match cmds.recv_timeout(nap) {
                Ok(c) => {
                    waiting = Some(c);
                    active = Instant::now();
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
        waiting = match waiting.take() {
            None => None,
            Some(Cmd::Reset) => {
                if fed {
                    codec.flush().map_err(|e| e.to_string())?;
                    fed = false;
                }
                current = run.load(Ordering::Acquire);
                None
            }
            // Work from before a seek.
            Some(Cmd::Sample { run: r, .. } | Cmd::End { run: r }) if r != run.load(Ordering::Acquire) => None,
            Some(cmd) => match codec.dequeue_input_buffer(Duration::ZERO).map_err(|e| e.to_string())? {
                DequeuedInputBufferResult::TryAgainLater => Some(cmd),
                DequeuedInputBufferResult::Buffer(mut b) => {
                    fed = true;
                    let (data, pts, flags) = match &cmd {
                        Cmd::Sample { data, pts, .. } => (&data[..], *pts, 0),
                        _ => (&[][..], 0, END),
                    };
                    let to = b.buffer_mut().get_mut(..data.len()).ok_or("sample too large")?;
                    to.iter_mut().zip(data).for_each(|(to, from)| {
                        to.write(*from);
                    });
                    let time = u64::try_from(pts.saturating_add(PTS_BIAS)).unwrap_or(0);
                    codec.queue_input_buffer(b, 0, data.len(), time, flags).map_err(|e| e.to_string())?;
                    None
                }
            },
        };
    }
}

fn layout_of(codec: &MediaCodec, setup: &Setup) -> Result<Layout, String> {
    let f = codec.output_format();
    let size = |key: &str, least: u32| f.i32(key).and_then(|v| usize::try_from(v).ok()).unwrap_or(0).max(least as usize);
    let color = f.i32("color-format").unwrap_or(FLEXIBLE);
    let (stride, slice) = (size("stride", setup.width), size("slice-height", setup.height));
    let described = f.buffer("image-data").and_then(Layout::of_image_data);
    log::info!("{}: format {color:#x}, stride {stride}, slice {slice}, described {described:?}", setup.mime);
    described.or_else(|| Layout::of_format(color, stride, slice)).ok_or_else(|| format!("unknown picture format {color:#x}"))
}
