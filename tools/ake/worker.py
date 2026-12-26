"""Frozen distribution entry point. No user-provided Python or module names."""
import os
import sys

import cards
import source

if __name__ == "__main__":
    # The system curl must load its own libraries, not PyInstaller's libcrypto.
    if sys.platform == "linux" and getattr(sys, "frozen", False):
        if "LD_LIBRARY_PATH_ORIG" in os.environ:
            os.environ["LD_LIBRARY_PATH"] = os.environ["LD_LIBRARY_PATH_ORIG"]
        else:
            os.environ.pop("LD_LIBRARY_PATH", None)
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    task = sys.argv.pop(1)
    {"refresh": source.main, "cards": cards.main}[task]()
