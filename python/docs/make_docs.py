"""
Build the HTML API documentation for the griphos Python package with pdoc.

Usage, with the package installed (e.g. via `maturin develop`) and pdoc installed (`pip install pdoc`):

    python python/docs/make_docs.py [OUTPUT_DIR]

OUTPUT_DIR defaults to `target/doc-python` in the repository root.
"""

import sys
import warnings
from pathlib import Path

import pdoc
import pdoc.doc_pyi
import pdoc.render

# PyO3 complex enum variants are subclasses of their enum, so e.g. `SourceControl.SL.SL` is `SourceControl.SL`. This
# sends pdoc's type stub handling into infinite recursion, so make it visit each class only once.
_prepare_module = pdoc.doc_pyi._prepare_module
_prepared = set()


def _prepare_module_once(ns):
    if id(ns.obj) not in _prepared:
        _prepared.add(id(ns.obj))
        _prepare_module(ns)


pdoc.doc_pyi._prepare_module = _prepare_module_once

# Classes that define `__eq__` but not `__hash__` have `__hash__ = None`, which pdoc warns about.
warnings.filterwarnings("ignore", message=r"Error processing type stub for .*\.__hash__")

if __name__ == "__main__":
    repo_root = Path(__file__).resolve().parents[2]
    output_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else repo_root / "target" / "doc-python"
    pdoc.render.configure(docformat="google")
    pdoc.pdoc("griphos", "!griphos.griphos", "!griphos.utils", output_directory=output_dir)
    print(f"Python docs written to {output_dir}")
