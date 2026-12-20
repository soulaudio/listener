//! A host [`Library`] backed by a real on-disk music library, for the gallery
//! mockups: real album/artist/track names and real cover art converted to the
//! panel's `Gray4` at each slot size. Read-only — it only *reads* the source
//! library, never writes to it.
//!
//! This is sim/host-only (uses `std` + the `image` crate). On the device the same
//! [`Library`] contract is served by the SD metadata + art index instead.

use std::fs;
use std::path::{Path, PathBuf};

use dap_core::library::{Axis, Library, Row};

/// Cover slot sizes (pixels) the screens request: browse thumbnail, home block,
/// now-playing hero. (The artists grid stays a placeholder for now.)
pub const SIZES: [u32; 3] = [40, 72, 248];
/// How many albums to pull in for the mockup.
const MAX_ALBUMS: usize = 10;
/// How many songs to surface (real track names across the chosen albums).
const MAX_SONGS: usize = 10;

/// One album with its cover pre-rendered to `Gray4` at each [`SIZES`] entry.
struct AlbumArt {
    title: String,
    artist: String,
    /// Packed `Gray4` covers, parallel to [`SIZES`].
    covers: Vec<Vec<u8>>,
}

/// A real-data library scanned from `root` (e.g. `E:\audio-library`).
pub struct RealLibrary {
    albums: Vec<AlbumArt>,
    songs: Vec<(String, String, usize)>, // (title, artist, album index for its cover)
    artists: Vec<String>,
    playlists: Vec<(String, String)>, // (name, "N songs, M min"-style detail)
    genres: Vec<String>,
}

impl RealLibrary {
    /// Scan `root` for albums with cover art (read-only). Returns `None` if the
    /// root is absent or no usable albums/covers are found (caller falls back to
    /// the fixture).
    pub fn load(root: &Path) -> Option<Self> {
        if !root.is_dir() {
            return None;
        }
        let mut artist_dirs: Vec<PathBuf> = fs::read_dir(root)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| !n.starts_with('.'))
                    .unwrap_or(false)
            })
            .collect();
        artist_dirs.sort();

        let mut albums: Vec<AlbumArt> = Vec::new();
        let mut songs: Vec<(String, String, usize)> = Vec::new();
        let mut artists: Vec<String> = Vec::new();

        for artist_dir in &artist_dirs {
            if albums.len() >= MAX_ALBUMS {
                break;
            }
            let artist = dir_name(artist_dir);
            // One album per artist for variety.
            let mut album_dirs: Vec<PathBuf> = fs::read_dir(artist_dir)
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            album_dirs.sort();

            for album_dir in album_dirs {
                let Some(cover_src) = find_cover(&album_dir) else {
                    continue;
                };
                let Some(covers) = render_covers(&cover_src) else {
                    continue;
                };
                let title = dir_name(&album_dir);
                let idx = albums.len();
                // A couple of real track names from this album for the Songs list.
                if songs.len() < MAX_SONGS {
                    for t in track_titles(&album_dir).into_iter().take(2) {
                        songs.push((t, artist.clone(), idx));
                        if songs.len() >= MAX_SONGS {
                            break;
                        }
                    }
                }
                albums.push(AlbumArt {
                    title,
                    artist: artist.clone(),
                    covers,
                });
                if !artists.contains(&artist) {
                    artists.push(artist.clone());
                }
                break; // next artist
            }
        }

        if albums.is_empty() {
            return None;
        }

        // Playlists + genres are user/taxonomy data, not on-disk albums — curate a
        // representative set (details stay English here; localized formatting is a
        // follow-up on the structured-stat path).
        let playlists = vec![
            (
                "Driving home from work".to_string(),
                "12 songs, 42 min".to_string(),
            ),
            ("Late night".to_string(), "23 songs, 1 h 34 min".to_string()),
            ("Focus".to_string(), "40 songs, 2 h 11 min".to_string()),
            ("Favourites".to_string(), "58 songs, 3 h 02 min".to_string()),
        ];
        let genres = ["Jazz", "Indie", "Ambient", "Hip-Hop", "Rock", "Electronic"]
            .iter()
            .map(|s| (*s).to_string())
            .collect();

        Some(RealLibrary {
            albums,
            songs,
            artists,
            playlists,
            genres,
        })
    }

    /// Index into [`SIZES`] for `px`, if it is a slot we rendered.
    fn size_index(px: u32) -> Option<usize> {
        SIZES.iter().position(|&s| s == px)
    }

    /// Coherent "now playing" data for the Home/Now-Playing mockups: the first
    /// song with its own album's title and cover (at `px`). `(track, album,
    /// artist, cover)`.
    #[must_use]
    pub fn now_playing(&self, px: u32) -> Option<(&str, &str, &str, &[u8])> {
        let song = self.songs.first()?;
        let album = self.albums.get(song.2)?;
        let si = Self::size_index(px)?;
        Some((
            song.0.as_str(),
            album.title.as_str(),
            song.1.as_str(),
            album.covers.get(si)?.as_slice(),
        ))
    }
}

impl Library for RealLibrary {
    fn count(&self, axis: Axis) -> usize {
        match axis {
            Axis::Albums => self.albums.len(),
            Axis::Songs => self.songs.len(),
            Axis::Artists => self.artists.len(),
            Axis::Playlists => self.playlists.len(),
            Axis::Genres => self.genres.len(),
        }
    }

    fn row(&self, axis: Axis, index: usize) -> Option<Row<'_>> {
        match axis {
            Axis::Albums => self.albums.get(index).map(|a| Row {
                name: &a.title,
                detail: Some(&a.artist),
            }),
            Axis::Songs => self.songs.get(index).map(|s| Row {
                name: &s.0,
                detail: Some(&s.1),
            }),
            Axis::Artists => self.artists.get(index).map(|a| Row {
                name: a,
                detail: None,
            }),
            Axis::Playlists => self.playlists.get(index).map(|p| Row {
                name: &p.0,
                detail: Some(&p.1),
            }),
            Axis::Genres => self.genres.get(index).map(|g| Row {
                name: g,
                detail: None,
            }),
        }
    }

    fn cover(&self, axis: Axis, index: usize, px: u32) -> Option<&[u8]> {
        let si = Self::size_index(px)?;
        let album_idx = match axis {
            Axis::Albums => index,
            Axis::Songs => self.songs.get(index)?.2,
            _ => return None, // artists/genres/playlists: placeholder
        };
        self.albums
            .get(album_idx)?
            .covers
            .get(si)
            .map(Vec::as_slice)
    }
}

/// The directory's file name as an owned `String`.
fn dir_name(p: &Path) -> String {
    p.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string()
}

/// Find a cover image in `album_dir`: prefer `Images/Cover.jpg`, else the first
/// `*.jpg`/`*.jpeg`/`*.png` in `Images/`, else the first such file in the album
/// folder itself.
fn find_cover(album_dir: &Path) -> Option<PathBuf> {
    let is_img = |p: &Path| {
        p.extension()
            .and_then(|e| e.to_str())
            .map(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png"))
            .unwrap_or(false)
    };
    let images = album_dir.join("Images");
    let cover = images.join("Cover.jpg");
    if cover.is_file() {
        return Some(cover);
    }
    for dir in [&images, album_dir] {
        if let Ok(rd) = fs::read_dir(dir) {
            let mut imgs: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| is_img(p))
                .collect();
            imgs.sort();
            if let Some(first) = imgs.into_iter().next() {
                return Some(first);
            }
        }
    }
    None
}

/// Real track titles parsed from an album's audio filenames (`"1-01 - Nikes.flac"`
/// → `"Nikes"`), in sorted order.
fn track_titles(album_dir: &Path) -> Vec<String> {
    let Ok(rd) = fs::read_dir(album_dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| {
                    matches!(
                        e.to_ascii_lowercase().as_str(),
                        "flac" | "mp3" | "wav" | "m4a"
                    )
                })
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|p| p.file_stem().and_then(|s| s.to_str()))
        .map(|stem| match stem.find(" - ") {
            Some(i) => stem[i + 3..].to_string(),
            None => stem.to_string(),
        })
        .collect()
}

/// Load `path`, render it to a square `Gray4` cover at each [`SIZES`] entry
/// (Floyd–Steinberg dithered to 16 levels, packed 2 px/byte for `ImageRaw`).
fn render_covers(path: &Path) -> Option<Vec<Vec<u8>>> {
    let img = image::open(path).ok()?.to_luma8();
    let mut out = Vec::with_capacity(SIZES.len());
    for &px in &SIZES {
        out.push(gray4_square(&img, px));
    }
    Some(out)
}

/// Resize `src` to `px`×`px`, Floyd–Steinberg dither to 16 gray levels, and pack
/// as an `embedded-graphics` `ImageRaw<Gray4>` buffer (2 px/byte, high nibble left).
fn gray4_square(src: &image::GrayImage, px: u32) -> Vec<u8> {
    let resized = image::imageops::resize(src, px, px, image::imageops::FilterType::Lanczos3);
    let w = px as usize;
    let h = px as usize;
    let mut buf: Vec<f32> = resized.pixels().map(|p| f32::from(p[0])).collect();
    let mut nib = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let old = buf[i].clamp(0.0, 255.0);
            let q = (old / 255.0 * 15.0).round().clamp(0.0, 15.0);
            nib[i] = q as u8;
            let err = old - q / 15.0 * 255.0;
            if x + 1 < w {
                buf[i + 1] += err * 7.0 / 16.0;
            }
            if y + 1 < h {
                if x > 0 {
                    buf[i + w - 1] += err * 3.0 / 16.0;
                }
                buf[i + w] += err * 5.0 / 16.0;
                if x + 1 < w {
                    buf[i + w + 1] += err * 1.0 / 16.0;
                }
            }
        }
    }
    let stride = (px.div_ceil(2)) as usize;
    let mut out = vec![0u8; stride * h];
    for y in 0..h {
        for x in 0..w {
            let g4 = nib[y * w + x];
            let bi = y * stride + x / 2;
            if x % 2 == 0 {
                out[bi] |= g4 << 4;
            } else {
                out[bi] |= g4;
            }
        }
    }
    out
}
