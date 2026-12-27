#!/usr/bin/env bash
# Check both platforms' sources, including cfg-disabled FFI.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
from pathlib import Path
import re, sys

src = Path("crates/zant/src")
host = Path("crates/zant-hot-host/src")
core = sorted(p for p in (src/"core").rglob("*.rs") if "crate::components" in p.read_text(encoding="utf8"))
print(f"core -> components: {len(core)} / 6 files")
if len(core) > 6:
    sys.exit("\n".join(map(str, core)))

abi = src/"hot/abi.rs"
boundaries = {abi, host/"abi.rs", host/"library.rs"}
files = set(host.rglob("*.rs")) | set(src.rglob("hot.rs")) | set(src.glob("**/hot/**/*.rs"))
files.update({src/"lib.rs", Path("crates/zant-sys/src/hot.rs")})
blocks = 0
for p in sorted(files):
    source = p.read_text(encoding="utf8")
    lines = source.splitlines()
    code = re.sub(r"//[^\n]*", "", source)
    operations = code
    # The host opts in only for ABI and loader modules. Framework exceptions
    # are item-level, on the raw entry functions, never on mod hot.
    if p == host/"main.rs":
        code = re.sub(r"#\[allow\(unsafe_code\)\]\s*mod (abi|library);", "", code)
    elif p == src/"lib.rs":
        code = re.sub(r"#\[allow\(unsafe_code\)\]\s*pub mod (image|platform|renderer);", "", code)
    elif p == abi:
        code = re.sub(r'#\[allow\(unsafe_code\)\]\s*(?=pub unsafe (?:extern "C" )?fn (state_text|api_save|api_notice|api_destroy)\b)', "", code)
    if re.search(r"#\s*!?\s*\[\s*(?:allow|expect|cfg_attr)\b[^\]]*unsafe_code",code):
        sys.exit(f"{p}: broad unsafe allowance")
    for block in re.finditer(r"\bunsafe\s*\{", operations):
        if p not in boundaries:
            sys.exit(f"{p}: unsafe outside hot ABI boundary")
        line = operations.count("\n", 0, block.start())
        if not any("// SAFETY:" in comment for comment in lines[max(0,line-3):line]):
            sys.exit(f"{p}:{line+1}: missing SAFETY explanation")
        body = operations[block.end():].split("}",1)[0].strip()
        if "{" in body or ";" in body.rstrip(";") or len(body.splitlines()) > 8:
            sys.exit(f"{p}: limit each unsafe block to one FFI operation")
        blocks += 1
    if p not in boundaries and re.search(r'\bunsafe\s+(?:impl|fn|trait|extern\s+"[^"]+"\s+fn\s+\w)',code):
        sys.exit(f"{p}: unexpected unsafe declaration")
print(f"hot unsafe: {len(files)} files scanned, {blocks} blocks in {len(boundaries)} boundary files")
PY
