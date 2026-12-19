//! Parse `llvm-size` / `llvm-nm` / `llvm-readobj --stack-sizes` output (host, std).

/// Parse `llvm-size -A -d` section table → `(name, size_bytes)`.
pub fn sections(text: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if !t.starts_with('.') {
            continue;
        }
        let mut it = t.split_whitespace();
        let name = it.next().unwrap_or("").to_string();
        if let Some(sz) = it.next().and_then(|s| s.parse::<u64>().ok()) {
            out.push((name, sz));
        }
    }
    out
}

/// A RAM static: a `.bss`/`.data` symbol.
pub struct Static {
    pub name: String,
    pub size: u64,
    /// `'b'` = `.bss` (zero-init), `'d'` = `.data` (initialized).
    pub kind: char,
}

/// Parse `llvm-nm --print-size --size-sort --radix=d` → RAM statics, biggest first.
pub fn statics(text: &str) -> Vec<Static> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let (_addr, size, ty) = (it.next(), it.next(), it.next());
        let name = it.next().unwrap_or("");
        let (Some(size), Some(ty)) = (size.and_then(|s| s.parse::<u64>().ok()), ty) else {
            continue;
        };
        let kind = ty.chars().next().unwrap_or('?').to_ascii_lowercase();
        if (kind == 'b' || kind == 'd') && size > 0 {
            out.push(Static {
                name: demangle(name),
                size,
                kind,
            });
        }
    }
    out.sort_by(|a, b| b.size.cmp(&a.size));
    out
}

/// Parse `llvm-readobj --stack-sizes --elf-output-style=JSON` → `(function, frame_bytes)`,
/// biggest first. Degrades to empty on an unexpected shape; frames ≥ 256 KiB are dropped
/// as parse noise (no real function frame is that large on this target).
pub fn stack_frames(json: &str) -> Vec<(String, u64)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect(&v, &mut out);
    out.retain(|(_, s)| *s < 256 * 1024);
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out.dedup();
    out
}

fn collect(v: &serde_json::Value, out: &mut Vec<(String, u64)>) {
    match v {
        serde_json::Value::Array(a) => a.iter().for_each(|e| collect(e, out)),
        serde_json::Value::Object(m) => {
            // llvm-readobj JSON: `{"Entry": {"Functions": ["name"], "Size": N}}`.
            let name = m
                .get("Name")
                .and_then(serde_json::Value::as_str)
                .or_else(|| m.get("Function").and_then(serde_json::Value::as_str))
                .or_else(|| {
                    m.get("Functions")
                        .and_then(serde_json::Value::as_array)
                        .and_then(|a| a.first())
                        .and_then(serde_json::Value::as_str)
                });
            let size = m.get("Size").and_then(serde_json::Value::as_u64);
            if let (Some(n), Some(s)) = (name, size) {
                if s > 0 {
                    out.push((demangle(n), s));
                }
            }
            m.values().for_each(|e| collect(e, out));
        }
        _ => {}
    }
}

/// Best-effort shorten of a mangled symbol to its last readable segment(s) — the raw
/// v0/legacy mangling is unreadable in a table. Keeps the tail after the crate hash.
fn demangle(sym: &str) -> String {
    // Legacy `_ZN..17hHEX E` or v0 `_R..` — just surface the crate + a trailing chunk so
    // the table is scannable (e.g. "soul_audio_core..MatroskaDecoder..new_in").
    let s = sym.trim_start_matches('_');
    let crate_hint = [
        "soul_audio_core",
        "dap_core",
        "board_h7a3",
        "soul_audio_engine",
        "embassy_executor",
        "eink_ui",
        "epd_ssd167x",
    ]
    .into_iter()
    .find(|c| s.contains(c));
    match crate_hint {
        Some(c) => {
            // Grab a readable tail: the crate name + up to ~48 following chars.
            let i = s.find(c).unwrap_or(0);
            let tail = &s[i..];
            let end = tail.len().min(64);
            tail[..end].to_string()
        }
        None if sym.len() > 64 => format!("{}…", &sym[..64]),
        None => sym.to_string(),
    }
}
