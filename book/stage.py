"""Publish only the two checked book files, even when a local build is reused."""
from pathlib import Path
from shutil import copyfile


def stage(build):
    site = build / "site"
    if site.is_symlink():
        raise ValueError(f"Unexpected symlink: {site}")
    site.mkdir(exist_ok=True)
    outputs = ("index.html", "Ambyte.pdf")
    for entry in site.iterdir():
        if entry.name not in outputs or entry.is_symlink() or not entry.is_file():
            raise ValueError(f"Unexpected entry in Pages staging directory: {entry}")
    for name in outputs:
        copyfile(build / name, site / name)


if __name__ == "__main__":
    stage(Path("build"))
