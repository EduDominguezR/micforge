from pathlib import Path

p = Path(r"C:\mfbuild\src\presets.rs")
t = p.read_text(encoding="utf-8")
old = """const MIC_FACTORY: [MicFactory; 6] = [
    (
        "Dinámico",
"""
new = """const MIC_FACTORY: [MicFactory; 7] = [
    (
        "Mic bajo (boost)",
        [12.0, 80.0, 0.70, -45.0, -50.0, -18.0, 3.0, 8.0, 120.0, -1.0],
        0,
    ),
    (
        "Dinámico",
"""
assert old in t
t = t.replace(old, new, 1)
t = t.replace("        assert_eq!(names.len(), 14);", "        assert_eq!(names.len(), 15);", 1)
p.write_text(t, encoding="utf-8")

p = Path(r"C:\mfbuild\src\config\mod.rs")
t = p.read_text(encoding="utf-8")
repl = {
    "            gain: 6.0,": "            gain: 12.0,",
    "            gate_open: -40.0,": "            gate_open: -45.0,",
    "            gate_close: -45.0,": "            gate_close: -50.0,",
    "            gate_use_vad: false,": "            gate_use_vad: false,",
    "            denoise_strength: 1.0,": "            denoise_strength: 0.70,",
    "            threshold: -16.0,": "            threshold: -18.0,",
    "            attack: 8.0,": "            attack: 8.0,",
    "            release: 120.0,": "            release: 120.0,",
}
for a, b in repl.items():
    t = t.replace(a, b, 1)
p.write_text(t, encoding="utf-8")
print("presets ok")
