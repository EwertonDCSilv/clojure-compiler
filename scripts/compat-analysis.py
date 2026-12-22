#!/usr/bin/env python3
"""Static and differential compatibility analysis of a Clojure code base.

Thin entry point for the `scripts/compat_analysis` package; see its README and
the `compat-analysis` agent skill for the workflow.
"""

from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent / "compat_analysis"))

from cli import main  # noqa: E402

if __name__ == "__main__":
    sys.exit(main())
