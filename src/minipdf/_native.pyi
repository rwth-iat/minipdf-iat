# Modified from MiniPdf 0.7.0 for this fork; see README.md.
# Type stub for the optional native extension `minipdf._native`, built from
# `minipdf-python/native`. At runtime the module is imported dynamically and
# is absent unless the extension has been built and installed.

def convert_bytes_to_pdf(
    data: bytes,
    page_size: tuple[float, float] | None = None,
    decimal_separator: str | None = None,
) -> bytes: ...
def convert_to_pdf(
    input_path: str,
    output_path: str,
    page_size: tuple[float, float] | None = None,
    decimal_separator: str | None = None,
) -> None: ...
def convert_to_pdf_bytes(
    input_path: str,
    page_size: tuple[float, float] | None = None,
    decimal_separator: str | None = None,
) -> bytes: ...
def register_font(
    name: str,
    data: bytes,
    bold: bool | None = None,
    italic: bool | None = None,
) -> None: ...
def registered_fonts() -> list[tuple[str, bytes]]: ...
