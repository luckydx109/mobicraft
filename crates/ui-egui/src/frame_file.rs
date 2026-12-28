//! A project's preview on disk: one file that is updated in place.
//!
//! The desktop's disk cache keeps every rendered frame of every state of a project as a file of
//! its own, up to 100 GB. A phone has no room for that. Here a project has a single file with one
//! place per comp frame ([`Slot`]): rendering the frame again after an edit overwrites it, and
//! the frames an edit leaves as they were stay valid ([`FrameFile::retag`]), so the preview is
//! made once and then only repaired where something changed.
//!
//! Layout: extents of whole [`BLOCK`]s, each starting with a [`HEADER`]-byte header (sizes, slot,
//! content tag, checksums) followed by the picture: JPEG when opaque, else LZ4-compressed RGBA.
//! Opening the file walks the headers. A picture is only believed when its checksum matches, so
//! a write cut short costs that frame, never a wrong picture.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

const BLOCK: u64 = 16 << 10;
const HEADER: usize = 96;
const MAGIC: &[u8; 4] = b"MCF1";
/// JPEG quality of stored frames: no visible loss at preview size.
const QUALITY: u8 = 90;
/// Largest side of a stored picture.
const MAX_SIDE: u32 = 16_384;

/// Which picture: a comp's frame at a render scale (thousandths) with a view and options hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Slot {
    pub comp: u64,
    pub frame: i64,
    pub scale: u32,
    pub look: u64,
}

/// 8-bit premultiplied RGBA.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    /// First block and number of blocks.
    at: u64,
    blocks: u64,
    len: u32,
    /// The comp's content the picture shows.
    tag: u128,
    width: u32,
    height: u32,
    jpeg: bool,
    sum: u64,
    used: u64,
    /// The header on disk still has an older tag.
    stale: bool,
}

/// A project's preview file in `dir` (`None`: one that was never saved).
pub fn path_for(dir: &Path, project: Option<&str>) -> PathBuf {
    let name = project.map_or_else(
        || "untitled".to_string(),
        |p| {
            let stem: String =
                Path::new(p).file_stem().map(|s| s.to_string_lossy()).unwrap_or_default().chars().filter(|c| c.is_alphanumeric()).take(24).collect();
            format!("{stem}-{:016x}", fnv(&[p.as_bytes()]))
        },
    );
    dir.join(name + ".frames")
}

/// Delete the preview files used longest ago until those in `dir` take at most `max_bytes`
/// (they are only ever a copy of work). `keep` stays.
pub fn tidy(dir: &Path, keep: &Path, max_bytes: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "frames"))
        .filter_map(|e| e.metadata().ok().map(|m| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path())))
        .collect();
    files.sort();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    for (_, len, path) in files {
        if total <= max_bytes {
            return;
        }
        if path != keep && std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

#[derive(Default)]
struct State {
    map: HashMap<Slot, Entry>,
    /// Unused extents: first block → blocks. Neighbours are merged.
    free: BTreeMap<u64, u64>,
    /// Blocks in the file.
    end: u64,
    clock: u64,
}

/// See the module's description.
pub struct FrameFile {
    file: File,
    max_blocks: u64,
    state: Mutex<State>,
    dirty: AtomicBool,
}

fn fnv(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        // Eight bytes at a time: this runs over every picture read.
        let (words, rest) = part.as_chunks::<8>();
        for w in words {
            h = (h ^ u64::from_le_bytes(*w)).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23);
        }
        for b in rest {
            h = (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

#[cfg(unix)]
fn read_at(f: &File, buf: &mut [u8], at: u64) -> io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(f, buf, at)
}
#[cfg(unix)]
fn write_at(f: &File, buf: &[u8], at: u64) -> io::Result<()> {
    std::os::unix::fs::FileExt::write_all_at(f, buf, at)
}
#[cfg(windows)]
fn read_at(f: &File, mut buf: &mut [u8], mut at: u64) -> io::Result<()> {
    while !buf.is_empty() {
        match std::os::windows::fs::FileExt::seek_read(f, buf, at)? {
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            n => {
                buf = buf.get_mut(n..).unwrap_or_default();
                at = at.saturating_add(n as u64);
            }
        }
    }
    Ok(())
}
#[cfg(windows)]
fn write_at(f: &File, mut buf: &[u8], mut at: u64) -> io::Result<()> {
    while !buf.is_empty() {
        match std::os::windows::fs::FileExt::seek_write(f, buf, at)? {
            0 => return Err(io::ErrorKind::WriteZero.into()),
            n => {
                buf = buf.get(n..).unwrap_or_default();
                at = at.saturating_add(n as u64);
            }
        }
    }
    Ok(())
}
#[cfg(not(any(unix, windows)))]
fn read_at(_: &File, _: &mut [u8], _: u64) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}
#[cfg(not(any(unix, windows)))]
fn write_at(_: &File, _: &[u8], _: u64) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// An extent's header; `None` for the slot: unused.
fn header(blocks: u64, used: Option<(&Slot, &Entry)>) -> [u8; HEADER] {
    let mut h = [0u8; HEADER];
    let mut at = 0;
    let mut put = |b: &[u8]| {
        if let Some(to) = h.get_mut(at..at + b.len()) {
            to.copy_from_slice(b);
        }
        at += b.len();
    };
    put(MAGIC);
    put(&[u8::from(used.is_some()), used.is_some_and(|u| u.1.jpeg).into(), 0, 0]);
    put(&blocks.to_le_bytes());
    if let Some((s, e)) = used {
        put(&s.comp.to_le_bytes());
        put(&s.frame.to_le_bytes());
        put(&s.look.to_le_bytes());
        put(&s.scale.to_le_bytes());
        put(&e.len.to_le_bytes());
        put(&e.width.to_le_bytes());
        put(&e.height.to_le_bytes());
        put(&e.tag.to_le_bytes());
        put(&e.sum.to_le_bytes());
    }
    let sum = fnv(&[&h[..HEADER - 8]]);
    h[HEADER - 8..].copy_from_slice(&sum.to_le_bytes());
    h
}

/// The extent at `at`: its blocks, and what is in it.
fn parse(h: &[u8; HEADER], at: u64) -> Option<(u64, Option<(Slot, Entry)>)> {
    fn take<const N: usize>(h: &[u8], at: usize) -> Option<[u8; N]> {
        h.get(at..at + N)?.try_into().ok()
    }
    if h.get(..4)? != MAGIC || fnv(&[h.get(..HEADER - 8)?]) != u64::from_le_bytes(take(h, HEADER - 8)?) {
        return None;
    }
    let blocks = u64::from_le_bytes(take(h, 8)?);
    if *h.get(4)? == 0 {
        return Some((blocks, None));
    }
    let slot = Slot {
        comp: u64::from_le_bytes(take(h, 16)?),
        frame: i64::from_le_bytes(take(h, 24)?),
        look: u64::from_le_bytes(take(h, 32)?),
        scale: u32::from_le_bytes(take(h, 40)?),
    };
    let e = Entry {
        at,
        blocks,
        len: u32::from_le_bytes(take(h, 44)?),
        width: u32::from_le_bytes(take(h, 48)?),
        height: u32::from_le_bytes(take(h, 52)?),
        tag: u128::from_le_bytes(take(h, 56)?),
        sum: u64::from_le_bytes(take(h, 72)?),
        jpeg: *h.get(5)? != 0,
        used: 0,
        stale: false,
    };
    (HEADER as u64 + u64::from(e.len) <= blocks.checked_mul(BLOCK)?).then_some((blocks, Some((slot, e))))
}

impl State {
    fn release(&mut self, mut at: u64, mut blocks: u64) -> (u64, u64) {
        if let Some((&a, &b)) = self.free.range(..at).next_back()
            && a + b == at
        {
            self.free.remove(&a);
            (at, blocks) = (a, b + blocks);
        }
        if let Some(b) = self.free.remove(&(at + blocks)) {
            blocks += b;
        }
        self.free.insert(at, blocks);
        (at, blocks)
    }

    /// `need` blocks of the smallest unused extent that has them, and what is left of it.
    fn take_free(&mut self, need: u64) -> Option<(u64, Option<(u64, u64)>)> {
        let (&at, &blocks) = self.free.iter().filter(|(_, b)| **b >= need).min_by_key(|(_, b)| **b)?;
        self.free.remove(&at);
        let rest = (blocks > need).then_some((at + need, blocks - need));
        if let Some((a, b)) = rest {
            self.free.insert(a, b);
        }
        Some((at, rest))
    }
}

impl FrameFile {
    /// Open (or make) the file at `path`, which may grow to `max_bytes`.
    pub fn open(path: &Path, max_bytes: u64) -> io::Result<FrameFile> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = File::options().read(true).write(true).create(true).truncate(false).open(path)?;
        let len = file.metadata()?.len();
        let mut st = State::default();
        let mut h = [0u8; HEADER];
        while st.end.saturating_mul(BLOCK).saturating_add(HEADER as u64) <= len && read_at(&file, &mut h, st.end * BLOCK).is_ok() {
            let Some((blocks, what)) =
                parse(&h, st.end).filter(|(b, _)| *b > 0 && b.checked_add(st.end).and_then(|e| e.checked_mul(BLOCK)).is_some_and(|e| e <= len))
            else {
                break;
            };
            match what {
                // One place per slot, whatever the file says.
                Some((slot, e)) if !st.map.contains_key(&slot) => {
                    st.map.insert(slot, e);
                }
                _ => {
                    st.release(st.end, blocks);
                }
            }
            st.end += blocks;
        }
        // Whatever follows was never finished.
        file.set_len(st.end * BLOCK)?;
        Ok(FrameFile { file, max_blocks: (max_bytes / BLOCK).max(1), state: Mutex::new(st), dirty: AtomicBool::new(false) })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many pictures the file can hold, going by those in it.
    pub fn room_for(&self) -> i64 {
        let st = self.state();
        let blocks: u64 = st.map.values().map(|e| e.blocks).sum();
        // Until there are enough to judge by: 128 KiB each.
        let each = if st.map.len() < 16 { 8 } else { blocks.div_ceil(st.map.len() as u64).max(1) };
        i64::try_from(self.max_blocks / each).unwrap_or(i64::MAX)
    }

    /// Pictures and bytes in the file.
    pub fn size(&self) -> (usize, u64) {
        let st = self.state();
        (st.map.len(), st.end * BLOCK)
    }

    pub fn contains(&self, slot: &Slot, tag: u128) -> bool {
        self.state().map.get(slot).is_some_and(|e| e.tag == tag)
    }

    /// The picture at `slot`, if it shows the content `tag`.
    pub fn get(&self, slot: &Slot, tag: u128) -> Option<Picture> {
        let e = {
            let mut st = self.state();
            st.clock += 1;
            let clock = st.clock;
            let e = st.map.get_mut(slot).filter(|e| e.tag == tag)?;
            e.used = clock;
            *e
        };
        let mut data = vec![0u8; e.len as usize];
        let read = read_at(&self.file, &mut data, e.at * BLOCK + HEADER as u64);
        // Overwritten meanwhile, or damaged: the caller renders it again.
        let picture = read.ok().filter(|()| fnv(&[&data]) == e.sum).and_then(|()| decode(&data, &e));
        if picture.is_none() {
            let mut st = self.state();
            if st.map.get(slot).is_some_and(|x| x.at == e.at && x.sum == e.sum) {
                st.map.remove(slot);
                st.release(e.at, e.blocks);
            }
        }
        picture
    }

    /// Store the picture of `slot`, in the place of the one it had.
    pub fn put(&self, slot: Slot, tag: u128, width: u32, height: u32, rgba: &[u8]) -> io::Result<()> {
        if width == 0 || height == 0 || width.max(height) > MAX_SIDE || rgba.len() as u64 != u64::from(width) * u64::from(height) * 4 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let (jpeg, data) = encode(width, height, rgba)?;
        let len = u32::try_from(data.len()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        let need = (HEADER as u64 + u64::from(len)).div_ceil(BLOCK);
        let (at, blocks, rest) = {
            let mut st = self.state();
            // Not readable until it is written.
            let had = st.map.remove(&slot);
            match had {
                Some(e) if e.blocks >= need => (e.at, e.blocks, None),
                had => {
                    if let Some(e) = had {
                        st.release(e.at, e.blocks);
                    }
                    let Some((at, rest)) = self.find_room(&mut st, need) else { return Err(io::ErrorKind::StorageFull.into()) };
                    (at, need, rest)
                }
            }
        };
        let mut e = Entry { at, blocks, len, tag, width, height, jpeg, sum: fnv(&[&data]), used: 0, stale: false };
        // What is left of the extent gets its header first: the walk on opening must find it.
        let written = rest.map_or(Ok(()), |(a, b)| write_at(&self.file, &header(b, None), a * BLOCK)).and_then(|()| {
            let mut all = Vec::with_capacity((blocks * BLOCK) as usize);
            all.extend_from_slice(&header(blocks, Some((&slot, &e))));
            all.extend_from_slice(&data);
            // Whole blocks, so the file never ends inside one.
            all.resize((need * BLOCK) as usize, 0);
            write_at(&self.file, &all, at * BLOCK)
        });
        let mut st = self.state();
        if let Err(e) = written {
            st.release(at, blocks);
            return Err(e);
        }
        st.clock += 1;
        e.used = st.clock;
        if let Some(twin) = st.map.insert(slot, e) {
            // Another thread stored the same frame.
            st.release(twin.at, twin.blocks);
        }
        Ok(())
    }

    /// Room for `need` blocks: an unused extent, the end of the file, or the place of the
    /// pictures that were not looked at for longest.
    fn find_room(&self, st: &mut State, need: u64) -> Option<(u64, Option<(u64, u64)>)> {
        if need > self.max_blocks {
            return None;
        }
        if let Some(found) = st.take_free(need) {
            return Some(found);
        }
        if st.end + need <= self.max_blocks {
            let at = st.end;
            st.end += need;
            return Some((at, None));
        }
        let mut oldest: Vec<(u64, Slot)> = st.map.iter().map(|(s, e)| (e.used, *s)).collect();
        oldest.sort_unstable_by_key(|o| o.0);
        for (_, slot) in oldest {
            let e = st.map.remove(&slot)?;
            if st.release(e.at, e.blocks).1 >= need {
                return st.take_free(need);
            }
        }
        None
    }

    /// After an edit of `comp` from content `old` to `new`: the pictures of the frames that
    /// `keeps` says are the same belong to the new content.
    pub fn retag(&self, comp: u64, old: u128, new: u128, keeps: impl Fn(i64) -> bool) {
        for (slot, e) in &mut self.state().map {
            if slot.comp == comp && e.tag == old && keeps(slot.frame) {
                (e.tag, e.stale) = (new, true);
                self.dirty.store(true, Ordering::Relaxed);
            }
        }
    }

    /// Write the tags [`FrameFile::retag`] changed. Until then the file says those pictures show
    /// the content before the edit, which they do as well.
    pub fn flush(&self) -> io::Result<()> {
        if !self.dirty.swap(false, Ordering::Relaxed) {
            return Ok(());
        }
        // Under the lock: no picture may be written into an extent whose old header goes out.
        let mut st = self.state();
        for (slot, e) in st.map.iter_mut().filter(|(_, e)| e.stale) {
            e.stale = false;
            write_at(&self.file, &header(e.blocks, Some((slot, e))), e.at * BLOCK)?;
        }
        Ok(())
    }

    /// Forget every picture.
    pub fn clear(&self) -> io::Result<()> {
        *self.state() = State::default();
        self.file.set_len(0)
    }
}

impl Drop for FrameFile {
    fn drop(&mut self) {
        if let Err(e) = self.flush() {
            log::warn!("preview file: {e}");
        }
    }
}

fn encode(width: u32, height: u32, rgba: &[u8]) -> io::Result<(bool, Vec<u8>)> {
    let pixels = rgba.as_chunks::<4>().0;
    if pixels.iter().any(|p| p[3] != 255) {
        return Ok((false, lz4_flex::compress(rgba)));
    }
    let rgb: Vec<u8> = pixels.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut out = Vec::with_capacity(rgb.len() / 8);
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, QUALITY);
    image::ImageEncoder::write_image(encoder, &rgb, width, height, image::ExtendedColorType::Rgb8).map_err(io::Error::other)?;
    Ok((true, out))
}

fn decode(data: &[u8], e: &Entry) -> Option<Picture> {
    let size = u64::from(e.width).checked_mul(u64::from(e.height))?.checked_mul(4)?;
    if e.width.max(e.height) > MAX_SIDE {
        return None;
    }
    let rgba = if e.jpeg {
        let img = image::load_from_memory_with_format(data, image::ImageFormat::Jpeg).ok()?;
        img.into_rgba8().into_raw()
    } else {
        lz4_flex::decompress(data, usize::try_from(size).ok()?).ok()?
    };
    (rgba.len() as u64 == size).then_some(Picture { width: e.width, height: e.height, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mobicraft-ff-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn slot(frame: i64) -> Slot {
        Slot { comp: 7, frame, scale: 500, look: 3 }
    }

    /// See-through noise, so it is stored exactly and takes its full size.
    fn noise(seed: u64, w: u32, h: u32) -> Vec<u8> {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        (0..w * h * 4)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 32) as u8
            })
            .collect()
    }

    #[test]
    fn frames_come_back_after_reopening() {
        let path = dir("reopen").join("a.frames");
        let f = FrameFile::open(&path, 64 << 20).unwrap();
        let flat: Vec<u8> = [90, 140, 200, 255].repeat(64 * 48);
        f.put(slot(1), 11, 64, 48, &flat).unwrap();
        f.put(slot(2), 11, 40, 30, &noise(1, 40, 30)).unwrap();
        for _ in 0..2 {
            let f = FrameFile::open(&path, 64 << 20).unwrap();
            let p = f.get(&slot(1), 11).unwrap();
            assert_eq!((p.width, p.height), (64, 48));
            assert!(p.rgba.iter().zip(&flat).all(|(a, b)| a.abs_diff(*b) <= 3));
            assert_eq!(f.get(&slot(2), 11).unwrap().rgba, noise(1, 40, 30));
            assert!(f.get(&slot(1), 12).is_none() && f.get(&slot(3), 11).is_none());
        }
    }

    #[test]
    fn rendering_again_does_not_grow_the_file() {
        let path = dir("same").join("a.frames");
        let f = FrameFile::open(&path, 64 << 20).unwrap();
        for i in 0..20 {
            f.put(slot(i), 1, 100, 60, &noise(i as u64, 100, 60)).unwrap();
        }
        let size = f.size();
        for tag in 2..6 {
            for i in 0..20 {
                f.put(slot(i), tag, 100, 60, &noise(tag as u64 * 100 + i as u64, 100, 60)).unwrap();
            }
        }
        assert_eq!(f.size(), size);
        assert_eq!(std::fs::metadata(&path).unwrap().len(), size.1);
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "one file");
    }

    #[test]
    fn an_edit_keeps_the_frames_it_leaves_alone() {
        let path = dir("edit").join("a.frames");
        let f = FrameFile::open(&path, 64 << 20).unwrap();
        for i in 0..10 {
            f.put(slot(i), 1, 20, 20, &noise(i as u64, 20, 20)).unwrap();
        }
        f.put(Slot { comp: 8, ..slot(0) }, 1, 20, 20, &noise(99, 20, 20)).unwrap();
        f.retag(7, 1, 2, |i| !(3..=5).contains(&i));
        let kept = |f: &FrameFile, tag| (0..10).filter(|i| f.contains(&slot(*i), tag)).collect::<Vec<i64>>();
        assert_eq!(kept(&f, 2), [0, 1, 2, 6, 7, 8, 9]);
        assert_eq!(kept(&f, 1), [3, 4, 5]);
        drop(f);
        let f = FrameFile::open(&path, 64 << 20).unwrap();
        assert_eq!(kept(&f, 2), [0, 1, 2, 6, 7, 8, 9], "also after a restart");
        assert!(f.contains(&Slot { comp: 8, ..slot(0) }, 1), "other comps are left alone");
    }

    #[test]
    fn the_size_limit_holds_and_the_oldest_go() {
        let path = dir("limit").join("a.frames");
        let f = FrameFile::open(&path, 40 * BLOCK).unwrap();
        for i in 0..60 {
            // One to four blocks.
            f.put(slot(i), 1, 50 + (i as u32 % 4) * 50, 80, &noise(i as u64, 50 + (i as u32 % 4) * 50, 80)).unwrap();
            assert!(f.size().1 <= 40 * BLOCK);
            assert!(f.contains(&slot(i), 1));
        }
        assert!(!f.contains(&slot(0), 1));
        let names: Vec<i64> = (0..60).filter(|i| f.contains(&slot(*i), 1)).collect();
        drop(f);
        let f = FrameFile::open(&path, 40 * BLOCK).unwrap();
        for i in names {
            let w = 50 + (i as u32 % 4) * 50;
            assert_eq!(f.get(&slot(i), 1).unwrap().rgba, noise(i as u64, w, 80), "{i}");
        }
        assert!(f.put(slot(1), 1, 1000, 1000, &noise(5, 1000, 1000)).is_err(), "larger than the whole file");
    }

    #[test]
    fn damaged_files_cost_frames_and_nothing_else() {
        let path = dir("damage").join("a.frames");
        let f = FrameFile::open(&path, 64 << 20).unwrap();
        for i in 0..4 {
            f.put(slot(i), 1, 100, 100, &noise(i as u64, 100, 100)).unwrap();
        }
        drop(f);
        let good = std::fs::read(&path).unwrap();
        let mut bytes = good.clone();
        bytes[500] ^= 1;
        std::fs::write(&path, &bytes[..bytes.len() - 9000]).unwrap();
        let f = FrameFile::open(&path, 64 << 20).unwrap();
        assert!(f.get(&slot(0), 1).is_none(), "a flipped bit");
        assert!(f.get(&slot(1), 1).is_some());
        assert!(f.get(&slot(3), 1).is_none(), "cut off");
        f.put(slot(3), 1, 100, 100, &noise(3, 100, 100)).unwrap();
        assert!(f.get(&slot(3), 1).is_some());
        drop(f);
        for n in 0..300u64 {
            let mut bytes = good.clone();
            let junk = noise(n, 8, 8);
            let at = (n as usize * 7919) % (bytes.len() - junk.len());
            bytes[at..at + junk.len()].copy_from_slice(&junk);
            std::fs::write(&path, &bytes).unwrap();
            let f = FrameFile::open(&path, 64 << 20).unwrap();
            for i in 0..4 {
                if let Some(p) = f.get(&slot(i), 1) {
                    assert_eq!(p.rgba, noise(i as u64, 100, 100));
                }
            }
        }
        std::fs::write(&path, b"not a cache").unwrap();
        assert_eq!(FrameFile::open(&path, 64 << 20).unwrap().size(), (0, 0));
    }

    #[test]
    fn old_projects_make_room() {
        let d = dir("tidy");
        let names = [Some("/p/One.ecproj"), Some("/q/One.ecproj"), None].map(|p| path_for(&d, p));
        assert!(names[0] != names[1] && names[2].ends_with("untitled.frames"));
        for n in &names {
            std::fs::write(n, [0; 1000]).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        std::fs::write(d.join("other.txt"), [0; 1000]).unwrap();
        tidy(&d, &names[0], 2000);
        assert_eq!(names.map(|n| n.exists()), [true, false, true]);
        assert!(d.join("other.txt").exists());
    }

    #[test]
    fn threads_share_it() {
        let f = FrameFile::open(&dir("threads").join("a.frames"), 60 * BLOCK).unwrap();
        std::thread::scope(|s| {
            for t in 0..4u64 {
                let f = &f;
                s.spawn(move || {
                    for n in 0..150u64 {
                        let i = (n * 7 + t) % 25;
                        f.put(slot(i as i64), 1, 90, 70, &noise(i, 90, 70)).unwrap();
                        let j = (n * 3 + t) % 25;
                        if let Some(p) = f.get(&slot(j as i64), 1) {
                            assert_eq!(p.rgba, noise(j, 90, 70));
                        }
                    }
                });
            }
        });
        let st = f.state();
        let used: u64 = st.map.values().map(|e| e.blocks).sum::<u64>() + st.free.values().sum::<u64>();
        assert_eq!(used, st.end, "no block is lost");
    }
}
