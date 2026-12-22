"""Generate colour-spaces.pdf: colour-space, mask and annotation completeness.

Called from make_fixtures.py's ``__main__``, which passes its ``Writer``,
``classic_table`` and ``write`` helpers. The pages prove arithmetic from ISO
32000-2, not screenshots:

1. independent nonstroking/stroking spaces (`cs`/`CS`) with `/Separation` and
   `/DeviceN` tints, a solid colour after a pattern, a patterned stroke (`SCN`)
   and a `B` path whose fill and stroke carry different patterns;
2. `/CalGray` and `/CalRGB` arrays in content streams and a CalRGB shading;
3. `/Separation`, `/DeviceN`, `/CalGray` and `/CalRGB` images;
4. 16-bit and 4-bit colour-key `/Mask` arrays tested on full-width samples;
5. annotation `/CA` opacity and `/BM` blend mode.
"""


def make_colour_spaces(Writer, classic_table, write):
    writer = Writer()
    next_number = [3]

    def add(body):
        number = next_number[0]
        next_number[0] += 1
        writer.obj(number, body)
        return number

    def stream(entries, data, compress=False):
        number = next_number[0]
        next_number[0] += 1
        writer.stream(number, entries, data, compress=compress)
        return number

    # --- Page 1: content-stream spaces and patterns -------------------------
    # Separation /Spot maps tint 1 to red; DeviceN [a b] maps through
    # `{ exch 0 }` so [1 0] is green and [0 1] is red.
    sep_fn = add(b"<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 0 0] /N 1 >>")
    devn_fn = stream(
        b"/FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1]",
        b"{ exch 0 }",
    )
    tile_p1 = stream(
        b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1"
        b" /BBox [0 0 10 10] /XStep 10 /YStep 10",
        b"0 0 1 rg 0 0 5 10 re f",
    )
    tile_p2 = stream(
        b"/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1"
        b" /BBox [0 0 10 10] /XStep 10 /YStep 10",
        b"1 0 0 rg 0 0 5 10 re f 0 0 1 rg 5 0 5 10 re f",
    )
    page1_content = stream(
        b"",
        b"/Sep cs 1 sc\n"
        b"/DevN CS 1 0 SCN\n"
        b"5 w 10 10 40 40 re B\n"
        b"/Pat cs /P1 scn 100 100 40 40 re f\n"
        b"0 1 0 rg 100 20 40 40 re f\n"
        b"/Pat CS /P2 SCN 6 w 140 100 40 40 re S\n"
        b"/Pat cs /P1 scn /Pat CS /P2 SCN 6 w 140 10 40 40 re B\n",
    )
    page1 = add(
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents %d 0 R"
        b" /Resources << /ColorSpace << /Sep [/Separation /Spot /DeviceRGB %d 0 R]"
        b" /DevN [/DeviceN [/A /B] /DeviceRGB %d 0 R]"
        b" /Pat [/Pattern /DeviceRGB] >>"
        b" /Pattern << /P1 %d 0 R /P2 %d 0 R >> >> >>"
        % (page1_content, sep_fn, devn_fn, tile_p1, tile_p2)
    )

    # --- Page 2: calibrated CIE colour spaces and a CalRGB shading -----------
    cal_rgb_dict = (
        b"<</WhitePoint [0.9505 1 1.089] /Gamma [1 1 1]"
        b" /Matrix [0.4124 0.2126 0.0193 0.3576 0.7152 0.1192 0.1805 0.0722 0.9505]>>"
    )
    cal_rgb_gamma_dict = (
        b"<</WhitePoint [0.9505 1 1.089] /Gamma [2.2 2.2 2.2]"
        b" /Matrix [0.4124 0.2126 0.0193 0.3576 0.7152 0.1192 0.1805 0.0722 0.9505]>>"
    )
    cal_shading_fn = add(
        b"<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 0 0] /N 1 >>"
    )
    cal_shading = add(
        b"<< /ShadingType 2 /ColorSpace [/CalRGB " + cal_rgb_dict
        + b"] /Coords [160 0 201 0] /Function %d 0 R /Extend [true true] >>"
        % cal_shading_fn
    )
    page2_content = stream(
        b"",
        b"0.5 g 10 10 40 40 re f\n"
        b"/CG1 cs 0.5 sc 60 10 40 40 re f\n"
        b"/CG2 cs 0.5 sc 110 10 40 40 re f\n"
        b"/CR1 cs 0.5 0.5 0.5 sc 160 10 40 40 re f\n"
        b"/CR1 cs 1 0 0 sc 10 60 40 40 re f\n"
        b"/CR1 cs 0 1 0 sc 60 60 40 40 re f\n"
        b"/CR1 cs 0 0 1 sc 110 60 40 40 re f\n"
        b"/CR2 cs 0.5 0 0 sc 10 110 40 40 re f\n"
        b"q 160 60 40 40 re W n /S1 sh Q\n",
    )
    page2 = add(
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents %d 0 R"
        b" /Resources << /ColorSpace <<"
        b" /CG1 [/CalGray << /WhitePoint [0.9505 1 1.089] /Gamma 1 >>]"
        b" /CG2 [/CalGray << /WhitePoint [0.9505 1 1.089] /Gamma 2 >>]"
        b" /CR1 [/CalRGB %s] /CR2 [/CalRGB %s] >>"
        b" /Shading << /S1 %d 0 R >> >> >>"
        % (page2_content, cal_rgb_dict, cal_rgb_gamma_dict, cal_shading)
    )

    # --- Page 3: images in tint and calibrated spaces -----------------------
    im_sep_data = bytes([255, 255, 0, 0])
    im_sep = stream(
        b"/Type /XObject /Subtype /Image /Width 2 /Height 2"
        b" /ColorSpace [/Separation /Spot /DeviceRGB %d 0 R]"
        b" /BitsPerComponent 8" % sep_fn,
        im_sep_data,
        compress=True,
    )
    im_devn_data = bytes([0, 255, 0, 255, 255, 0, 255, 0])
    im_devn = stream(
        b"/Type /XObject /Subtype /Image /Width 2 /Height 2"
        b" /ColorSpace [/DeviceN [/A /B] /DeviceRGB %d 0 R]"
        b" /BitsPerComponent 8" % devn_fn,
        im_devn_data,
        compress=True,
    )
    im_calgray_data = bytes([128, 128, 0, 0])
    im_calgray = stream(
        b"/Type /XObject /Subtype /Image /Width 2 /Height 2"
        b" /ColorSpace [/CalGray << /WhitePoint [0.9505 1 1.089] /Gamma 1 >>]"
        b" /BitsPerComponent 8",
        im_calgray_data,
        compress=True,
    )
    im_calrgb_data = bytes(
        [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]
    )
    im_calrgb = stream(
        b"/Type /XObject /Subtype /Image /Width 2 /Height 2"
        b" /ColorSpace [/CalRGB " + cal_rgb_dict + b"] /BitsPerComponent 8",
        im_calrgb_data,
        compress=True,
    )
    page3_content = stream(
        b"",
        b"q 40 0 0 40 10 10 cm /ImSep Do Q\n"
        b"q 40 0 0 40 60 10 cm /ImDevN Do Q\n"
        b"q 40 0 0 40 110 10 cm /ImCalGray Do Q\n"
        b"q 40 0 0 40 160 10 cm /ImCalRGB Do Q\n",
    )
    page3 = add(
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents %d 0 R"
        b" /Resources << /XObject <<"
        b" /ImSep %d 0 R /ImDevN %d 0 R /ImCalGray %d 0 R /ImCalRGB %d 0 R >> >> >>"
        % (page3_content, im_sep, im_devn, im_calgray, im_calrgb)
    )

    # --- Page 4: 16-bit and 4-bit colour-key masks --------------------------
    # 16-bit RGB 2x2: red, blue / green, black, keyed on red exactly 65535.
    samples16 = [
        (65535, 0, 0), (0, 0, 65535),
        (0, 65535, 0), (0, 0, 0),
    ]
    im16_data = b"".join(
        value.to_bytes(2, "big") for pixel in samples16 for value in pixel
    )
    im16 = stream(
        b"/Type /XObject /Subtype /Image /Width 2 /Height 2"
        b" /ColorSpace /DeviceRGB /BitsPerComponent 16"
        b" /Mask [65535 65535 0 0 0 0]",
        im16_data,
        compress=True,
    )
    # 4-bit gray 2x2: white, black / black, white, keyed on white (15).
    im4_data = bytes([0xF0, 0x0F])
    im4 = stream(
        b"/Type /XObject /Subtype /Image /Width 2 /Height 2"
        b" /ColorSpace /DeviceGray /BitsPerComponent 4 /Mask [15 15]",
        im4_data,
        compress=True,
    )
    page4_content = stream(
        b"",
        b"0 1 1 rg 0 0 100 200 re f\n"
        b"1 0 1 rg 100 0 100 200 re f\n"
        b"q 80 0 0 80 10 10 cm /Im16 Do Q\n"
        b"q 80 0 0 80 110 10 cm /Im4 Do Q\n",
    )
    page4 = add(
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents %d 0 R"
        b" /Resources << /XObject << /Im16 %d 0 R /Im4 %d 0 R >> >> >>"
        % (page4_content, im16, im4)
    )

    # --- Page 5: annotation /CA opacity and /BM blend mode ------------------
    form_red = stream(
        b"/Type /XObject /Subtype /Form /BBox [0 0 10 10]",
        b"1 0 0 rg 0 0 10 10 re f",
    )
    form_cyan = stream(
        b"/Type /XObject /Subtype /Form /BBox [0 0 10 10]",
        b"0 1 1 rg 0 0 10 10 re f",
    )
    annot_opacity = add(
        b"<< /Type /Annot /Subtype /Square /Rect [120 60 180 140] /CA 0.5"
        b" /AP << /N %d 0 R >> >>" % form_red
    )
    annot_blend = add(
        b"<< /Type /Annot /Subtype /Square /Rect [20 60 80 140] /BM /Multiply"
        b" /AP << /N %d 0 R >> >>" % form_cyan
    )
    page5_content = stream(b"", b"1 1 0 rg 0 0 100 200 re f")
    page5 = add(
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents %d 0 R"
        b" /Annots [%d 0 R %d 0 R] >>"
        % (page5_content, annot_opacity, annot_blend)
    )

    pages = [page1, page2, page3, page4, page5]
    writer.obj(
        2,
        b"<< /Type /Pages /Kids [%s] /Count %d >>"
        % (b" ".join(b"%d 0 R" % page for page in pages), len(pages)),
    )
    writer.obj(1, b"<< /Type /Catalog /Pages 2 0 R >>")
    classic_table(writer.out, writer.offsets, b"/Root 1 0 R", len(writer.out))
    write("colour-spaces.pdf", bytes(writer.out))
