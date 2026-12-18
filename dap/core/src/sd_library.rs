//! `sd_library` — the device's read side of "desktop bakes, device reads".
//!
//! The desktop scans a music library and bakes a `.soulidx` catalog onto the
//! card; the DAP only ever **reads** it. [`SdLibrary`] opens that catalog over
//! the card's byte source through [`soul_audio_repository::Repository`] — the
//! sanctioned, caching read API — and presents the five browse axes
//! ([`Axis`]) to the UI, exactly as the in-memory [`FixtureLibrary`] does for
//! the sim. It is `no_std` + **no-alloc**: every row string is copied into a
//! fixed caller-owned buffer, never the heap, so it runs unchanged on the H7A3.
//!
//! [`FixtureLibrary`]: crate::library::FixtureLibrary
//!
//! # The `row()` / `cover()` borrow problem (read this before wiring screens)
//!
//! The [`Library`] trait's [`row`](Library::row) returns `Row<'_>` whose `name`
//! and `detail` are `&'self str` — a borrow tied to `&self`. `FixtureLibrary`
//! satisfies this trivially because its rows are `&'static` compile-time data.
//! A **lazy** SD reader cannot: it must read the record off the card and decode
//! the UTF-8 into some buffer *now*, then hand back a borrow of that buffer.
//!
//! Under this crate's `#![forbid(unsafe_code)]` on stable Rust that is
//! **impossible**:
//!
//! * Writing the string into a plain owned field needs `&mut self`, but
//!   `row(&self, …)` only has a shared borrow.
//! * Interior mutability (`core::cell::RefCell` on the scratch) lets us write
//!   through `&self`, but a `&str` into the cell's contents cannot outlive the
//!   `Ref`/`RefMut` guard — returning it is `error[E0515]` ("returns a value
//!   referencing data owned by the current function"). `core::cell::Ref::leak`
//!   would mint the `&'self str`, but it is still **unstable** (`cell_leak`,
//!   `error[E0658]`) *and* permanently poisons the cell against the next write,
//!   so it cannot back a list that resolves a fresh row per index.
//!
//! So returning a borrowed row from `&self` is a dead end here; that is *why*
//! this module does **not** carry an internal `RefCell` scratch — it would be
//! unusable. Resolution instead writes into a **caller-owned** [`RowScratch`]
//! (the same buffer-based contract the whole [`soul_audio_catalog::Catalog`]
//! port uses, and the one [`crate::firmware::playback::Located`] uses for the
//! playback locator). Two entry points expose it:
//!
//! * [`SdLibrary::resolve`] — fill a `&mut RowScratch` the caller owns; read the
//!   row via [`RowScratch::name`] / [`RowScratch::detail`] / [`RowScratch::as_row`].
//!   A browse screen gives each on-panel row widget its own `RowScratch`, so all
//!   `WINDOW` visible rows stay valid at once (which `browse::render` needs).
//! * [`SdLibrary::row_with`] — resolve into a transient stack `RowScratch` and
//!   hand the [`Row`] to a closure; the borrow is confined to the closure, so it
//!   is safe and callable any number of times. Ideal for the one-row-at-a-time
//!   grid path.
//!
//! The [`Library`] impl therefore implements [`count`](Library::count) for real
//! (so `SdLibrary` is a drop-in `&dyn Library` for sizing/paging) but returns
//! `None` from [`row`](Library::row) and [`cover`](Library::cover): the screens
//! layer must call `resolve` / `row_with` instead of the borrow-returning `row`.
//! Covers additionally await art decoding (see the `cover` TODO).

use soul_audio_catalog::{BrowseAxis, Catalog};
use soul_audio_core::SeekSource;
use soul_audio_repository::{CachedSource, IndexReader, Repository};

use crate::library::{Axis, Library, Row};

/// Capacity of a [`RowScratch`] name buffer — the primary list label (album /
/// song / artist / playlist / genre name). Generous for real titles, including
/// multi-byte (CJK) names; a longer string is reported as empty rather than
/// truncated mid-codepoint (lists elide visually anyway).
pub const ROW_NAME_CAP: usize = 256;
/// Capacity of a [`RowScratch`] detail buffer — the muted secondary line
/// (album-artist, song artist, or "N songs").
pub const ROW_DETAIL_CAP: usize = 128;

/// A single resolved list row, owned by the **caller** — fixed buffers, no heap.
///
/// This is the no-alloc stand-in for the borrowed [`Row`]: resolution writes the
/// name (and, where an axis has one, the detail) into these arrays, and the
/// accessors hand back `&str` borrowing *this* value — which the caller controls
/// the lifetime of. See the module docs for why the library cannot own the
/// scratch itself.
pub struct RowScratch {
    name: [u8; ROW_NAME_CAP],
    name_len: usize,
    detail: [u8; ROW_DETAIL_CAP],
    detail_len: usize,
    has_detail: bool,
}

impl RowScratch {
    /// An empty scratch (no row resolved yet).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            name: [0; ROW_NAME_CAP],
            name_len: 0,
            detail: [0; ROW_DETAIL_CAP],
            detail_len: 0,
            has_detail: false,
        }
    }

    /// The resolved primary label (empty before a successful resolve, or if the
    /// stored name overflowed [`ROW_NAME_CAP`]).
    #[must_use]
    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len]).unwrap_or("")
    }

    /// The resolved secondary label, or `None` for an axis without one
    /// (artists, genres).
    #[must_use]
    pub fn detail(&self) -> Option<&str> {
        self.has_detail
            .then(|| core::str::from_utf8(&self.detail[..self.detail_len]).unwrap_or(""))
    }

    /// Borrow this scratch as a [`Row`] (the shape the UI widgets consume).
    #[must_use]
    pub fn as_row(&self) -> Row<'_> {
        Row {
            name: self.name(),
            detail: self.detail(),
        }
    }

    fn reset(&mut self) {
        self.name_len = 0;
        self.detail_len = 0;
        self.has_detail = false;
    }

    /// Mark the detail present from a just-written name of `len` bytes (already
    /// in `self.detail`). An empty name (len 0) or a read error leaves the
    /// detail absent, matching how the fixture omits a detail line it would draw
    /// blank.
    fn set_detail(&mut self, len: usize) {
        if len > 0 {
            self.detail_len = len;
            self.has_detail = true;
        }
    }
}

impl Default for RowScratch {
    fn default() -> Self {
        Self::new()
    }
}

/// The DAP's view onto the card-baked index: a [`Repository`] over the card's
/// [`IndexReader`], itself block-cached by an `N`-frame [`CachedSource`]. The
/// catalog is reached only through the repository, so `N` is the one knob a
/// caller picks when opening the card (`N = 0` is a zero-cost passthrough; a
/// large `N` must be heap/static-allocated, never held in a stack-local repo).
type CardRepo<S, const N: usize> = Repository<IndexReader<CachedSource<S, N>>>;

/// A music library backed by the SD-baked `.soulidx`, presented across the five
/// [`Axis`] browse views. Generic over any [`SeekSource`] (the card's source on
/// hardware, a slice/file in host tests), so device and host share it 1:1.
///
/// Construct with [`SdLibrary::new`]; read with [`count`](Self::count_axis) and
/// [`resolve`](Self::resolve) / [`row_with`](Self::row_with). See the module
/// docs for why rows are resolved into a caller buffer rather than returned as a
/// borrow.
pub struct SdLibrary<S: SeekSource, const N: usize> {
    repo: CardRepo<S, N>,
}

impl<S: SeekSource, const N: usize> SdLibrary<S, N> {
    /// Open the card-baked catalog over `src`, block-cached by an `N`-frame
    /// cache. A truncated / garbled / wrong-version source opens as an **empty**
    /// library (every count `0`, every resolve a miss) — never a panic.
    #[must_use]
    pub fn new(src: S) -> Self {
        Self {
            repo: Repository::open(src),
        }
    }

    /// Wrap an already-open repository (handy when the caller owns the cache
    /// sizing, or for sharing one open card across subsystems).
    #[must_use]
    pub fn from_repo(repo: CardRepo<S, N>) -> Self {
        Self { repo }
    }

    /// Borrow the underlying repository (the escape hatch for callers needing
    /// the full catalog surface — e.g. locating a track for playback).
    #[must_use]
    pub fn repo(&self) -> &CardRepo<S, N> {
        &self.repo
    }

    /// Whether the source holds a readable, current-version `.soulidx`. `false`
    /// distinguishes a stale / missing / corrupt index from a genuinely empty
    /// library — both report zero counts, but only the latter is readable.
    #[must_use]
    pub fn is_readable(&self) -> bool {
        self.repo.catalog().is_current()
    }

    /// Number of items on `axis` (the same value [`Library::count`] returns).
    #[must_use]
    pub fn count_axis(&self, axis: Axis) -> usize {
        self.axis_len(axis) as usize
    }

    fn axis_len(&self, axis: Axis) -> u32 {
        let cat = self.repo.catalog();
        match axis {
            Axis::Albums => self.repo.albums().count(),
            // Songs are the flat title order; its length equals the track count.
            Axis::Songs => self.repo.tracks().count(),
            Axis::Artists => self.repo.artists().count(),
            Axis::Playlists => cat.playlist_count(),
            Axis::Genres => cat.genre_count(),
        }
    }

    /// Resolve the row at `index` within `axis` into the caller-owned `out`,
    /// returning `true` when the row exists (`false` for an out-of-range index
    /// or a corrupt record). On success `out.name()` / `out.detail()` carry the
    /// row; on failure `out` is left empty.
    ///
    /// Name resolution per axis:
    /// * **Albums** → album title; detail = album-artist display name.
    ///   (`Albums` iterate in baked [`AlbumId`] order.)
    /// * **Songs** → track title; detail = track-artist display name.
    ///   (`Songs` iterate the pre-baked [`BrowseAxis::Title`] order.)
    /// * **Artists** → artist display name; no detail.
    /// * **Genres** → genre display name; no detail.
    /// * **Playlists** → playlist name; detail = "N songs" / "1 song".
    ///
    /// [`AlbumId`]: soul_audio_catalog::AlbumId
    pub fn resolve(&self, axis: Axis, index: usize, out: &mut RowScratch) -> bool {
        out.reset();
        let Ok(idx) = u32::try_from(index) else {
            return false;
        };
        if idx >= self.axis_len(axis) {
            return false;
        }
        let cat = self.repo.catalog();
        match axis {
            Axis::Albums => {
                let Ok(rec) = self.repo.albums().by_id(idx) else {
                    return false;
                };
                out.name_len = cat.resolve_str(rec.title, &mut out.name).unwrap_or(0);
                // The `&mut out.detail` borrow ends with this statement, so the
                // flag fields below are free to be set (no overlapping borrow).
                let detail = cat
                    .artist_name(rec.album_artist, &mut out.detail)
                    .unwrap_or(0);
                out.set_detail(detail);
            }
            Axis::Songs => {
                let Ok(tid) = cat.order(BrowseAxis::Title, idx) else {
                    return false;
                };
                let Ok(rec) = self.repo.tracks().by_id(tid) else {
                    return false;
                };
                out.name_len = cat.resolve_str(rec.title, &mut out.name).unwrap_or(0);
                let detail = cat.artist_name(rec.artist, &mut out.detail).unwrap_or(0);
                out.set_detail(detail);
            }
            Axis::Artists => {
                out.name_len = self.repo.artists().name(idx, &mut out.name).unwrap_or(0);
            }
            Axis::Genres => {
                out.name_len = cat.genre_name(idx, &mut out.name).unwrap_or(0);
            }
            Axis::Playlists => {
                out.name_len = cat.playlist_name(idx, &mut out.name).unwrap_or(0);
                out.detail_len = fmt_song_count(cat.playlist_len(idx), &mut out.detail);
                out.has_detail = true;
            }
        }
        true
    }

    /// Resolve the row at `index` within `axis` into a transient scratch and
    /// hand it to `f` as a [`Row`], returning `f`'s result (or `None` when the
    /// row does not exist). The borrow lives only for the `f` call, so this is
    /// safe and callable any number of times — the ergonomic path for drawing
    /// one row at a time.
    pub fn row_with<R>(&self, axis: Axis, index: usize, f: impl FnOnce(Row<'_>) -> R) -> Option<R> {
        let mut scratch = RowScratch::new();
        self.resolve(axis, index, &mut scratch)
            .then(|| f(scratch.as_row()))
    }
}

/// Write "`n` songs" (or "1 song") into `buf`, returning the byte length. Pure
/// integer→ASCII, no alloc.
fn fmt_song_count(n: u32, buf: &mut [u8]) -> usize {
    let mut digits = [0u8; 10];
    let mut d = 0;
    let mut v = n;
    loop {
        digits[d] = b'0' + (v % 10) as u8;
        d += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let mut pos = 0;
    let mut push = |b: u8, pos: &mut usize| {
        if *pos < buf.len() {
            buf[*pos] = b;
            *pos += 1;
        }
    };
    for &digit in digits[..d].iter().rev() {
        push(digit, &mut pos);
    }
    let suffix: &[u8] = if n == 1 { b" song" } else { b" songs" };
    for &b in suffix {
        push(b, &mut pos);
    }
    pos
}

impl<S: SeekSource, const N: usize> Library for SdLibrary<S, N> {
    fn count(&self, axis: Axis) -> usize {
        self.axis_len(axis) as usize
    }

    fn row(&self, _axis: Axis, _index: usize) -> Option<Row<'_>> {
        // A lazy, no-alloc SD reader cannot hand back a `&'self str` borrow of a
        // freshly-decoded row (see the module docs: E0515 / unstable cell_leak).
        // Screens must resolve into a caller-owned `RowScratch` via
        // `SdLibrary::resolve` / `SdLibrary::row_with` instead.
        None
    }

    fn cover(&self, _axis: Axis, _index: usize, _px: u32) -> Option<&[u8]> {
        // TODO: art.blob 1-bpp 200x200 -> Gray4
        // (also subject to the same &'self borrow problem as `row` — a decoded
        // cover will have to be written into a caller-owned buffer, not returned
        // as a borrow of the library).
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soul_audio_catalog::{PackedDate, NO_FOLDER};
    use soul_audio_core::SliceSource;
    use soul_audio_index::build::{
        write_index, AlbumMeta, CatalogInput, FolderInput, PlaylistInput, TrackInput,
    };

    /// A tiny, hand-built catalog: 3 artists, 2 genres, 2 albums, 4 tracks,
    /// 2 playlists — enough to exercise every axis with known real names.
    fn fixture_bytes() -> Vec<u8> {
        let track =
            |title: &str, artist: u32, album: u32, genre: u32, folder: u32, no: u16| TrackInput {
                title: title.into(),
                artist,
                album,
                genre,
                folder,
                track_no: no,
                disc_no: 1,
                duration_ms: 200_000,
                sample_rate: 44_100,
                bits_per_sample: 16,
                channels: 2,
                file_name: format!("{no:02} - {title}.flac"),
                ..Default::default()
            };

        let input = CatalogInput {
            artists: vec![
                "Radiohead".into(),
                "Daft Punk".into(),
                "Boards of Canada".into(),
            ],
            genres: vec!["Electronic".into(), "Rock".into()],
            folders: vec![
                FolderInput {
                    path: String::new(),
                    parent: NO_FOLDER,
                },
                FolderInput {
                    path: "In Rainbows".into(),
                    parent: 0,
                },
                FolderInput {
                    path: "Discovery".into(),
                    parent: 0,
                },
            ],
            albums: vec![
                AlbumMeta {
                    title: "In Rainbows".into(),
                    album_artist: 0,
                    original_date: PackedDate::from_year(2007),
                    folder: 1,
                    disc_count: 1,
                    ..Default::default()
                },
                AlbumMeta {
                    title: "Discovery".into(),
                    album_artist: 1,
                    original_date: PackedDate::from_year(2001),
                    folder: 2,
                    disc_count: 1,
                    ..Default::default()
                },
            ],
            tracks: vec![
                track("15 Step", 0, 0, 1, 1, 1),
                track("Nude", 0, 0, 1, 1, 2),
                track("One More Time", 1, 1, 0, 2, 1),
                track("Aerodynamic", 1, 1, 0, 2, 2),
            ],
            playlists: vec![
                PlaylistInput {
                    name: "Favourites".into(),
                    tracks: vec![0, 2, 3],
                },
                PlaylistInput {
                    name: "Chill".into(),
                    tracks: vec![1],
                },
            ],
            ..Default::default()
        };
        write_index(&input).expect("bake fixture index")
    }

    /// Every (name, detail) pair on an axis, in index order.
    fn rows<S: SeekSource, const N: usize>(
        lib: &SdLibrary<S, N>,
        axis: Axis,
    ) -> Vec<(String, Option<String>)> {
        (0..lib.count_axis(axis))
            .map(|i| {
                let mut s = RowScratch::new();
                assert!(lib.resolve(axis, i, &mut s), "{axis:?}[{i}] should resolve");
                (s.name().to_owned(), s.detail().map(str::to_owned))
            })
            .collect()
    }

    #[test]
    fn counts_and_names_resolve_on_every_axis() {
        let bytes = fixture_bytes();
        let lib = SdLibrary::<_, 0>::new(SliceSource::new(&bytes));
        assert!(lib.is_readable(), "fixture is a valid current index");

        // Albums — title + album-artist detail.
        assert_eq!(lib.count(Axis::Albums), 2);
        let albums = rows(&lib, Axis::Albums);
        assert!(albums.contains(&("In Rainbows".into(), Some("Radiohead".into()))));
        assert!(albums.contains(&("Discovery".into(), Some("Daft Punk".into()))));

        // Songs — title + artist detail, in title order (count == track count).
        assert_eq!(lib.count(Axis::Songs), 4);
        let songs = rows(&lib, Axis::Songs);
        assert!(songs.contains(&("15 Step".into(), Some("Radiohead".into()))));
        assert!(songs.contains(&("Nude".into(), Some("Radiohead".into()))));
        assert!(songs.contains(&("One More Time".into(), Some("Daft Punk".into()))));
        assert!(songs.contains(&("Aerodynamic".into(), Some("Daft Punk".into()))));

        // Artists — name, no detail.
        assert_eq!(lib.count(Axis::Artists), 3);
        let artists = rows(&lib, Axis::Artists);
        let artist_names: Vec<&str> = artists.iter().map(|(n, _)| n.as_str()).collect();
        for want in ["Radiohead", "Daft Punk", "Boards of Canada"] {
            assert!(artist_names.contains(&want), "missing artist {want}");
        }
        assert!(
            artists.iter().all(|(_, d)| d.is_none()),
            "artists carry no detail line"
        );

        // Genres — name, no detail.
        assert_eq!(lib.count(Axis::Genres), 2);
        let genre_names: Vec<String> = rows(&lib, Axis::Genres)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert!(genre_names.contains(&"Electronic".to_string()));
        assert!(genre_names.contains(&"Rock".to_string()));

        // Playlists — name + "N songs" detail (singular at 1).
        assert_eq!(lib.count(Axis::Playlists), 2);
        let playlists = rows(&lib, Axis::Playlists);
        assert!(playlists.contains(&("Favourites".into(), Some("3 songs".into()))));
        assert!(playlists.contains(&("Chill".into(), Some("1 song".into()))));
    }

    #[test]
    fn row_with_hands_back_a_real_row_and_out_of_range_is_none() {
        let bytes = fixture_bytes();
        let lib = SdLibrary::<_, 0>::new(SliceSource::new(&bytes));

        let name = lib.row_with(Axis::Albums, 0, |r| r.name.to_owned());
        assert!(matches!(name.as_deref(), Some("In Rainbows" | "Discovery")));

        assert!(lib.row_with(Axis::Albums, 99, |_| ()).is_none());
        let mut s = RowScratch::new();
        assert!(!lib.resolve(Axis::Songs, 999, &mut s));
        assert_eq!(s.name(), "");
        assert_eq!(s.detail(), None);
    }

    #[test]
    fn borrow_returning_row_and_cover_are_intentionally_none() {
        // Documented contract: the borrow-returning trait methods cannot be
        // satisfied by a lazy no-alloc reader; screens use resolve/row_with.
        let bytes = fixture_bytes();
        let lib = SdLibrary::<_, 0>::new(SliceSource::new(&bytes));
        assert!(lib.row(Axis::Albums, 0).is_none());
        assert!(lib.cover(Axis::Albums, 0, 200).is_none());
    }

    #[test]
    fn empty_source_is_an_empty_library_without_panicking() {
        let empty: [u8; 0] = [];
        let lib = SdLibrary::<_, 0>::new(SliceSource::new(&empty));
        assert!(!lib.is_readable(), "no index present");
        for axis in Axis::ALL {
            assert_eq!(lib.count(axis), 0, "{axis:?}");
            assert!(lib.is_empty(axis));
            assert!(lib.row(axis, 0).is_none());
            let mut s = RowScratch::new();
            assert!(!lib.resolve(axis, 0, &mut s));
            assert!(lib.row_with(axis, 0, |_| ()).is_none());
        }
    }

    #[test]
    fn garbage_and_truncated_sources_read_as_empty() {
        // Pure garbage: wrong magic.
        let garbage = [0xFFu8; 64];
        let lib = SdLibrary::<_, 0>::new(SliceSource::new(&garbage));
        assert!(!lib.is_readable());
        for axis in Axis::ALL {
            assert_eq!(lib.count(axis), 0);
        }

        // A valid index cut in half: the structural validation fails, so it too
        // opens empty rather than reading past the end.
        let full = fixture_bytes();
        let half = &full[..full.len() / 2];
        let lib = SdLibrary::<_, 0>::new(SliceSource::new(half));
        assert!(!lib.is_readable());
        for axis in Axis::ALL {
            assert_eq!(lib.count(axis), 0, "truncated {axis:?}");
        }
    }
}
