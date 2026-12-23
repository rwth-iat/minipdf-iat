# MiniPdf for Python

> **Modified version.**
> This is a fork of [MiniPdf](https://github.com/mini-software/MiniPdf) 0.7.0 (Apache License 2.0, see `LICENSE`).
> It is not the original, not affiliated with its authors, and not on PyPI: `pip install minipdf` installs the original.
> Every changed source file says so in its first line; the first commit holds the untouched original.

## Changes in this fork

All of them concern XLSX files:

- Number, percentage, date, time and duration formats (`0.00`, `h:mm`, `[h]:mm`, ...).
  Fractions, exponents and conditions are still printed as `General`.
- `ConversionOptions(decimal_separator=",")` prints numbers as a German Excel does.
- Registered fonts are chosen by their bold and italic style.
- Rich text, underlines, rotated text (`textRotation` 1-180) and diagonal borders.
- Indexed colours from the palette of the workbook.
- Default column widths, whole page scale percentages, and padding and borders that shrink with the page.
- Fills lie below borders, and text is anchored and clipped as in Excel.

```python
from pathlib import Path

import minipdf

# Same family name for all four files: each file says which face it is.
# bold=True or italic=True overrides a file with wrong style flags.
for face in ("Regular", "Bold", "Italic", "BoldItalic"):
    minipdf.register_font("Calibri", Path(f"Carlito-{face}.ttf").read_bytes())

options = minipdf.ConversionOptions(decimal_separator=",")
minipdf.convert_to_pdf("form.xlsx", "form.pdf", options)
```

Register fonts once per process.
Without a registered font of that name MiniPdf takes a system font, and without any font Helvetica, which has no umlauts here.
The XLSX reader looks up `Arial`, `Corbel`, `Garamond`, `Verdana` and a few others by name; every other font, `Calibri` included, is drawn with `Calibri`.

Formulas are not recalculated: the values stored in the file are printed.
All sheets of the workbook are printed, so remove the ones you do not need.

Install a wheel from the [releases](https://github.com/rwth-iat/minipdf-iat/releases) (Windows x64, Linux x86_64, macOS arm64 and x86_64).

Build and test:

```bash
uvx maturin build --release --out dist
(cd minipdf-rs && cargo test --release)
pip install . pytest && pytest -o pythonpath= tests
```

A pushed tag `v*` builds the wheels and publishes them as a release.

## Original description

MiniPdf converts basic DOCX, XLSX, and PPTX content to PDF 1.4 without
requiring Microsoft Office or LibreOffice. Conversion runs through the Rust
MiniPdf engine in `minipdf-rs` via the PyO3 extension `minipdf._native`, which
the package build backend compiles from [`native/`](native/). A pure Python
renderer with reduced feature coverage remains as a fallback for source-tree
runs where the extension has not been built.

The package requires Python 3.10 or later, and building it requires a Rust
toolchain.

## Native Rust Engine

`minipdf._native` is a PyO3 extension that delegates conversion to the Rust
engine in `minipdf-rs`. When the module is importable, the Python API uses it
automatically and the pure Python renderers are only used as a fallback.

Installing the package builds the extension:

```bash
pip install .
```

To rebuild only the extension into the package source tree, use PowerShell:

```powershell
scripts/Build-Python-Native.ps1
```

The visual benchmark runner builds the extension automatically.

## Python API

```python
import minipdf

minipdf.convert_to_pdf("report.docx", "report.pdf")
pdf_bytes = minipdf.convert_to_pdf_bytes("report.docx")
```

## Command Line

```bash
minipdf report.docx
minipdf workbook.xlsx -o workbook.pdf
minipdf slides.pptx -o slides.pdf
minipdf convert report.docx -o report.pdf
minipdf report.docx --paper-size a4
minipdf report.docx --page-width 400 --page-height 500
```

## Initial Scope

Version 0.1 supports document page geometry, margins, paragraphs, explicit page
breaks, and basic bold, italic, and font-size run formatting. Text currently
uses PDF built-in Latin fonts. Tables, images, embedded fonts, CJK/RTL shaping,
headers, footers, and lists are not yet supported. XLSX rendering currently
extracts common cell value types into text rows, while PPTX rendering extracts
paragraph text and preserves slide page dimensions and boundaries.
