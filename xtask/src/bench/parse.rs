//! Parse the firmware's `BENCH_*` RTT lines into a raw model (host, std).

use std::collections::HashMap;

#[derive(Debug, Default, PartialEq)]
pub struct Meta {
    pub panel: String,
    pub w: u32,
    pub h: u32,
    pub spi_hz: u32,
}

#[derive(Debug, Default)]
pub struct Raw {
    pub meta: Option<Meta>,
    pub selftest_clock_ms: Option<f64>,
    pub samples: Vec<(String, u64)>, // (mode, ms)
    pub mode_busy: Vec<(String, bool)>,
    pub done: bool,
}

/// `k=v k=v …` tokens after the leading tag, into a lookup map.
fn kv(rest: &str) -> HashMap<&str, &str> {
    rest.split_whitespace()
        .filter_map(|tok| tok.split_once('='))
        .collect()
}

pub fn parse_lines(text: &str) -> Raw {
    let mut raw = Raw::default();
    for line in text.lines() {
        // RTT lines look like `[INFO ] BENCH_SAMPLE mode=full run=0 ms=1823 (...)`.
        let Some(idx) = line.find("BENCH") else {
            continue;
        };
        let line = &line[idx..];
        let (tag, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let m = kv(rest);
        match tag {
            "BENCH_META" => {
                raw.meta = Some(Meta {
                    panel: (*m.get("panel").unwrap_or(&"?")).to_string(),
                    w: m.get("w").and_then(|v| v.parse().ok()).unwrap_or(0),
                    h: m.get("h").and_then(|v| v.parse().ok()).unwrap_or(0),
                    spi_hz: m.get("spi_hz").and_then(|v| v.parse().ok()).unwrap_or(0),
                });
            }
            "BENCH_SELFTEST" => {
                if m.get("check") == Some(&"clock") {
                    raw.selftest_clock_ms = m.get("measured_ms").and_then(|v| v.parse().ok());
                }
            }
            "BENCH_SAMPLE" => {
                if let (Some(mode), Some(ms)) = (
                    m.get("mode"),
                    m.get("ms").and_then(|v| v.parse::<u64>().ok()),
                ) {
                    raw.samples.push(((*mode).to_string(), ms));
                }
            }
            "BENCH_MODE" => {
                if let Some(mode) = m.get("mode") {
                    let busy = m.get("busy_asserted") == Some(&"true");
                    raw.mode_busy.push(((*mode).to_string(), busy));
                }
            }
            "BENCH_DONE" => raw.done = true,
            _ => {}
        }
    }
    raw
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_full_run() {
        let text = "\
[INFO ] BENCH_META panel=Waveshare37 w=280 h=480 spi_hz=15000000 profile=release (x)
[INFO ] BENCH_SELFTEST check=clock measured_ms=1001 expected_ms=1000 (x)
[INFO ] BENCH_SAMPLE mode=partial_full run=0 ms=298 (x)
[INFO ] BENCH_SAMPLE mode=partial_full run=1 ms=302 (x)
[INFO ] BENCH_MODE mode=partial_full busy_asserted=true (x)
[INFO ] BENCH_DONE (x)";
        let raw = parse_lines(text);
        assert_eq!(raw.meta.as_ref().unwrap().w, 280);
        assert_eq!(raw.meta.as_ref().unwrap().spi_hz, 15_000_000);
        assert_eq!(raw.selftest_clock_ms, Some(1001.0));
        assert_eq!(
            raw.samples,
            vec![("partial_full".into(), 298), ("partial_full".into(), 302)]
        );
        assert_eq!(raw.mode_busy, vec![("partial_full".into(), true)]);
        assert!(raw.done);
    }
}
