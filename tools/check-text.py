from pathlib import Path
import subprocess


root = Path(__file__).resolve().parents[1]
paths = subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
extensions = {".rs", ".slint", ".toml", ".md", ".txt", ".py", ".ps1", ".sh", ".yml", ".svg", ".lock"}
markers = ("\u00c3\u00a1", "\u00c3\u00a9", "\u00c3\u00b1", "\u00c3\u00b3", "\u00c2\u00b7", "\ufffd")
errors = []
for name in paths.decode("utf-8").split("\0"):
    path = root / name
    if name.startswith(("tools/archivo/", "docs/archivo/")) or path.suffix not in extensions:
        continue
    try:
        lines = path.read_text(encoding="utf-8-sig").splitlines()
    except (OSError, UnicodeError) as error:
        errors.append(f"{name}: {error}")
        continue
    errors.extend(f"{name}:{i}: revisar UTF-8" for i, line in enumerate(lines, 1)
                  if any(marker in line for marker in markers))
if errors:
    raise SystemExit("\n".join(errors))
