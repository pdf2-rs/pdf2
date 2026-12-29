# ISO 32000-2 clause map

Which part of the crate implements which clause of ISO 32000-2 (PDF 2.0). The
spec itself is not committed here — it is available free of charge from the PDF
Association at <https://pdfa.org> and stays out of version control. This file
records only clause numbers and names, so the code can be checked against the
standard without vendoring it. Where a sub-clause number matters, confirm it
against that free copy: the numbering below follows the standard's table of
contents as it stood at ISO 32000-1 for the chapters 2.0 kept unchanged.

## Verified for the deferred plans

The clause numbers the plans in [`docs/plans/`](plans/README.md) rely on. Each was
checked against the published 2020 edition through the PDF Association's errata
(`pdf-issues.pdfa.org/32000-2-2020/…`), which quotes the clause headings, rather than
recalled — and the file naming is what a plan must cite.

| Clause | Name | Needed by |
| --- | --- | --- |
| `7.4.7` | JBIG2Decode filter | `jpx-jbig2.md` |
| `7.4.9` | JPXDecode filter | `jpx-jbig2.md` |
| `7.5.6` | Incremental updates | `editing.md` |
| `8.5.3.3` | Filling (non-zero winding) | `tr-clipping.md` |
| `8.6.5.5` | ICCBased colour spaces | `icc.md` |
| `8.6.5.8` | Rendering intents | `icc.md` |
| `8.7.3` | Tiling patterns | `tiling-patterns.md` |
| `8.7.4` | Shading patterns | `tiling-patterns.md`, `mesh-shadings.md` |
| `8.7.4.5.5`–`.8` | Shading types 4–7 (mesh) | `mesh-shadings.md` |
| `8.9.6.4` | Colour key masking | `colour-key-mask.md` |
| `9.3.6` | Text rendering mode | `tr-clipping.md` |
| `10.4` | Conversions among device colour spaces | `icc.md` |
| `12.5.5` | Appearance streams | `forms.md` |
| `12.7.2`–`12.7.4` | Interactive form dictionary, field dictionaries, field types | `forms.md` |

Status values: **done** = implemented and covered by tests, **partial** = the
happy path works and edge cases are planned, **planned** = not started, with the
round from the objective file that will deliver it.

## Lexical and object syntax (§7.2, §7.3)

| Clause | Name | Module | Status |
| --- | --- | --- | --- |
| 7.2.2 | Character set, whitespace, delimiters | `src/lexer.rs` (`is_whitespace`, `is_delimiter`, `is_regular`) | done |
| 7.2.3 | Comments | `src/lexer.rs` (`Lexer::skip_trivia`) | done |
| 7.3.2 | Boolean and null objects | `src/object.rs`, `src/parser.rs` | done |
| 7.3.3 | Numeric objects (integers, reals) | `src/lexer.rs` (`parse_number`), `src/object.rs` (`real_to_string`) | done |
| 7.3.4.2 | Literal strings, escapes, EOL normalisation | `src/lexer.rs` (`literal_string`, `string_escape`) | done |
| 7.3.4.3 | Hexadecimal strings | `src/lexer.rs` (`hex_string`) | done |
| 7.3.5 | Name objects, `#xx` escapes | `src/lexer.rs` (`name`), `src/object.rs` (`write_name`) | done |
| 7.3.6 | Array objects | `src/parser.rs` (`parse_array`) | done |
| 7.3.7 | Dictionary objects | `src/parser.rs` (`parse_dictionary`), `src/object.rs` (`Dictionary`) | done |
| 7.3.8 | Stream objects, `/Length` | `src/parser.rs` (`parse_stream`), `src/object.rs` (`Stream`), `src/writer.rs` (`write_stream_object`) | read + write |
| 7.3.9 | Direct objects (the `n g R` reference form) | `src/parser.rs` (`parse_integer_or_reference`) | done |
| 7.3.10 | Indirect objects (`n g obj … endobj`) | `src/parser.rs` (`parse_indirect_object`) | done |

## File structure (§7.5)

| Clause | Name | Module | Status |
| --- | --- | --- | --- |
| 7.5.2 | File header (`%PDF-2.0`, binary comment) | `src/document.rs` (`header_version`), `src/writer.rs` | read + write |
| 7.5.3 | Cross-reference table, subsections, free entries | `src/document.rs` (`parse_xref_section`) | done |
| 7.5.4 | Cross-reference streams (`/Type /XRef`, `/W`, `/Index`) | `src/document.rs` (`parse_xref_stream`, `xref_widths`, `xref_index`), `src/writer.rs` (`xref_rows`) | read + write |
| 7.5.5 | File trailer, `startxref`, `%%EOF` | `src/document.rs` (`startxref_offset`, `read_xref_chain`), `src/writer.rs` (`save`) | read + write |
| 7.5.6 | Incremental updates, `/Prev` chains | `src/document.rs` (`read_xref_chain`), `tests/fixtures/classic-xref.pdf` | done |
| 7.5.7 | Object streams (`/ObjStm`, `/N`, `/First`, type-2 entries) | `src/document.rs` (`load_object_stream`, `compressed_object`), `src/writer.rs` (`pack_object_stream`) | read + write |
| 7.5.8 | Hybrid-reference files (`/XRefStm`) | `src/document.rs` (`read_xref_chain`) | done |
| 7.8.2 | Content streams: operand stack, operators, inline-image skipping | `src/content.rs` (`TextInterpreter`) | partial — text operators interpreted, graphics state not modelled |

## Filters (§7.4)

| Clause | Name | Module | Status |
| --- | --- | --- | --- |
| 7.4.2 | FlateDecode (zlib, with a raw-DEFLATE fallback) | `src/filter.rs` (`flate_decode`) | done |
| 7.4.3 | LZWDecode, `/EarlyChange` | `src/filter.rs` (`lzw_decode`) | done |
| 7.4.4 | ASCIIHexDecode, ASCII85Decode | `src/filter.rs` (`ascii_hex_decode`, `ascii85_decode`) | done |
| 7.4.4.4 | Predictor functions (PNG 10–15, TIFF 2), `/DecodeParms` | `src/filter.rs` (`png_predictor`, `tiff_predictor`, `Predictor`) | done |
| 7.4.5 | RunLengthDecode | `src/filter.rs` (`run_length_decode`) | done |
| 7.3.8 | `/Filter` arrays, `/DecodeParms` arrays, indirect entries | `src/filter.rs` (`FilterSpec`), `src/document.rs` (`decode_stream`) | done |

## Document structure, graphics and text (§7.7, §8, §9, §14)

| Clause | Name | Module | Status |
| --- | --- | --- | --- |
| 7.7.2 | Document catalog | `src/document.rs` (`catalog`, `catalog_dict`) | done |
| 7.7.2 | Catalog `/Version` authoring | `src/viewer.rs` (`validate_catalog_version`), `src/document_edit/catalog_edit.rs`, `src/writer/authoring.rs` | read + write (new documents too, set and clear) |
| 7.7.3 | Cross-document page import | `src/document_edit/import_page.rs` (`MutableDocument::import_page`) | write (copies the page object graph under fresh numbers, remaps references, materialises inherited attributes) |
| 7.7.3 | Page tree, inherited `/MediaBox`/`/CropBox`/`/Rotate`/`/Resources`, `/Count` not trusted; `/LastModified` and `/UserUnit` authoring | `src/page.rs` (`Document::pages`, `collect_pages`), `src/page_identity.rs`, `src/document_edit/page_identity_edit.rs`, `src/writer/authoring/page_identity.rs` | read + write (new documents too) |
| 8.2 | Graphics objects and operators | `src/content.rs` | partial — operands consumed and ignored; nothing is painted |
| 9.3 | Text state: `Tf`, `Td`, `TD`, `T*`, `TL`, `Tm`, `Tc`, `Tw`, `Tz`, `Ts` | `src/content.rs` (`TextInterpreter::execute`) | done for extraction (spacing, scaling and rise shape advances and boxes) |
| 9.4 | Text objects, `Tj`, `TJ`, `'`, `"`, text extraction | `src/content.rs` (`show`, `adjust`) | done |
| 9.6 | Simple fonts, `/Encoding` (`StandardEncoding`, `WinAnsiEncoding`, `MacRomanEncoding`, `MacExpertEncoding`), `/Differences` | `src/encoding.rs` (`Encoding`), shared by extraction and rendering | partial — complete PDF Mac Roman and Mac Expert tables; unknown glyph names are skipped |
| 9.7 | Composite (Type0) fonts, `/ToUnicode` CMaps | `src/content.rs`, `src/cmap.rs`, `src/content/font_mapping.rs` | read — Identity/predefined/embedded CMaps, `/ToUnicode`, and conservative ordering/sfnt recovery; unshipped names and ambiguous evidence are refused |
| 12.2 | Viewer preferences, page mode and layout | `src/viewer.rs`, `src/viewer_boundary.rs`, `src/document_edit/catalog_edit.rs`, `src/document_edit/viewer_boundary_edit.rs`, `src/writer/authoring.rs`, `src/writer/authoring/viewer_boundary.rs` | read + write (new documents too, including `/PageMode` and `/PageLayout`) (plus `/PrintPageRange`, `/NumCopies` and `/Enforce` in `src/viewer_print.rs`; `/ViewArea`, `/ViewClip`, `/PrintArea` and `/PrintClip` in `src/viewer_boundary.rs`) |
| 12.3.2, 12.3.3 | Document navigation: destinations, `/OpenAction`, outlines | `src/navigate.rs`, `src/action.rs`, `src/action_read.rs`, `src/named_destination_write.rs`, `src/outline_author.rs`, `src/document_edit/catalog_edit.rs`, `src/document_edit/named_link.rs`, `src/writer/authoring.rs`, `src/writer/authoring/destinations.rs`, `src/writer/authoring/pdf2.rs` | read + write (new documents too including named destinations, `/OpenAction` page/URI/named destination, `/Lang` and `/MarkInfo`) |
| 12.4.2 | Page labels | `src/labels.rs`, `src/page_label_write.rs`, `src/writer/authoring.rs` | read + write (new documents too, set and clear) (plus structured `Document::page_label_ranges`, `page-label-ranges` and `set-page-labels --ranges`) |
| 12.4.4, 12.4.5 | Page transitions, durations and tab order (`/Trans`, `/Dur`, `/Tabs`) | `src/page_props.rs`, `src/document_edit/page_edit.rs`, `src/writer/authoring/page_presentation.rs` | read + write (new documents too, set and clear) (plus `/Dm`, `/M`, `/Di` via `set_page_transition_effect` in `src/document_edit/transition_edit.rs`, `src/writer/authoring/transition_effect.rs`) |
| 12.6.3 | Additional actions (`/AA`, `/WC`, `/WS`, `/DS`, `/WP`, `/DP`, `/O`, `/C`) | `src/additional_actions.rs`, `src/action_write.rs`, `src/document_edit/additional_actions_edit.rs`, `src/writer/authoring/additional_actions.rs` | read + write (catalog and page; modeled actions serialized, validated and atomic; new documents too) |
| 12.7.3 | Form field metadata (`/TU`, `/TM`, `/RV`, `/DS`) | `src/document_edit/form_metadata_edit.rs` | read (`src/form_metadata.rs`) + write |
| 12.3.5 | Portfolio collections (`/Collection`, `/View`, `/Sort`, `/Schema`) | `src/collection.rs`, `src/collection_write.rs`, `src/document_edit/collection_edit.rs`, `src/writer/authoring/collection.rs` | read + write (view, sort and schema fields; validated and atomic; new documents too) |
| 8.11.4.3 | Optional content default configuration (`/OCProperties /D` `/BaseState`/`/ON`/`/OFF`) | `src/optional_content.rs` (`OptionalContentDefault`), `src/document_edit/optional_content_edit.rs` | read + write (existing groups; validated and atomic) |
| 11.4 | Page transparency group (`/Group`, `/CS`, `/I`, `/K`) | `src/page_group.rs`, `src/document_edit/page_group_edit.rs`, `src/writer/authoring/page_group.rs` | read + write (new documents too) |
| 12.9 | Measurement properties (`/Measure`, `/Subtype`, `/R`) | `src/measure.rs`, `src/document_edit/measure_edit.rs`, `src/writer/authoring/pdf2.rs` | read + write (new documents too) |
| 12.10 | Geospatial measure dictionaries (`/Measure` `/GEO`) | `src/geospatial.rs`, `src/document_edit/measure_edit.rs`, `src/writer/authoring/pdf2.rs` | read + write (new documents too) |
| 12.11 | Document requirements (`/Requirements`) | `src/requirements.rs`, `src/document_edit/requirements_edit.rs`, `src/writer/authoring/pdf2.rs` | read + write (new documents too) |
| 14.3.2 | Metadata streams (XMP) | `src/page.rs` (`Document::metadata`, `has_metadata`), `src/writer.rs` (`XMP_PACKET`) | read + write (catalog and per-page `/Metadata` streams in `src/page_metadata.rs`, `src/document_edit/page_metadata_edit.rs`, `src/writer/authoring/page_metadata.rs`) |
| 14.7.1 | Mark information dictionary (`/MarkInfo`, `/Marked`, `/Suspects`, `/UserProperties`) | `src/mark_info.rs`, `src/document_edit/mark_info_edit.rs`, `src/writer/authoring/mark_info.rs` | read + write (new documents too) |
| 14.3.3 | `Info` dictionary | `src/info.rs`, `src/edit.rs`, `src/writer/authoring.rs` | read + write (new documents too when `set_info_fields` is called; otherwise absent) |
| 7.11 | Embedded files and file specifications (`/EmbeddedFiles`, `/Filespec`) | `src/navigate.rs` (`embedded_files`, `embedded_file_data`), `src/document_edit/attachment_edit.rs` (`attach_file`, `attach_file_with_relationship`, `update_attachment`, `remove_attachment`), `src/writer/authoring/attachments.rs` | read + write (new documents too) |
| 14.13 | Associated files (`/AF`, `/AFRelationship`) | `src/navigate.rs` (`associated_files`, `associated_file_data`), `src/document_edit/attachment_edit.rs` (`attach_file_to_page`, `attach_file_to_document`, `remove_page_attachment`), `src/document_edit/attachment_api.rs`, `src/writer/authoring/attachments.rs` (`attach_file_to_document`) | read + write (new documents too; catalog and page `/AF`) |
| 14.11.2 | Output intents (`/OutputIntents`, `/DestOutputProfile`) | `src/intents.rs` (`output_intents`, `output_intent_profile`, `OutputIntentEntry`), `src/document_edit/output_intents_edit.rs`, `src/writer/authoring/output_intents.rs` | read + write (new documents too, profile stream embedded) |
| 14.5 | Page-piece dictionaries (`/PieceInfo`) | `src/piece.rs`, `src/document_edit/piece_edit.rs`, `src/writer/authoring/pdf2.rs` | read + write (new documents too) |
| 7.12 | Extensions dictionary (`/Extensions`) | `src/extensions.rs` (`Document::extensions`, `extensions_dictionary`), `src/document_edit/extensions_edit.rs`, `src/writer/authoring/extensions.rs` | read + write (new documents too, set and clear) |

## Painting, outside the library

`pdf2-render` walks the content stream with `pdf2::Parser` and paints it. The
clauses it covers (see [RENDERING.md](RENDERING.md) for the fixture that proves
each one, and for what is still unimplemented):

| Clause | Name | Module | Status |
| --- | --- | --- | --- |
| 8.2 | Graphics objects, operators, path construction | `crates/pdf2-render/src/walk.rs`, `path.rs` | done for the operators in the crate README |
| 8.4.5 | `/ExtGState`: alpha, blend, line state, soft masks, `/Font` | `crates/pdf2-render/src/walk.rs`, `walk_gstate.rs`, `canvas.rs` | done except transfer/halftone entries (see `10.5`, `10.6`); `/BM` arrays use the first recognized mode |
| 7.10.2 | Sampled `/Function` tables (`1`–`32`-bit `/BitsPerSample`) | `crates/pdf2-render/src/function.rs`, `function_cap.rs`, `function_sample.rs` | done |
| 8.7.4 | Shadings: `/BBox` clip and `/Background` for pattern fills | `crates/pdf2-render/src/shading.rs`, `shading_bounds.rs`, `walk.rs` | done; radial `/Domain` and zero-radius rule |
| 11.6.5.2 | Soft masks: `/Luminosity`/`/Alpha`, `/BC` backdrop, `/TR` transfer, `/G` `/Matrix`/`/BBox`, image `/Matte` | `crates/pdf2-render/src/walk.rs`, `walk_gstate.rs`, `image.rs`, `image/smask.rs`, `canvas.rs` | done; image `/SMask` own resolution |
| 8.4.3.6 | Line dash pattern (`d`); an odd array repeats once to an even length | `crates/pdf2-render/src/path.rs` (`dash_polyline`) | done |
| 8.5 | Fill and stroke: non-zero and even-odd rules, caps, joins, dashing | `crates/pdf2-render/src/raster.rs`, `path.rs` | done, round joins only |
| 8.6.5.3, 8.6.5.4 | `/CalGray`, `/CalRGB` colour spaces | `crates/pdf2-render/src/cie.rs`, `shading.rs`, `image.rs` | done (dictionaries, white point, gamma, matrix) |
| 8.4.3.2 | Line width zero draws a one-device-pixel hairline | `crates/pdf2-render/src/walk.rs` | done (`tests/fixtures/stroke-hairline.pdf`) |
| 9.6.5 | Type 3 fonts, including a named base encoding | `crates/pdf2-render/src/walk_colour.rs` | done (`tests/fixtures/type3-base-encoding.pdf`) |
| 8.6.5.5 | `/Lab` colour space in images, with Table 90 `/Decode` defaults | `crates/pdf2-render/src/image.rs`, `cie.rs` | done (`tests/fixtures/lab-image.pdf`) |
| 8.7.3 | Tiling patterns (`/PatternType 1`), including negative steps | `crates/pdf2-render/src/pattern.rs`, `walk.rs` | done (`tests/fixtures/tiling-negative.pdf`) |
| 8.6.6.3 | `/Indexed` colour spaces in content streams and shadings | `crates/pdf2-render/src/shading.rs`, `walk.rs` | done (`tests/fixtures/indexed-colour.pdf`) |
| 8.6.6.4, 8.6.6.5 | `/Separation`, `/DeviceN` colour spaces | `crates/pdf2-render/src/shading.rs`, `image.rs`, `walk.rs` | done for content streams, images and shadings; print separation device deferred |
| 8.6.8 | `cs`/`CS`, `sc`/`SC`, `scn`/`SCN`, `/Pattern` colour spaces | `crates/pdf2-render/src/walk.rs`, `walk_colour.rs`, `pattern.rs` | done, initial DeviceGray spaces, direct device/Pattern names and Table 74 initial colours, independent nonstroking/stroking spaces and patterns |
| 8.6.5.6 | Default colour spaces (`/DefaultGray`, `/DefaultRGB`, `/DefaultCMYK`) | `crates/pdf2-render/src/shading/space_defaults.rs`, `walk_colour.rs` | done (`tests/fixtures/default-device-spaces.pdf`) |
| 7.8.2 | Compatibility sections (`BX`/`EX`) ignore unknown operators | `crates/pdf2-render/src/walk.rs` | done (`tests/fixtures/compat-section.pdf`) |
| 8.9.7 | Inline images: dictionary, filters and `/Resources /ColorSpace` lookup | `crates/pdf2-render/src/inline_image.rs`, `walk.rs` | done (`tests/fixtures/inline-resource-colour.pdf`) |
| 8.9 | Images: `/Image` XObjects, sampling, colour-key `/Mask` | `crates/pdf2-render/src/image.rs`, `image/fast.rs`, `image/downscale.rs` | 1–16 bits, Gray/RGB/CMYK/Indexed/ICCBased/CalGray/CalRGB/Lab/Separation/DeviceN (up to 32 colourants); `/SMask` (including image `/Matte` and independent-resolution masks) and 16-bit colour keys supported; `/Lab` uses Table 90 `/Decode` defaults |
| 8.11 | Optional content groups and default configuration | `src/optional_content.rs` (`Document::optional_content`, `OptionalContent`), `crates/pdf2-render/src/oc.rs`, `walk.rs` | default configuration read and rendered; `/OCMD` `/VE` and single-group `/OCGs`; explicit overrides via `OptionalContentOverride` |
| 12.5.5 | Annotation appearances, `/CA` opacity and `/BM` blend mode | `crates/pdf2-render/src/walk_annotations.rs` | done; `/AS` naming no state draws nothing |
| 12.7.2, 12.7.3 | Field `/AA` additional actions (`/K`, `/F`, `/V`, `/C`), `/AcroForm /CO` calculation order and widget `/MK` appearance characteristics (`/BG`, `/BC`, `/R`, `/CA`) | `src/form_authoring.rs`, `src/document_edit/form_actions_edit.rs`, `src/document_edit/form_widget_appearance_edit.rs` | read + write (validated, atomic) |
| 12.7.4 | Creating text, checkbox, radio and choice fields with generated appearances, and removing fields | `src/form_create.rs`, `src/document_edit/form_create.rs`, `src/document_edit/form_create_buttons.rs`, `src/document_edit/form_remove.rs` | read + write (merged widgets, `/AP /N`, `/AcroForm`, page `/Annots`, `/CO` cleanup, atomic) |
| 12.5.6.13–12.5.6.15 | Ink, Polygon and Polyline annotation authoring and path geometry reads | `src/document_edit/annotation_geometry.rs`, `src/annotation_geometry.rs`, CLI `add-path-annotation` (`crates/pdf2-cli/src/args_wave18.rs`, `crates/pdf2-cli/src/wave18_edit.rs`) | read + write (generated `/AP /N`, `/InkList`, `/Vertices`, bounded and atomic) |
| 12.5.2–12.5.4 | Annotation review state (`/State`, `/StateModel`), highlighting mode (`/H`), line endings (`/LE`), popup links (`/Popup`, `/Parent`) and optional content (`/OC`) | `src/annotation_review.rs`, `src/annotation_line_ends.rs`, `src/annotation_popup.rs`, `src/annotation_oc.rs`, `src/document_edit/annotation_properties_edit.rs` | read + write (validated, atomic) |
| 12.4.3 | Article threads (`/Threads`, `/Type /Thread`, `/I`, bead `/Type /Bead` chains and page `/B`) | `src/article_threads.rs`, `src/document_edit/threads_edit.rs` | read + write (circular `/N`/`/V` chains, page `/B`, metadata, caps and atomic refusals) |
| 8.11.2 | Optional content group authoring (`/OCGs`, `/Type /OCG`, `/Name`, `/Intent`, default `/ON`/`/OFF`) | `src/optional_content.rs` (`OptionalContentGroupSpec`), `src/document_edit/oc_group_edit.rs` | read + write (add/update/remove, annotation reference refusal, validated and atomic) |
| 8.11.4.3 | Optional content named configurations (`/OCProperties /Configs`, `/D /AS`) | `src/optional_content.rs` (`OptionalContentConfiguration`, `Document::optional_content_configurations`), `src/document_edit/oc_config_edit.rs` | read + write (validated group ids and state lists, selection, atomic) |
| 14.12 | Document parts (`/DPartRoot`, `/DPartRootNode`, `/Type /DPart`) | `src/parts.rs`, `src/part_author.rs`, `src/document_edit/parts_edit.rs` | read + write (tree authoring, caps and depth bounds, atomic) |
| 12.5.2, 12.5.3 | Annotation `/BM` blend mode, `/IC` interior colour, `/BS` border style, `/M` modification date and `/NM` unique name authoring | `src/annotation_style.rs`, `src/document_edit/annotation_style_edit.rs`, `src/document_edit/annotation_metadata_edit.rs`, `src/page_annotation_fields.rs` | read + write (validated, atomic) |
| 12.5.3 | Annotation reply threading (`/IRT` and `/RT`) | `src/annotation_reply.rs`, `src/document_edit/annotation_reply_edit.rs` | read + write (same-page target indices, `/R` and `/G`, cycle refusal) |
| 12.7.4.4 | Choice field `/Opt` option list authoring | `src/document_edit/form_option_edit.rs` | read (`Field::choices`) + write (`set_field_options`/`clear_field_options`, selection refresh, atomic) |
| 8.10.3, 11.6.6 | Form XObject transparency groups (`/Group /S /Transparency /I true`) | `crates/pdf2-render/src/walk.rs` | isolated groups rendered through a transparent buffer |
| 9.3, 9.4 | Text state and text objects, glyph outlines | `crates/pdf2-render/src/font.rs`, `walk.rs` | simple fonts; embedded TrueType via `skrifa`/`read-fonts`, bundled OFL standard-14 faces, bitmap fallback; single-byte code-32 word spacing in a composite font's embedded CMap |
| 9.7.4.3 | Composite-font vertical metrics `/W2`/`/DW2` | `crates/pdf2-render/src/cid.rs`, `walk.rs` | done for rendering (`tests/fixtures/vertical-w2.pdf`) |
| 14.11.2 | Clipping paths | `crates/pdf2-render/src/raster.rs` (`clip_mask`) | rectangular and path clips as a pixel mask |

## Encryption (§7.6)

| Clause | Name | Module | Status |
| --- | --- | --- | --- |
| 7.6.2 | Encryption dictionary (`/V 5`, `/R 6`, `/U`, `/O`, `/UE`, `/OE`, `/Perms`) read | `src/crypto.rs` (`Encryption::new`) | done |
| 7.6.2 | Encryption dictionary write side: `/Filter /Standard`, `/V 5`, `/R 6`, `/Length 256`, `/CF /StdCF /CFM /AESV3 /Length 32`, `/U`, `/O`, `/UE`, `/OE`, `/Perms`, `/P`, `/EncryptMetadata true` | `src/write_encryption.rs` (`Prepared::dictionary`) | done |
| 7.6.4 | Standard security handler read side: file key from `/U` or `/OE`, `/EncryptMetadata`, strings and streams | `src/crypto.rs`, `src/document.rs` (`open_with_password`, `decode_stream`) | done |
| 7.6.4.3.3 | Algorithm 2.B — revision 6 password hashing (SHA-256/384/512 + AES-128-CBC) | `src/crypto.rs` (`hash_r6`) | done |
| 7.6.4 | Standard security handler write side: new-document AES-256 strings, stream dictionaries, stream payloads, `/Metadata` and `/ObjStm` payload; `/Encrypt`, xref stream and `/ID` left clear; deterministic derived key/salts/IVs | `src/write_encryption.rs`, `src/write_encryption_save.rs`, `src/writer.rs` (`DocumentBuilder::encrypt`) | done |
| 7.6.1 | Exceptions: cross-reference streams never encrypted, `/Metadata` in the clear when `/EncryptMetadata false`; `/ObjStm` objects parsed from the decrypted stream are not decrypted a second time | `src/crypto.rs` (`decrypt_stream`), `src/document.rs` (`get_object`) | done |

## Dependencies

| Crate | Why | Clause |
| --- | --- | --- |
| `flate2` | zlib/DEFLATE for FlateDecode | 7.4.2 |
| `aes`, `cbc` | AES-128 (password hashing) and AES-256 (strings, streams, `/Perms`) | 7.6.4.3.3 |
| `sha2` | SHA-256/384/512 for Algorithm 2.B | 7.6.4.3.3 |

Everything else (LZW, ASCIIHex, ASCII85, RunLength, predictors, cross-reference
parsing) is implemented in this crate so the file format is under test end to
end.

Deliberately absent from the new-document writer: revisions 2–4 (RC4 and
AES-128) key generation — new files are written with `/V 5 /R 6`, the PDF 2.0
handler; the read side and incremental saves support revisions 2–6. The
new-document writer emits an `/Info` dictionary (§14.3.3) only when
`DocumentBuilder::set_info_fields` is called, and omits it by default. Also
absent: everything the objective file lists as out of scope — rendering, PDF/A,
XFA, JavaScript and form filling.

## Tests and fixtures

| Path | Purpose |
| --- | --- |
| `src/**/tests` | Unit tests next to the code they cover |
| `tests/objects.rs` | `corpus()` — inline text ↔ `Object` pairs used as the byte-exact round-trip fixture, plus malformed and truncated input cases |
| `tests/xref_streams.rs` | Cross-reference streams, object streams, hybrid files, and the classic-twin graph comparison |
| `tests/pages.rs` | Page tree inheritance (`/MediaBox`, `/CropBox`, `/Rotate`, `/Resources`), page count, XMP metadata |
| `tests/writer.rs` | `Document::new()` … `save()` → `Document::open()` round-trips: pages, object graph, offsets, metadata, custom objects |
| `tests/builder_authoring.rs` | `DocumentBuilder` authoring round-trips: `/Info`, `/ViewerPreferences`, `/PageLabels`, `/Outlines`, replacements/clearing, refusals and the encrypted round trip |
| `tests/builder_page_authoring.rs` | `DocumentBuilder` catalog page mode/layout, page rotation and all five page boxes: round trips, normalisation, refusals and the encrypted round trip |
| `tests/named_destination_authoring.rs` | Named destination authoring on `MutableDocument` and `DocumentBuilder`, named-destination link annotations and named open actions: round trips, replacement, clearing, encryption and refusals |
| `crates/pdf2-cli/tests/named_destinations.rs` | CLI `set-named-destinations`/`clear-named-destinations`, `add-link --named-dest` and `set-open-action --dest` round trips and refusals |
| `tests/builder_pdf2_authoring.rs` | `DocumentBuilder` embedded and associated files, page measurements/geospatial/piece info, requirements, language, marked flag and open action: round trips, refusals and the encrypted round trip |
| `tests/authoring_catalog_extra.rs` | Developer extensions, output intents, catalog `/AF` and page transitions/durations/tab order on `DocumentBuilder` and `MutableDocument`: round trips, refusals and the encrypted round trip |
| `tests/authoring_wave9_features.rs` | Form metadata authoring, transition effect `/Dm`/`/M`/`/Di`, page `/Group`, `/AA` read model and `/Collection` read model: round trips, encrypted builder path and refusals |
| `tests/authoring_extra_features.rs` | `/PrintPageRange`, `/NumCopies` and `/Enforce`, `/MarkInfo` flags, page `/Metadata` streams, structured page-label ranges and the encrypted builder round trip |
| `crates/pdf2-cli/tests/extra_features.rs` | CLI `viewer` print fields, `mark-info`/`set-mark-info`/`clear-mark-info`, `page-label-ranges` and `page-metadata`/`set-page-metadata`/`clear-page-metadata` |
| `crates/pdf2-cli/tests/wave9_features.rs` | CLI `set-field-metadata`, `set-transition-effect`, `page-group`/`set-page-group`/`clear-page-group`, `additional-actions` and `collection` round trips and refusals |
| `tests/authoring_wave10_features.rs` | Viewer page-boundary preferences, annotation visual/identity property authoring, page `/LastModified` and `/UserUnit` authoring: round trips, clearing and atomic refusals |
| `crates/pdf2-cli/tests/wave10_features.rs` | CLI `viewer`/`set-viewer-preferences` page boundaries and `add-annotation` visual/identity flags: round trips and refusals |
| `crates/pdf2-wasm/check-wave10.mjs` | wasm viewer boundary preferences, page `/LastModified`/`/UserUnit` and annotation property editing: round trips and refusals |
| `tests/authoring_wave11_features.rs` | Catalog/page `/AA` additional actions and `/Collection` authoring: round trips, clearing, builder parity and atomic refusals |
| `tests/authoring_wave12_features.rs` | Field `/AA` actions, `/CO` calculation order, widget `/MK` appearance characteristics and optional content defaults: round trips, clearing, preservation and atomic refusals |
| `tests/authoring_wave13_features.rs` | Text, checkbox, radio and choice field creation and field removal: generated appearances, state selection, `/AcroForm` setup, round trips and atomic refusals |
| `crates/pdf2-cli/tests/wave13_features.rs` | CLI `add-text-field`, `add-checkbox-field`, `add-choice-field`, `add-radio-group` and `remove-form-field`: round trips, chaining and refusals |
| `crates/pdf2-wasm/check-wave13.mjs` | wasm form field creation and removal: round trips, state selection and refusals |
| `tests/authoring_wave16_features.rs` | Annotation review state, highlight mode, line endings, popup links and optional-content assignment: reads, round trips, clearing and atomic refusals |
| `tests/authoring_wave17_features.rs` | Document parts, article threads, optional-content groups and named configurations: reads, round trips, clearing and atomic refusals |
| `crates/pdf2-cli/tests/wave17_features.rs` | CLI `edit-document-organization`: document parts, threads, layer groups and named configurations, clearing and refusals |
| `crates/pdf2-wasm/check-wave17.mjs` | wasm document parts, article threads, optional-content groups and named configurations: round trips, clearing and refusals |
| `tests/authoring_wave18_features.rs` | Cross-document page import, Ink/Polygon/Polyline authoring and geometry reads, and catalog `/Version` authoring: round trips, inherited geometry, remapping, clearing and atomic refusals |
| `crates/pdf2-render/tests/wave18_annotations.rs` | Authored Polygon and Ink appearances paint their pixels |
| `crates/pdf2-cli/tests/wave18_features.rs` | CLI `add-path-annotation`, `import-page`, `set-catalog-version` and `clear-catalog-version`: round trips and refusals |
| `crates/pdf2-cli/tests/wave16_features.rs` | CLI `set-annotation-properties`: round trip, clearing and refusal |
| `crates/pdf2-wasm/check-wave16.mjs` | wasm annotation review/presentation properties: round trips, clearing and refusals |
| `tests/authoring_wave11_extra.rs` | Annotation replies (`/IRT`, `/RT`) and choice `/Opt` authoring: round trips, policy refresh, clearing and atomic refusals |
| `crates/pdf2-cli/tests/wave11_features.rs` | CLI `set-additional-actions`/`clear-additional-actions`, `set-collection`/`clear-collection`, `set-annotation-reply`/`clear-annotation-reply` and `set-field-options`/`clear-field-options`: round trips and refusals |
| `crates/pdf2-wasm/check-wave11.mjs` | wasm additional actions, collection, annotation reply and field option editing on `PdfDocument` and `PdfBuilder`: round trips and refusals |
| `crates/pdf2-cli/tests/wave12_features.rs` | CLI field actions, calculation order, widget appearance and optional content default commands: round trips, clearing and refusals |
| `crates/pdf2-cli/tests/authoring_catalog_extra.rs` | CLI `set-extensions`/`clear-extensions`, `set-output-intents`/`clear-output-intents`, `attach --document`, `set-transition`/`set-duration`/`set-tab-order` and clears: round trips and refusals |
| `examples/write.rs` | Runable end-to-end writer example (`cargo run --example write`) |
| `tests/encryption.rs` | AES-256 `/V 5 /R 6`: user and owner passwords, wrong-password errors, encrypted/plain text equality, `/Perms` tamper check, deprecated revisions refused |
| `tests/encryption_write.rs` | `DocumentBuilder::encrypt`: R6 `/Encrypt` dictionary fields, user/owner passwords, wrong-password refusal, permissions, encrypted strings/streams/`/ObjStm` with no plaintext leakage, deterministic bytes, `/Perms` tamper refusal, empty document, `save_to_path`, plain builder unchanged |
| `crates/pdf2-render/tests/golden.rs` | Golden images for `paths.pdf` and `images.pdf`, compared byte-for-byte, plus pixel-level assertions |
| `tests/robustness.rs` | every fixture truncated at every length, sampled byte mutations and deletions, exercising the whole read API on anything that still opens |
| `crates/pdf2-render/tests/rendering_completeness.rs` | Soft-mask `/BC`/`/TR`, shading `/BBox`/`/Background`, `/ExtGState /Font` and 32-bit sampled functions (`tests/fixtures/rendering-completeness.pdf`) |
| `crates/pdf2-render/tests/rendering_w10.rs` | `/Lab` images and `/Decode` defaults, negative tiling steps, odd dash arrays, `/W2`/`/DW2` vertical advances and composite word spacing (`tests/fixtures/lab-image.pdf`, `tiling-negative.pdf`, `odd-dash.pdf`, `vertical-w2.pdf`, `composite-word-spacing.pdf`) |
| `crates/pdf2-render/tests/rendering_w11.rs` | `BX`/`EX` compatibility sections, initial DeviceGray colour spaces, `/Indexed` content and shading colours and inline `/Resources /ColorSpace` resolution (`tests/fixtures/compat-section.pdf`, `default-colour-space.pdf`, `indexed-colour.pdf`, `inline-resource-colour.pdf`) |
| `crates/pdf2-render/tests/rendering_w12.rs` | Direct device/`Pattern` colour space names and Table 74 initial colours, `/DefaultGray`/`/DefaultRGB` remapping, zero-width hairline strokes and Type 3 named base encodings (`tests/fixtures/colour-operator-space.pdf`, `default-device-spaces.pdf`, `stroke-hairline.pdf`, `type3-base-encoding.pdf`) |
| `examples/make_encrypted_fixture.rs` | Generates `encrypted-r6.pdf` and `plain-twin.pdf` (no external tool can produce an R6 file here) |
| `tests/fixtures/*.pdf` | Hand-built PDF files, committed, each paired with the assertions it must satisfy; the compressed ones are rebuilt by `tests/fixtures/make_fixtures.py` |

Fixtures are small, hand-written and committed so that `cargo test` proves the
reader against bytes a real writer produces, without any external validator
(none is installed here; see the objective file).
