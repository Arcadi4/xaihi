"""Frozen distribution entry point. No user-provided Python or module names."""
import sys

import cards
import source

if __name__ == "__main__":
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    task = sys.argv.pop(1)
    {"refresh": source.main, "cards": cards.main}[task]()
