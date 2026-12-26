#!/usr/bin/env python3
"""Writes THIRD-PARTY.txt: the licences of what is built into the program."""
import json, pathlib, subprocess, sys
root = pathlib.Path(__file__).resolve().parent.parent
FREE = {"MIT", "Apache-2.0", "Zlib", "Unicode-3.0", "Unlicense"}
def run(*c): return subprocess.run(c, cwd=root, check=True, capture_output=True, text=True).stdout
meta = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "aarch64-apple-darwin"))
linked = {l.strip() for l in run("cargo", "tree", "--locked", "-e", "normal,no-proc-macro", "--target", "aarch64-apple-darwin", "--prefix", "none", "--format", "{p}").splitlines()}
linked = {tuple(l.split()[:2]) for l in linked if l}
out = ["quiet-hand is under the MIT licence, see LICENSE. Built into it are the Rust standard library",
       "(MIT or Apache-2.0, https://github.com/rust-lang/rust, notices in its COPYRIGHT file) and:", ""]
texts = {}
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if (p["name"], "v" + p["version"]) not in linked or p["source"] is None: continue
    # At least one of the licences on offer has to be a free one, and all of an "AND".
    for part in p["license"].replace("/", " OR ").split(" AND "):
        if not FREE & set(part.strip(" ()").replace("(", "").replace(")", "").split(" OR ")): sys.exit(f"{p['name']}: {p['license']}")
    out.append(f"{p['name']} {p['version']}, {p['license']}, {p['repository']}")
    folder = pathlib.Path(p["manifest_path"]).parent
    for f in sorted(folder.iterdir()):
        if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")):
            texts.setdefault(f.read_text(errors="replace").strip(), []).append(p["name"])
    if not any(p["name"] in names for names in texts.values()):
        # The objc2 crates are packed without the text; it is from their repository.
        if "madsmtm/objc2" not in p["repository"]: sys.exit(f"{p['name']} comes without the text of its licence")
        texts.setdefault((root / "scripts/licences/objc2.txt").read_text().strip(), []).append(p["name"])
for text, names in texts.items(): out += ["", "-" * 90, "For " + ", ".join(names), "", text]
(root / "THIRD-PARTY.txt").write_text("\n".join(out) + "\n")
