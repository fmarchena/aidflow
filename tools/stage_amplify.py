"""Prepare a fresh standalone static frontend project for Amplify Gen 3."""
import argparse
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CATALOG = ("distances.json", "places.json", "detours.json")
ROOT_FILES = {
    ".amplifyignore", "amplify.jsonc", "index.html", "package.json",
    "package-lock.json", "tsconfig.json", "vite.config.ts",
    "public/NOTICE.txt", "public/mark.svg",
}


def stage(dest):
    if dest == ROOT or ROOT in dest.parents:
        raise ValueError("Choose a new directory outside the checkout")
    tracked = subprocess.check_output(
        ["git", "ls-files", "-z", "--", "web"], cwd=ROOT
    ).decode().split("\0")
    dest.mkdir(mode=0o700, parents=True, exist_ok=False)
    for name in tracked:
        if not name:
            continue
        rel = Path(name).relative_to("web")
        if str(rel) not in ROOT_FILES and not (
            rel.parts[0] == "src" and rel.suffix in {".ts", ".css", ".vue", ".json"}
        ):
            continue
        src = ROOT / name
        if src.resolve() != src:
            raise ValueError(f"Refusing symlink {name}")
        data = src.read_text(encoding="utf-8")
        if rel.suffix in (".ts", ".vue"):
            for catalog in CATALOG:
                data = data.replace("../../api/src/" + catalog, "./catalog/" + catalog)
            if "../api/" in data:
                raise ValueError(f"Unsupported API dependency in {name}")
        dst = dest / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_text(data, encoding="utf-8")
    for name in ROOT_FILES:
        if not (dest / name).is_file():
            raise ValueError(f"Missing required file {name}")
    folder = dest / "src" / "catalog"
    folder.mkdir()
    for name in CATALOG:
        src = ROOT / "api" / "src" / name
        if src.resolve() != src:
            raise ValueError(f"Refusing symlink {name}")
        (folder / name).write_bytes(src.read_bytes())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    stage(parser.parse_args().directory.resolve())
