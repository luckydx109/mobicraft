//! H.264 and HEVC decoding on the device's own video hardware, behind FilmCraft's
//! [`VideoDecoder`].
//!
//! A phone decodes a 60 fps vertical video in software only with every core busy, and nothing is
//! left to composite the frames. Its video chip does it in passing. The platform part
//! ([`Spawn`], Android's is `android_codec`) runs the chip on a thread of its own; this module
//! feeds it and distrusts it: the first picture is compared with the software decoder's, and
//! after an error, a stall or a wrong picture the software decoder takes over from the last
//! keyframe, so nothing is lost but speed.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use craft_media::isobmff::{CodecConfig, SampleEntry};
use filmcraft_codecs::video::{H264Decoder, HevcDecoder};
use filmcraft_codecs::{CodecError, DecodedFrame, VideoDecoder};
use filmcraft_frame::{Chroma, PixelData, VideoFrame};

type Result<T> = std::result::Result<T, CodecError>;

/// What the hardware decoder is opened for.
#[derive(Clone, Debug)]
pub struct Setup {
    pub mime: &'static str,
    /// Parameter sets as Android wants them (`csd-0`, `csd-1`), with start codes.
    pub csd: Vec<Vec<u8>>,
    pub width: u32,
    pub height: u32,
}

/// To the hardware's thread. `run` counts the seeks: work of an older run is dropped.
pub enum Cmd {
    /// One access unit with start codes.
    Sample { run: u64, data: Vec<u8>, pts: i64 },
    /// No more samples: every picture still held comes out, then [`Out::Ended`].
    End { run: u64 },
    /// Forget everything; the next sample is a keyframe.
    Reset,
}

/// From the hardware's thread; its end (a closed channel) counts as a failure.
pub enum Out {
    Frame { run: u64, pts: i64, planes: [Vec<u8>; 3] },
    Ended { run: u64 },
}

/// A running hardware decoder.
pub struct Link {
    pub cmds: SyncSender<Cmd>,
    pub out: Receiver<Out>,
}

/// Opens a hardware decoder; the counter holds the current run. `None`: the device has none.
pub type Spawn = fn(Setup, Arc<AtomicU64>) -> Option<Link>;

static SPAWN: OnceLock<Spawn> = OnceLock::new();
/// Hardware decoders that failed since the app started.
static FAILURES: AtomicU32 = AtomicU32::new(0);
/// After this many, the software decoder does it all.
const MAX_FAILURES: u32 = 4;
/// Longest wait for a sign of life. The software decoder takes over after it.
const PATIENCE: Duration = Duration::from_secs(3);

/// Decode with `spawn` from now on where it can.
pub fn register(spawn: Spawn) {
    let _ = SPAWN.set(spawn);
    filmcraft_codecs::register_video_decoder(factory);
}

/// Movies in `codec` go to the video chip: there is one, and it didn't keep failing.
pub(crate) fn wanted(codec: craft_media::CodecId) -> bool {
    use craft_media::CodecId::{H264, Hevc};
    matches!(codec, H264 | Hevc) && SPAWN.get().is_some() && FAILURES.load(Ordering::Relaxed) < MAX_FAILURES
}

fn factory(entry: &SampleEntry) -> Option<Result<Box<dyn VideoDecoder>>> {
    let spawn = *SPAWN.get()?;
    HwDecoder::new(entry, spawn).map(|d| Ok(Box::new(d) as Box<dyn VideoDecoder>))
}

/// Where the samples of the three planes lie in a decoder's output buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub offset: [usize; 3],
    /// Bytes from one sample to the next in a row (2 where chroma is interleaved).
    pub col: [usize; 3],
    pub row: [usize; 3],
}

impl Layout {
    /// From a `MediaFormat`'s colour format, stride and slice height.
    pub fn of_format(color: i32, stride: usize, slice: usize) -> Option<Layout> {
        let luma = stride.checked_mul(slice)?;
        match color {
            // COLOR_FormatYUV420Planar, …PackedPlanar
            19 | 20 => {
                let half = stride.div_ceil(2);
                Some(Layout { offset: [0, luma, luma.checked_add(half.checked_mul(slice.div_ceil(2))?)?], col: [1; 3], row: [stride, half, half] })
            }
            // COLOR_FormatYUV420SemiPlanar, …PackedSemiPlanar, and …Flexible, which is that on
            // the devices that don't say.
            21 | 39 | 0x7F42_0888 => Some(Layout { offset: [0, luma, luma.checked_add(1)?], col: [1, 2, 2], row: [stride; 3] }),
            _ => None,
        }
    }

    /// From the `image-data` of an Android output format (`MediaImage2`): 8-bit 4:2:0 only.
    pub fn of_image_data(d: &[u8]) -> Option<Layout> {
        let word = |i: usize| d.get(i * 4..i * 4 + 4).and_then(|b| b.try_into().ok()).map(u32::from_ne_bytes);
        // type (1: YUV), planes, width, height, bit depth, allocated bits, then per plane:
        // offset, column step, row step, horizontal and vertical subsampling.
        if (word(0)?, word(1)?, word(4)?, word(5)?) != (1, 3, 8, 8) {
            return None;
        }
        let mut l = Layout { offset: [0; 3], col: [0; 3], row: [0; 3] };
        for p in 0..3 {
            let at = 6 + p * 5;
            let sub = if p == 0 { 1 } else { 2 };
            if (word(at + 3)?, word(at + 4)?) != (sub, sub) {
                return None;
            }
            *l.offset.get_mut(p)? = word(at)? as usize;
            *l.col.get_mut(p)? = usize::try_from(word(at + 1)?.cast_signed()).ok()?;
            *l.row.get_mut(p)? = usize::try_from(word(at + 2)?.cast_signed()).ok()?;
        }
        Some(l)
    }

    /// The planes of a `w` × `h` picture in `buf`, packed; `None` when it is too short.
    pub fn planes(&self, buf: &[u8], w: usize, h: usize) -> Option<[Vec<u8>; 3]> {
        let plane = |p: usize, w: usize, h: usize| {
            let (offset, col, row) = (*self.offset.get(p)?, *self.col.get(p)?, *self.row.get(p)?);
            let mut out = Vec::with_capacity(w.checked_mul(h)?);
            let span = w.checked_sub(1)?.checked_mul(col)?.checked_add(1)?;
            for y in 0..h {
                let at = row.checked_mul(y)?.checked_add(offset)?;
                let line = buf.get(at..at.checked_add(span)?)?;
                match col {
                    1 => out.extend_from_slice(line),
                    0 => return None,
                    _ => out.extend(line.iter().step_by(col)),
                }
            }
            Some(out)
        };
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        Some([plane(0, w, h)?, plane(1, cw, ch)?, plane(2, cw, ch)?])
    }
}

/// A length-prefixed access unit (MP4) with start codes instead; `None` when it is damaged.
fn with_start_codes(sample: &[u8], length_size: usize, head: &[Vec<u8>]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(sample.len() + 64);
    head.iter().for_each(|h| out.extend_from_slice(h));
    let mut rest = sample;
    while !rest.is_empty() {
        let (len, tail) = rest.split_at_checked(length_size)?;
        let len = len.iter().try_fold(0usize, |n, b| Some(n.checked_mul(256)? + *b as usize))?;
        let (nal, tail) = tail.split_at_checked(len)?;
        if !nal.is_empty() {
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(nal);
        }
        rest = tail;
    }
    Some(out)
}

fn start_coded<'a>(nals: impl IntoIterator<Item = &'a Vec<u8>>) -> Vec<u8> {
    nals.into_iter().flat_map(|n| [&[0, 0, 0, 1][..], n]).flatten().copied().collect()
}

/// The codec settings both decoders are made from.
struct Stream {
    codec: CodecConfig,
    setup: Setup,
    length_size: usize,
}

impl Stream {
    /// 8-bit 4:2:0 H.264 and HEVC, which every video chip decodes.
    fn of(entry: &SampleEntry) -> Option<Stream> {
        let v = entry.video.as_ref()?;
        let (width, height) = (u32::from(v.width), u32::from(v.height));
        if width < 64 || height < 64 || width % 2 != 0 || height % 2 != 0 {
            return None;
        }
        let (mime, csd, length_size) = match &entry.codec {
            // Baseline, Main, Extended and High.
            CodecConfig::Avc(a) if matches!(a.profile, 66 | 77 | 88 | 100) && !a.sps.is_empty() && !a.pps.is_empty() => {
                ("video/avc", vec![start_coded(&a.sps), start_coded(&a.pps)], a.length_size)
            }
            CodecConfig::Hevc(c) if c.general_profile_idc == 1 && !c.arrays.is_empty() => {
                ("video/hevc", vec![start_coded(c.arrays.iter().flat_map(|a| &a.nalus))], c.length_size)
            }
            _ => return None,
        };
        (1..=4).contains(&length_size).then(|| Stream {
            codec: entry.codec.clone(),
            setup: Setup { mime, csd, width, height },
            length_size: length_size.into(),
        })
    }

    fn software(&self) -> Result<Box<dyn VideoDecoder>> {
        match &self.codec {
            CodecConfig::Avc(a) => Ok(Box::new(H264Decoder::new(a.to_bytes())?)),
            CodecConfig::Hevc(c) => Ok(Box::new(HevcDecoder::new(c.to_bytes())?)),
            c => Err(CodecError::Unsupported(c.name().into())),
        }
    }

    /// The sample starts a sequence: nothing after it refers to pictures before it.
    fn is_key(&self, sample: &[u8]) -> bool {
        let mut rest = sample;
        while let Some((len, tail)) = rest.split_at_checked(self.length_size) {
            let len = len.iter().fold(0usize, |n, b| n.saturating_mul(256).saturating_add(*b as usize));
            let Some((nal, tail)) = tail.split_at_checked(len) else { return false };
            if let Some(h) = nal.first() {
                match self.codec {
                    CodecConfig::Avc(_) if h & 31 == 5 => return true,
                    CodecConfig::Hevc(_) if matches!((h >> 1) & 63, 19 | 20) => return true,
                    _ => {}
                }
            }
            rest = tail;
        }
        false
    }
}

/// See the module's description.
struct HwDecoder {
    stream: Stream,
    spawn: Spawn,
    link: Option<Link>,
    /// The software decoder, once it has taken over.
    soft: Option<Box<dyn VideoDecoder>>,
    run: Arc<AtomicU64>,
    /// Samples since the last keyframe but one, for the software decoder to take over with.
    history: Vec<(Vec<u8>, i64)>,
    /// Where the last keyframe is in `history`.
    last_key: usize,
    /// The newest picture handed out in this run.
    shown: i64,
    /// The first keyframe from the software decoder: what the chip's is compared with, and the
    /// colour and shape its pictures are given.
    reference: Option<(i64, VideoFrame)>,
    checked: bool,
}

impl HwDecoder {
    fn new(entry: &SampleEntry, spawn: Spawn) -> Option<HwDecoder> {
        let stream = Stream::of(entry)?;
        if FAILURES.load(Ordering::Relaxed) >= MAX_FAILURES {
            return None;
        }
        let run = Arc::new(AtomicU64::new(0));
        let link = Some(spawn(stream.setup.clone(), run.clone())?);
        Some(HwDecoder { stream, spawn, link, soft: None, run, history: vec![], last_key: 0, shown: i64::MIN, reference: None, checked: false })
    }

    fn remember(&mut self, sample: &[u8], pts: i64) {
        if self.stream.is_key(sample) {
            self.history.drain(..self.last_key.min(self.history.len()));
            self.last_key = self.history.len();
        }
        self.history.push((sample.to_vec(), pts));
    }

    /// The hardware is out: the software decoder catches up from the remembered samples.
    fn take_over(&mut self, why: &str) -> Result<Vec<DecodedFrame>> {
        FAILURES.fetch_add(1, Ordering::Relaxed);
        log::warn!("{} hardware decoder: {why}; decoding in software", self.stream.setup.mime);
        self.link = None;
        let mut soft = self.stream.software()?;
        let mut out = vec![];
        for (sample, pts) in std::mem::take(&mut self.history) {
            out.extend(soft.decode(&sample, pts)?);
        }
        self.last_key = 0;
        self.soft = Some(soft);
        out.retain(|f| f.pts > self.shown);
        Ok(out)
    }

    /// The first sample in software, to compare with.
    fn make_reference(&mut self, sample: &[u8], pts: i64) -> bool {
        let first = self.stream.software().and_then(|mut soft| {
            let mut out = soft.decode(sample, pts)?;
            out.extend(soft.flush());
            Ok(out)
        });
        let first = first.ok().and_then(|f| f.into_iter().find(|f| f.pts == pts)).map(|f| f.frame);
        self.reference = first.filter(|f| (f.width, f.height) == (self.stream.setup.width, self.stream.setup.height)).map(|f| (pts, f));
        self.reference.is_some()
    }

    /// The pictures ready now. `Err`: why the hardware can't be used any longer.
    fn collect(&mut self, first: Option<Out>, into: &mut Vec<DecodedFrame>) -> std::result::Result<bool, &'static str> {
        let run = self.run.load(Ordering::Acquire);
        let mut ended = false;
        let mut next = first;
        loop {
            let out = match next.take() {
                Some(o) => o,
                None => match self.link.as_ref().map(|l| l.out.try_recv()) {
                    Some(Ok(o)) => o,
                    Some(Err(std::sync::mpsc::TryRecvError::Empty)) => return Ok(ended),
                    _ => return Err("it stopped"),
                },
            };
            match out {
                Out::Ended { run: r } => ended |= r == run,
                Out::Frame { run: r, .. } if r != run => {}
                Out::Frame { pts, planes, .. } => {
                    let Some((at, reference)) = &self.reference else { return Err("nothing to compare with") };
                    if !self.checked && pts >= *at {
                        if pts != *at || !alike(&planes, reference) {
                            return Err("wrong picture");
                        }
                        self.checked = true;
                    }
                    let [y, u, v] = planes.map(Arc::new);
                    let frame = VideoFrame { data: PixelData::Yuv8 { planes: [y, u, v], chroma: Chroma::C420, alpha: None }, ..reference.clone() };
                    self.shown = self.shown.max(pts);
                    into.push(DecodedFrame { pts, frame, draft: false });
                }
            }
        }
    }

    /// Hand `cmd` over, collecting pictures while the hardware is busy; with `until_end`, wait
    /// for the last picture too.
    fn send(&mut self, cmd: Cmd, until_end: bool, into: &mut Vec<DecodedFrame>) -> std::result::Result<(), &'static str> {
        let mut cmd = Some(cmd);
        let mut heard = Instant::now();
        loop {
            let Some(link) = &self.link else { return Err("it stopped") };
            if let Some(c) = cmd.take() {
                match link.cmds.try_send(c) {
                    Ok(()) => {}
                    Err(TrySendError::Full(c)) => cmd = Some(c),
                    Err(TrySendError::Disconnected(_)) => return Err("it stopped"),
                }
            }
            if cmd.is_none() && !until_end {
                return self.collect(None, into).map(|_| ());
            }
            match link.out.recv_timeout(Duration::from_millis(if until_end { 50 } else { 2 })) {
                Ok(o) => {
                    heard = Instant::now();
                    if self.collect(Some(o), into)? {
                        return Ok(());
                    }
                }
                Err(RecvTimeoutError::Timeout) if heard.elapsed() < PATIENCE => {}
                Err(RecvTimeoutError::Timeout) => return Err("no answer"),
                Err(RecvTimeoutError::Disconnected) => return Err("it stopped"),
            }
        }
    }
}

/// The same picture, as good as: decoders are exact, so anything more is a misread layout.
fn alike(planes: &[Vec<u8>; 3], reference: &VideoFrame) -> bool {
    let PixelData::Yuv8 { planes: want, .. } = &reference.data else { return false };
    planes.iter().zip(want).all(|(a, b)| {
        let off: u64 = a.iter().zip(b.iter()).map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
        a.len() == b.len() && off <= 2 * a.len() as u64
    })
}

impl VideoDecoder for HwDecoder {
    fn decode(&mut self, sample: &[u8], pts: i64) -> Result<Vec<DecodedFrame>> {
        if let Some(soft) = &mut self.soft {
            return soft.decode(sample, pts);
        }
        let first = self.history.is_empty();
        self.remember(sample, pts);
        if self.reference.is_none() && !self.make_reference(sample, pts) {
            return self.take_over("the first picture does not decode by itself");
        }
        // After a seek the parameter sets go along again: a flushed decoder may have lost them.
        let head: &[Vec<u8>] = if first { &self.stream.setup.csd } else { &[] };
        let Some(data) = with_start_codes(sample, self.stream.length_size, head) else {
            return Err(CodecError::Decode("damaged sample".into()));
        };
        let mut out = vec![];
        let run = self.run.load(Ordering::Acquire);
        if let Err(why) = self.send(Cmd::Sample { run, data, pts }, false, &mut out) {
            out.extend(self.take_over(why)?);
        }
        Ok(out)
    }

    fn flush(&mut self) -> Vec<DecodedFrame> {
        let mut out = vec![];
        if self.soft.is_none() && !self.history.is_empty() {
            let run = self.run.load(Ordering::Acquire);
            if let Err(why) = self.send(Cmd::End { run }, true, &mut out) {
                out.extend(self.take_over(why).unwrap_or_default());
            }
        }
        if let Some(soft) = &mut self.soft {
            out.extend(soft.flush());
        }
        out
    }

    fn reset(&mut self) {
        self.history.clear();
        (self.last_key, self.shown) = (0, i64::MIN);
        self.run.fetch_add(1, Ordering::AcqRel);
        if let Some(soft) = &mut self.soft {
            soft.reset();
            // The system takes the video chip from an app in the background: worth another try.
            if self.checked && FAILURES.load(Ordering::Relaxed) < MAX_FAILURES {
                self.link = (self.spawn)(self.stream.setup.clone(), self.run.clone());
                if self.link.is_some() {
                    self.soft = None;
                }
            }
            return;
        }
        let mut dropped = vec![];
        if self.send(Cmd::Reset, false, &mut dropped).is_err() {
            // The next sample finds the closed link and goes on in software.
            self.link = None;
        }
    }

    fn name(&self) -> &str {
        if self.soft.is_some() { "software" } else { "hardware" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_media::isobmff::{HevcConfig, VideoParams};
    use std::sync::mpsc::{channel, sync_channel};

    #[test]
    fn output_layouts_are_read() {
        // 4 × 2 in rows of 6, three rows of luma allocated.
        let nv12 = Layout::of_format(21, 6, 3).unwrap();
        let mut buf = vec![0u8; 30];
        buf[..4].copy_from_slice(&[1, 2, 3, 4]);
        buf[6..10].copy_from_slice(&[5, 6, 7, 8]);
        buf[18..22].copy_from_slice(&[10, 20, 11, 21]);
        assert_eq!(nv12.planes(&buf, 4, 2).unwrap(), [vec![1, 2, 3, 4, 5, 6, 7, 8], vec![10, 11], vec![20, 21]]);
        assert_eq!(nv12.planes(&buf[..21], 4, 2), None, "too short");
        assert_eq!(Layout::of_format(19, 6, 4).unwrap(), Layout { offset: [0, 24, 30], col: [1; 3], row: [6, 3, 3] });
        assert_eq!(Layout::of_format(0x7FA3_0C00, 6, 4), None, "a tiled vendor format");
        let mut image: Vec<u32> = vec![1, 3, 4, 2, 8, 8, 0, 1, 6, 1, 1, 19, 2, 6, 2, 2, 18, 2, 6, 2, 2, 0, 0, 0, 0, 0];
        let bytes = |w: &[u32]| w.iter().flat_map(|w| w.to_ne_bytes()).collect::<Vec<u8>>();
        let nv21 = Layout::of_image_data(&bytes(&image)).unwrap();
        assert_eq!(nv21.planes(&buf, 4, 2).unwrap()[1], [20, 21]);
        image[4] = 10;
        assert_eq!(Layout::of_image_data(&bytes(&image)), None, "10 bits");
        assert_eq!(Layout::of_image_data(&[0; 5]), None);
    }

    #[test]
    fn samples_get_start_codes() {
        assert_eq!(with_start_codes(&[0, 2, 7, 8, 0, 1, 9], 2, &[vec![1]]).unwrap(), [1, 0, 0, 0, 1, 7, 8, 0, 0, 0, 1, 9]);
        assert_eq!(with_start_codes(&[0, 5, 7], 2, &[]), None);
    }

    /// Pictures of a "stream" whose samples are one byte each: a software HEVC decoder would not
    /// take those, so the pieces are tested through the parts that don't decode.
    fn decoder(spawn: Spawn) -> HwDecoder {
        let entry = SampleEntry {
            codec: CodecConfig::Hevc(HevcConfig { general_profile_idc: 1, length_size: 4, arrays: vec![Default::default()], ..Default::default() }),
            video: Some(VideoParams { width: 64, height: 64, ..Default::default() }),
            format: Default::default(),
            data_reference_index: 1,
            audio: None,
            bitrate: None,
        };
        let mut d = HwDecoder::new(&entry, spawn).unwrap();
        let grey = VideoFrame {
            width: 64,
            height: 64,
            data: PixelData::Yuv8 { planes: planes(1).map(Arc::new), chroma: Chroma::C420, alpha: None },
            color: filmcraft_color::ColorInfo::REC709,
            par: (1, 1),
            pts: filmcraft_time::Tick::ZERO,
        };
        d.reference = Some((1, grey));
        d
    }

    fn planes(n: u8) -> [Vec<u8>; 3] {
        [vec![n; 64 * 64], vec![n; 32 * 32], vec![n; 32 * 32]]
    }

    fn echo(_: Setup, run: Arc<AtomicU64>) -> Option<Link> {
        let (cmds, rx) = sync_channel(4);
        let (tx, out) = channel();
        std::thread::spawn(move || {
            while let Ok(c) = rx.recv() {
                let sent = match c {
                    Cmd::Sample { run, data, pts } => tx.send(Out::Frame { run, pts, planes: planes(data.last().copied().unwrap_or(0)) }),
                    Cmd::End { run } => tx.send(Out::Ended { run }),
                    Cmd::Reset => Ok(()),
                };
                let _ = run.load(Ordering::Relaxed);
                if sent.is_err() {
                    return;
                }
            }
        });
        Some(Link { cmds, out })
    }

    #[test]
    fn pictures_come_through_and_a_seek_drops_the_old_ones() {
        let mut d = decoder(echo);
        let mut got = vec![];
        for n in 1..=20u8 {
            got.extend(d.decode(&[0, 0, 0, 1, n], i64::from(n)).unwrap());
        }
        got.extend(d.flush());
        assert_eq!(got.iter().map(|f| f.pts).collect::<Vec<_>>(), (1..=20).collect::<Vec<i64>>());
        d.decode(&[0, 0, 0, 1, 1], 1).unwrap();
        d.reset();
        let mut got = d.decode(&[0, 0, 0, 1, 7], 7).unwrap();
        got.extend(d.flush());
        assert_eq!(got.iter().map(|f| f.pts).collect::<Vec<_>>(), [7]);
        assert_eq!(d.name(), "hardware");
    }

    #[test]
    fn a_wrong_first_picture_is_refused() {
        let mut d = decoder(echo);
        let mut out = vec![];
        d.send(Cmd::Sample { run: 0, data: vec![90], pts: 1 }, false, &mut out).ok();
        assert_eq!(d.send(Cmd::End { run: 0 }, true, &mut out), Err("wrong picture"));
        assert!(out.is_empty());
    }

    #[test]
    fn a_dead_decoder_is_noticed() {
        let mut d = decoder(|_, _| Some(Link { cmds: sync_channel(1).0, out: channel().1 }));
        assert_eq!(d.send(Cmd::Reset, false, &mut vec![]), Err("it stopped"));
    }
}
