//! `library` — the music-library model the browse UI reads from, built for
//! **virtualized** retrieval: screens ask for a *count* and individual *rows by
//! index*, never a materialized list. On a real device a row lookup resolves
//! against the SD metadata index (streamed/paged); in the sim it resolves against
//! an in-memory [`FixtureLibrary`]. Either way the screen only ever realizes the
//! handful of rows currently on the panel.
//!
//! `no_std`, no alloc, dependency-free.

/// A browse axis — the five library views in the reference nav.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Albums, by title.
    Albums,
    /// Songs/tracks, by title.
    Songs,
    /// Artists.
    Artists,
    /// Playlists.
    Playlists,
    /// Genres.
    Genres,
}

impl Axis {
    /// Every axis, in nav order.
    pub const ALL: [Axis; 5] = [
        Axis::Albums,
        Axis::Songs,
        Axis::Artists,
        Axis::Playlists,
        Axis::Genres,
    ];

    /// The localized heading message for this axis.
    #[must_use]
    pub const fn heading(self) -> crate::i18n::Msg {
        use crate::i18n::Msg;
        match self {
            Axis::Albums => Msg::Albums,
            Axis::Songs => Msg::Songs,
            Axis::Artists => Msg::Artists,
            Axis::Playlists => Msg::Playlists,
            Axis::Genres => Msg::Genres,
        }
    }
}

/// One list row, resolved on demand: a primary `name` plus an optional secondary
/// `detail` line (artist, year, "N songs, M min", …). Borrows from whatever holds
/// the strings (a static table, or a [`RowScratch`] for lazy readers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row<'a> {
    /// Primary label (album/song/artist/playlist/genre name).
    pub name: &'a str,
    /// Secondary label, shown muted under `name` (e.g. artist, or "12 songs").
    pub detail: Option<&'a str>,
}

/// Max bytes a [`RowScratch`] holds for a row's name / detail. Generous for real
/// titles including multi-byte (CJK) names; an over-long string is truncated on a
/// char boundary (lists elide visually anyway).
const ROW_NAME_CAP: usize = 256;
const ROW_DETAIL_CAP: usize = 128;

/// A caller-owned buffer a [`Library`] resolves a row *into* — the no-alloc way to
/// read a row whose strings can't be borrowed from the library (a lazy SD reader
/// decodes each row on demand and can't hand back a `&'self str`). Fill it with
/// [`Library::row_into`], then borrow it as a [`Row`] via [`as_row`](Self::as_row).
#[derive(Debug, Clone, Copy)]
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

    /// The resolved primary label (empty before a successful resolve).
    #[must_use]
    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len]).unwrap_or("")
    }

    /// The resolved secondary label, or `None` for an axis without one.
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

    /// Clear to the empty state (called at the start of every resolve).
    pub(crate) fn reset(&mut self) {
        self.name_len = 0;
        self.detail_len = 0;
        self.has_detail = false;
    }

    /// Set the name by copying `s` (truncated to the buffer on a char boundary).
    pub(crate) fn set_name(&mut self, s: &str) {
        self.name_len = copy_str(&mut self.name, s);
    }

    /// Set (or clear) the detail from `&str`.
    pub(crate) fn set_detail(&mut self, s: Option<&str>) {
        match s {
            Some(d) => {
                self.detail_len = copy_str(&mut self.detail, d);
                self.has_detail = self.detail_len > 0;
            }
            None => {
                self.detail_len = 0;
                self.has_detail = false;
            }
        }
    }

    /// Fill the name buffer via `f` (which writes into it and returns the byte
    /// length) — the path for readers that render a string straight into a buffer.
    pub(crate) fn fill_name(&mut self, f: impl FnOnce(&mut [u8]) -> usize) {
        self.name_len = f(&mut self.name).min(ROW_NAME_CAP);
    }

    /// Fill the detail buffer via `f`; a zero length leaves the detail absent.
    pub(crate) fn fill_detail(&mut self, f: impl FnOnce(&mut [u8]) -> usize) {
        let n = f(&mut self.detail).min(ROW_DETAIL_CAP);
        if n > 0 {
            self.detail_len = n;
            self.has_detail = true;
        }
    }
}

impl Default for RowScratch {
    fn default() -> Self {
        Self::new()
    }
}

/// Copy `s` into `buf` up to capacity, backing off to a UTF-8 char boundary;
/// returns the byte length written.
fn copy_str(buf: &mut [u8], s: &str) -> usize {
    let mut n = s.len().min(buf.len());
    while n > 0 && !s.is_char_boundary(n) {
        n -= 1;
    }
    buf[..n].copy_from_slice(&s.as_bytes()[..n]);
    n
}

/// The library the UI reads. Implemented by [`FixtureLibrary`] (sim) and, on the
/// device, by the SD metadata index.
///
/// The contract is deliberately **random-access + windowed**: a screen calls
/// [`count`](Self::count) once, then [`row`](Self::row) for just the visible
/// indices. An implementation is free to resolve each `row` lazily (seek the
/// index, read one record) so a 10 000-track library never materializes in RAM.
pub trait Library {
    /// How many items the `axis` has.
    fn count(&self, axis: Axis) -> usize;

    /// The row at `index` within `axis`, or `None` if out of range.
    fn row(&self, axis: Axis, index: usize) -> Option<Row<'_>>;

    /// Resolve the row at `index` within `axis` into the caller-owned `out`,
    /// returning `true` on success. This is the buffer-passing counterpart to
    /// [`row`](Self::row) — the read path screens use, because it also works for a
    /// lazy reader that can't return a `&'self`-borrowed [`Row`]. The default
    /// bridges [`row`] (fine when rows are borrowable, e.g. a static table); a lazy
    /// reader overrides this and leaves `row` returning `None`.
    fn row_into(&self, axis: Axis, index: usize, out: &mut RowScratch) -> bool {
        out.reset();
        match self.row(axis, index) {
            Some(r) => {
                out.set_name(r.name);
                out.set_detail(r.detail);
                true
            }
            None => false,
        }
    }

    /// `true` if `axis` is empty.
    fn is_empty(&self, axis: Axis) -> bool {
        self.count(axis) == 0
    }

    /// `Gray4` cover-art bytes for `(axis, index)` scaled to `px`×`px`, or `None`
    /// when there is no artwork (the default — screens then draw a placeholder).
    ///
    /// The bytes are an `embedded-graphics`
    /// [`ImageRaw`](embedded_graphics::image::ImageRaw)`<Gray4>`: `px` pixels wide,
    /// 4 bpp (2 px/byte, high nibble left). On the device these resolve against
    /// the SD art index; in the sim, against the host cover pipeline.
    fn cover(&self, _axis: Axis, _index: usize, _px: u32) -> Option<&[u8]> {
        None
    }
}

/// An in-memory sample library for the sim/gallery and tests — a stand-in until
/// the SD metadata index is wired. Holds static `(name, detail)` rows per axis.
#[derive(Debug, Clone, Copy, Default)]
pub struct FixtureLibrary;

/// `(name, detail)` sample rows per axis.
type Rows = &'static [(&'static str, Option<&'static str>)];

const ALBUMS: Rows = &[
    ("Funky Stuff (1975)", Some("Jiro Inagaki & Soul Media")),
    ("Scenery (1976)", Some("Ryo Fukui")),
    ("Green (1986)", Some("Hiroshi Yoshimura")),
    ("Cat (1976)", Some("Hiroshi Suzuki")),
    ("In Rainbows (2007)", Some("Radiohead")),
    ("Discovery (2001)", Some("Daft Punk")),
    ("Currents (2015)", Some("Tame Impala")),
];
const SONGS: Rows = &[
    ("CREEK", Some("Hiroshi Yoshimura")),
    ("FEEL", Some("Hiroshi Yoshimura")),
    ("One Of These Days", Some("Pink Floyd")),
    ("Clouds", Some("Resavoir")),
    ("New Person, Same Old Mistakes", Some("Tame Impala")),
    ("Santana Part II", Some("The Equatics")),
    ("Electric Funeral", Some("Black Sabbath")),
    ("Only She Knows", Some("Loving")),
];
const ARTISTS: Rows = &[
    ("Daft Punk", None),
    ("Radiohead", None),
    ("Tame Impala", None),
    ("Kendrick Lamar", None),
    ("Boards of Canada", None),
    ("Men I Trust", None),
    ("Mac Miller", None),
    ("Yussef Dayes", None),
];
const PLAYLISTS: Rows = &[
    ("Driving home from work", Some("12 songs, 42 min")),
    ("Favourites", Some("37 songs, 1 h 12 min")),
    ("Funk within you", Some("63 songs, 5 h 29 min")),
    ("Clouds", Some("3 songs, 5 min")),
    ("Scare", Some("1 song, 40 sec")),
];
const GENRES: Rows = &[
    ("Jazz", None),
    ("Indie", None),
    ("Funk", None),
    ("Rock", None),
    ("Metal", None),
    ("Rap", None),
];

impl FixtureLibrary {
    const fn rows(axis: Axis) -> Rows {
        match axis {
            Axis::Albums => ALBUMS,
            Axis::Songs => SONGS,
            Axis::Artists => ARTISTS,
            Axis::Playlists => PLAYLISTS,
            Axis::Genres => GENRES,
        }
    }
}

impl Library for FixtureLibrary {
    fn count(&self, axis: Axis) -> usize {
        Self::rows(axis).len()
    }

    fn row(&self, axis: Axis, index: usize) -> Option<Row<'_>> {
        Self::rows(axis)
            .get(index)
            .map(|&(name, detail)| Row { name, detail })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_counts_and_rows_resolve() {
        let lib = FixtureLibrary;
        for axis in Axis::ALL {
            let n = lib.count(axis);
            assert!(n > 0, "{axis:?} fixture should be non-empty");
            assert!(lib.row(axis, 0).is_some());
            assert!(lib.row(axis, n - 1).is_some());
            assert!(lib.row(axis, n).is_none(), "out of range is None");
        }
    }

    #[test]
    fn axis_heading_maps_to_the_right_msg() {
        use crate::i18n::Msg;
        assert_eq!(Axis::Albums.heading(), Msg::Albums);
        assert_eq!(Axis::Songs.heading(), Msg::Songs);
        assert_eq!(Axis::Genres.heading(), Msg::Genres);
    }

    #[test]
    fn albums_have_detail_artists_do_not() {
        let lib = FixtureLibrary;
        assert!(lib.row(Axis::Albums, 0).unwrap().detail.is_some());
        assert!(lib.row(Axis::Artists, 0).unwrap().detail.is_none());
    }
}
