import io
import zipfile

import pytest

import minipdf

NS = "http://schemas.openxmlformats.org"


def workbook() -> bytes:
    main, rel = f"{NS}/spreadsheetml/2006/main", f"{NS}/officeDocument/2006/relationships"
    parts = {
        "[Content_Types].xml": f'<Types xmlns="{NS}/package/2006/content-types"/>',
        "_rels/.rels": f'<Relationships xmlns="{NS}/package/2006/relationships"/>',
        "xl/workbook.xml": f'<workbook xmlns="{main}" xmlns:r="{rel}"><sheets>'
        '<sheet name="S" sheetId="1" r:id="rId1"/></sheets></workbook>',
        "xl/_rels/workbook.xml.rels": f'<Relationships xmlns="{NS}/package/2006/relationships">'
        f'<Relationship Id="rId1" Type="{rel}/worksheet" Target="worksheets/sheet1.xml"/>'
        "</Relationships>",
        "xl/worksheets/sheet1.xml": f'<worksheet xmlns="{main}"><sheetData>'
        '<row r="1"><c r="A1"><v>4.5</v></c></row></sheetData></worksheet>',
    }
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as package:
        for name, text in parts.items():
            package.writestr(name, text)
    return buffer.getvalue()


@pytest.mark.parametrize(("separator", "shown"), [(None, "4.5"), (".", "4.5"), (",", "4,5")])
def test_decimal_separator(separator: str | None, shown: str) -> None:
    options = minipdf.ConversionOptions(decimal_separator=separator)
    pdf = minipdf.convert_bytes_to_pdf(workbook(), options)
    # With an embedded font the text is in /ActualText, else in the show operator.
    actual = b"<FEFF" + shown.encode("utf-16-be").hex().upper().encode() + b">"
    assert actual in pdf or f"({shown}) Tj".encode() in pdf


def test_rejects_other_decimal_separators() -> None:
    with pytest.raises(minipdf.InvalidInputError):
        minipdf.ConversionOptions(decimal_separator=";")


def test_register_font_takes_style_overrides() -> None:
    minipdf.register_font("Test Family", b"", bold=True, italic=False)
    assert ("Test Family", b"") in minipdf.registered_fonts()
