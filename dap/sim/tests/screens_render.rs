//! Full-screen render smoke test for the Now-Playing screen against the real
//! [`SimDisplay`] framebuffer -- proof that [`now_playing::render`] actually
//! draws ink into an 800x480 `Gray4` panel, plus a PNG artifact dumped for
//! eyeballing (not a golden/pixel-diff -- `dap-core`'s own
//! `now_playing::tests` already cover pixel-level behavior against a tiny
//! in-memory `DrawTarget`; this is the one place that exercises the real
//! panel size and dumps something a human can look at).

use dap_core::screens::now_playing::{self, NowPlayingView};
use dap_sim::SimDisplay;

#[test]
fn now_playing_renders_non_blank_and_dumps_png() {
    let mut d = SimDisplay::new();
    let view = NowPlayingView {
        title: "Golden Hour",
        elapsed_s: 73,
        total_s: 212,
        volume: 0.60,
        battery_permille: 820,
        playing: true,
        time: "14:30",
    };
    now_playing::render(&mut d, &view).expect("render must succeed against a healthy display");

    assert!(d.non_blank_pixel_count() > 0, "now-playing must draw ink");
    assert!(
        d.coverage() > 0.0 && d.coverage() < 1.0,
        "a real screen draws neither nothing nor a solid fill, got coverage {}",
        d.coverage()
    );

    // Artifact, not a golden: eyeballable PNG dump, not a pixel-diff gate.
    d.save_png("../target/screens_now_playing.png")
        .expect("save_png");
}
