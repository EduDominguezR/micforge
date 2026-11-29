from pathlib import Path
p = Path(r"C:\mfbuild\src\presets.rs")
t = p.read_text(encoding="utf-8")
old = """            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let path = std::env::temp_dir().join(format!("micforge-test-{}-{stamp}", std::process::id()));
"""
new = """            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "micforge-test-{}-{serial}",
                std::process::id()
            ));
"""
assert old in t
t = t.replace(old, new, 1)
p.write_text(t, encoding="utf-8")
print("ok")
