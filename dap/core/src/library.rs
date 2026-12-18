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
/// `detail` line (artist, year, "N songs, M min", …). Borrows from the library so
/// no copy is made for the window currently on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row<'a> {
    /// Primary label (album/song/artist/playlist/genre name).
    pub name: &'a str,
    /// Secondary label, shown muted under `name` (e.g. artist, or "12 songs").
    pub detail: Option<&'a str>,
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
