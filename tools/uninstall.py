#!/usr/bin/env python3
"""Uninstall brume-glyph."""
import os
import sys
from pathlib import Path


def main() -> None:
    script = Path(__file__).resolve().with_name("install.py")
    argv = [sys.executable, str(script), "--uninstall", *sys.argv[1:]]
    os.execv(sys.executable, argv)


if __name__ == "__main__":
    main()
