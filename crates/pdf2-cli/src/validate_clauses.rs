//! PDF/A profile clauses added beside the shared object-model checks:
//! output-intent profile sanity, device colour-space use, PDF/A-4 font
//! embedding, PDF/A-1b `/Info`–XMP consistency and embedded-file prohibition.
//!
//! Every walk is bounded: output intents and resources inherit the document's
//! object limits, content scanning stops after [`MAX_CONTENT_TOKENS`] tokens
//! per page, and the XMP packet was already bounded by the library reader.

use pdf2::{Dictionary, Document, Object};

use crate::validate::Finding;

/// Most `/OutputIntents` entries one validation walks.
const MAX_OUTPUT_INTENTS: usize = 4096;

/// Resolve one direct or indirect object through the document.
fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

/// The ICC header's required `/N` when the bytes carry an ICC header, or
/// `None` when the bytes do not start with an ICC profile header.
///
/// The header's colour-space signature at bytes 16–19 fixes the number of
/// components: `GRAY` 1, `RGB ` 3, `CMYK` 4. An unsupported signature yields
/// `Some(None)` so the caller can report it.
fn icc_header_components(bytes: &[u8]) -> Option<Option<i64>> {
    if bytes.len() < 40 || &bytes[36..40] != b"acsp" {
        return None;
    }
    match &bytes[16..20] {
        b"GRAY" => Some(Some(1)),
        b"RGB " => Some(Some(3)),
        b"CMYK" => Some(Some(4)),
        _ => Some(None),
    }
}

/// The `/N` of a profile stream dictionary, resolving an indirect value.
fn profile_n(document: &Document, dict: &Dictionary) -> Option<i64> {
    match dict.get(b"N")? {
        Object::Integer(value) => Some(*value),
        Object::Reference(id) => match document.get_object(*id).ok()? {
            Object::Integer(value) => Some(value),
            _ => None,
        },
        _ => None,
    }
}

/// §6.2.2 (PDF/A-1) and §6.2.3 (PDF/A-2/3/4): each output intent's
/// `/DestOutputProfile` must resolve to a non-empty ICC profile stream with a
/// valid `/N` matching the profile's colour-space header when one is present.
pub(crate) fn output_intent_profiles(document: &Document, clause: &'static str) -> Vec<Finding> {
    let mut findings = Vec::new();
    let Ok(catalog) = document.catalog() else {
        return findings;
    };
    let Some(catalog) = catalog.as_dict() else {
        return findings;
    };
    let Some(Object::Array(intents)) = catalog.get(b"OutputIntents") else {
        return findings;
    };
    if intents.len() > MAX_OUTPUT_INTENTS {
        findings.push(Finding {
            check: "pdfa-output-intent-profile",
            clause,
            detail: format!(
                "/OutputIntents has {} entries; checking only the first {MAX_OUTPUT_INTENTS}",
                intents.len()
            ),
        });
    }
    // Decoding every profile is charged against the document's decoded-byte
    // budget across the whole array: a small intent array can otherwise
    // reference one large Flate stream thousands of times and repeat its
    // decompression. Unsuccessful decodes also exhaust the budget because
    // their work is not observable from the returned bytes.
    let document_limit = document.decoded_limit();
    let mut decode_budget = document_limit;
    for (index, intent) in intents.iter().take(MAX_OUTPUT_INTENTS).enumerate() {
        let Some(intent) = resolve(document, intent).and_then(|object| object.as_dict().cloned())
        else {
            continue; // the output-intent dictionary check owns this
        };
        let Some(entry) = intent.get(b"DestOutputProfile") else {
            continue; // the output-intent check owns a missing profile key
        };
        let Some(profile) = resolve(document, entry) else {
            findings.push(Finding {
                check: "pdfa-output-intent-profile",
                clause,
                detail: format!("output intent {index}'s /DestOutputProfile does not resolve"),
            });
            continue;
        };
        let Object::Stream(stream) = profile else {
            findings.push(Finding {
                check: "pdfa-output-intent-profile",
                clause,
                detail: format!("output intent {index}'s /DestOutputProfile is not a stream"),
            });
            continue;
        };
        if decode_budget == 0 {
            findings.push(Finding {
                check: "pdfa-output-intent-profile",
                clause,
                detail: format!(
                    "output intent {index}'s /DestOutputProfile skipped: profile decoding budget of {document_limit} bytes is exhausted"
                ),
            });
            continue;
        }
        let per_stream = decode_budget.min(document_limit);
        document.set_decoded_limit(per_stream);
        let decoded = document.decode_stream(&stream);
        document.set_decoded_limit(document_limit);
        let bytes = match decoded {
            Ok(bytes) => {
                decode_budget = decode_budget.saturating_sub(bytes.len());
                bytes
            }
            Err(error) => {
                decode_budget = 0;
                let exhausted =
                    matches!(error, pdf2::Error::Limit { .. }) && per_stream < document_limit;
                findings.push(Finding {
                    check: "pdfa-output-intent-profile",
                    clause,
                    detail: if exhausted {
                        format!(
                            "output intent {index}'s /DestOutputProfile skipped: profile decoding budget of {document_limit} bytes is exhausted"
                        )
                    } else {
                        format!(
                            "output intent {index}'s /DestOutputProfile cannot be decoded: {error}"
                        )
                    },
                });
                continue;
            }
        };
        if bytes.is_empty() {
            findings.push(Finding {
                check: "pdfa-output-intent-profile",
                clause,
                detail: format!("output intent {index}'s /DestOutputProfile stream is empty"),
            });
        }
        let n = profile_n(document, stream.dict());
        if !matches!(n, Some(1 | 3 | 4)) {
            findings.push(Finding {
                check: "pdfa-output-intent-profile",
                clause,
                detail: format!(
                    "output intent {index}'s /DestOutputProfile has missing or invalid /N {}; expected 1 (GRAY), 3 (RGB) or 4 (CMYK)",
                    n.map_or_else(|| "none".to_owned(), |value| value.to_string())
                ),
            });
        }
        if let Some(header) = icc_header_components(&bytes) {
            match header {
                Some(expected) if n == Some(expected) => {}
                Some(expected) => findings.push(Finding {
                    check: "pdfa-output-intent-profile",
                    clause,
                    detail: format!(
                        "output intent {index}'s /DestOutputProfile /N is {:?} but its ICC header colour space requires /N {expected}",
                        n
                    ),
                }),
                None => findings.push(Finding {
                    check: "pdfa-output-intent-profile",
                    clause,
                    detail: format!(
                        "output intent {index}'s /DestOutputProfile ICC header names an unsupported colour space"
                    ),
                }),
            }
        }
    }
    findings
}
/// The extra shared clauses for PDF/A-1b/2b/3b: profile sanity plus the
/// PDF/A-1b embedded-file and `/Info`–XMP synchronization rules.
pub(crate) fn shared_extras(document: &Document, part: &[u8]) -> Vec<Finding> {
    let clause = if part == b"1" { "6.2.2" } else { "6.2.3" };
    let mut findings = output_intent_profiles(document, clause);
    if part == b"1" {
        findings.extend(crate::validate_info::pdfa1b_info_sync(document));
        findings.extend(crate::validate_info::pdfa1b_info_keys(document));
    }
    findings.extend(crate::validate_objects::object_restrictions(document, part));
    findings.extend(crate::validate_actions::action_annotation_rules(
        document, part,
    ));
    findings.extend(crate::validate_forms::form_rules(document, part));
    findings.extend(crate::validate_structure::structure_rules(document, part));
    findings.extend(crate::validate_metadata::metadata_rules(document, part));
    findings.extend(crate::validate_embedded::embedded_file_rules(
        document, part,
    ));
    findings.extend(crate::validate_colour::device_colour_rules(document, part));
    findings.extend(crate::validate_halftone::halftone_rules(document, part));
    findings.extend(crate::validate_oc::oc_order_rules(document, part));
    findings.extend(crate::validate_prohibited::prohibited_rules(document, part));
    findings.extend(crate::validate_intent::rendering_intent_rules(
        document, part,
    ));
    findings.extend(crate::validate_xmp_encoding::xmp_encoding_rules(
        document, part,
    ));
    findings.extend(crate::validate_embedded_pdfa::embedded_compliance_rules(
        document, part,
    ));
    findings.extend(crate::validate_limits::limits_rules(document, part));
    findings.extend(crate::validate_icc::icc_based_rules(document, part));
    findings.extend(crate::validate_separation::separation_rules(document, part));
    findings.extend(crate::validate_font_encoding::font_encoding_rules(
        document, part,
    ));
    findings.extend(crate::validate_composite::composite_font_rules(
        document, part,
    ));
    findings.extend(crate::validate_inline::inline_image_rules(document, part));
    findings.extend(crate::validate_content::content_rules(document, part));
    findings.extend(crate::validate_utf8_names::utf8_name_rules(document, part));
    findings.extend(crate::validate_value_limits::value_limit_rules(
        document, part,
    ));
    findings.extend(crate::validate_wave12::validate_permissions::permission_rules(document, part));
    findings.extend(crate::validate_wave12::validate_signature::signature_rules(
        document, part,
    ));
    findings.extend(crate::validate_wave12::validate_jpeg2000::jpeg2000_rules(
        document, part,
    ));
    findings.extend(crate::validate_wave12::validate_overprint::overprint_rules(
        document, part,
    ));
    findings.extend(
        crate::validate_wave13::validate_identification_schema::identification_schema_rules(
            document, part,
        ),
    );
    findings.extend(crate::validate_wave13::validate_hex_strings::hex_string_rules(document, part));
    findings
        .extend(crate::validate_wave13::validate_font_subset::font_subset_rules(document, part));
    findings.extend(
        crate::validate_wave13::validate_cid_system_info::cid_system_info_rules(document, part),
    );
    findings
        .extend(crate::validate_wave13::validate_indexed_base::indexed_base_rules(document, part));
    findings
        .extend(crate::validate_wave14::validate_file_syntax::xref_format_rules(document, part));
    findings.extend(
        crate::validate_wave14::validate_file_syntax::indirect_object_rules(document, part),
    );
    findings
        .extend(crate::validate_wave14::validate_file_syntax::stream_syntax_rules(document, part));
    findings
        .extend(crate::validate_wave14::validate_inline_props::inline_props_rules(document, part));
    findings
        .extend(crate::validate_wave14::validate_image_colour::image_colour_rules(document, part));
    findings.extend(crate::validate_wave15::validate_font_widths::font_width_rules(document, part));
    findings.extend(crate::validate_wave15::validate_notdef::notdef_rules(
        document, part,
    ));
    findings.extend(
        crate::validate_wave15::validate_trailing_data::trailing_data_rules(document, part),
    );
    findings.extend(crate::validate_wave15::validate_tounicode::tounicode_rules(
        document, part,
    ));
    findings.extend(crate::validate_wave18::validate_font_program::type3_rules(
        document, part,
    ));
    findings
        .extend(crate::validate_wave18::validate_font_program::font_program_rules(document, part));
    findings.extend(
        crate::validate_wave18::validate_extgstate_keys::extgstate_keys_rules(document, part),
    );
    findings.extend(
        crate::validate_wave18::validate_annotation_dict::annotation_field_rules(document, part),
    );
    findings.extend(
        crate::validate_wave19::validate_truetype_cmap::truetype_cmap_rules(document, part),
    );
    findings.extend(
        crate::validate_wave19::validate_truetype_cmap_encoding::truetype_cmap_encoding_rules(
            document, part,
        ),
    );
    findings.extend(crate::validate_wave19::validate_ocg_name::ocg_name_rules(
        document, part,
    ));
    findings.extend(
        crate::validate_wave20::validate_output_intent_class::output_intent_class_rules(
            document, part,
        ),
    );
    findings.extend(
        crate::validate_wave20::validate_annotation_blend::annotation_blend_rules(document, part),
    );
    findings.extend(crate::validate_wave21::wave21_rules(document));
    findings.extend(
        crate::validate_wave20::validate_page_transparency::page_transparency_rules(document, part),
    );
    findings.extend(crate::validate_wave22::wave22_rules(document, part));
    findings
}
/// The extra PDF/A-4 clauses: font embedding and output-intent profile sanity.
pub(crate) fn pdfa4_extras(document: &Document) -> Vec<Finding> {
    let mut findings = crate::validate_fonts::fonts_embedded(document, b"4");
    findings.extend(output_intent_profiles(document, "6.2.3"));
    findings.extend(crate::validate_objects::object_restrictions(document, b"4"));
    findings.extend(crate::validate_actions::action_annotation_rules(
        document, b"4",
    ));
    findings.extend(crate::validate_forms::form_rules(document, b"4"));
    findings.extend(crate::validate_structure::structure_rules(document, b"4"));
    findings.extend(crate::validate_metadata::metadata_rules(document, b"4"));
    findings.extend(crate::validate_embedded::embedded_file_rules(
        document, b"4",
    ));
    findings.extend(crate::validate_colour::device_colour_rules(document, b"4"));
    findings.extend(crate::validate_halftone::halftone_rules(document, b"4"));
    findings.extend(crate::validate_oc::oc_order_rules(document, b"4"));
    findings.extend(crate::validate_prohibited::prohibited_rules(document, b"4"));
    findings.extend(crate::validate_intent::rendering_intent_rules(
        document, b"4",
    ));
    findings.extend(crate::validate_xmp_encoding::xmp_encoding_rules(
        document, b"4",
    ));
    findings.extend(crate::validate_embedded_pdfa::embedded_compliance_rules(
        document, b"4",
    ));
    findings.extend(crate::validate_limits::limits_rules(document, b"4"));
    findings.extend(crate::validate_pdfa4::pdfa4_catalog_rules(document));
    findings.extend(crate::validate_icc::icc_based_rules(document, b"4"));
    findings.extend(crate::validate_separation::separation_rules(document, b"4"));
    findings.extend(crate::validate_font_encoding::font_encoding_rules(
        document, b"4",
    ));
    findings.extend(crate::validate_composite::composite_font_rules(
        document, b"4",
    ));
    findings.extend(crate::validate_inline::inline_image_rules(document, b"4"));
    findings.extend(crate::validate_content::content_rules(document, b"4"));
    findings.extend(crate::validate_utf8_names::utf8_name_rules(document, b"4"));
    findings.extend(crate::validate_icc_identity::icc_identity_rules(
        document, b"4",
    ));
    findings.extend(crate::validate_wave12::validate_jpeg2000::jpeg2000_rules(
        document, b"4",
    ));
    findings.extend(crate::validate_wave12::validate_overprint::overprint_rules(
        document, b"4",
    ));
    findings.extend(
        crate::validate_wave13::validate_identification_schema::identification_schema_rules(
            document, b"4",
        ),
    );
    findings.extend(crate::validate_wave13::validate_hex_strings::hex_string_rules(document, b"4"));
    findings
        .extend(crate::validate_wave13::validate_font_subset::font_subset_rules(document, b"4"));
    findings.extend(
        crate::validate_wave13::validate_cid_system_info::cid_system_info_rules(document, b"4"),
    );
    findings
        .extend(crate::validate_wave13::validate_indexed_base::indexed_base_rules(document, b"4"));
    findings
        .extend(crate::validate_wave14::validate_file_syntax::xref_format_rules(document, b"4"));
    findings.extend(
        crate::validate_wave14::validate_file_syntax::indirect_object_rules(document, b"4"),
    );
    findings
        .extend(crate::validate_wave14::validate_file_syntax::stream_syntax_rules(document, b"4"));
    findings
        .extend(crate::validate_wave14::validate_inline_props::inline_props_rules(document, b"4"));
    findings
        .extend(crate::validate_wave14::validate_image_colour::image_colour_rules(document, b"4"));
    findings.extend(crate::validate_wave15::validate_font_widths::font_width_rules(document, b"4"));
    findings.extend(crate::validate_wave15::validate_notdef::notdef_rules(
        document, b"4",
    ));
    findings.extend(
        crate::validate_wave15::validate_trailing_data::trailing_data_rules(document, b"4"),
    );
    findings.extend(crate::validate_wave15::validate_tounicode::tounicode_rules(
        document, b"4",
    ));
    findings.extend(crate::validate_wave18::validate_font_program::type3_rules(
        document, b"4",
    ));
    findings
        .extend(crate::validate_wave18::validate_font_program::font_program_rules(document, b"4"));
    findings.extend(
        crate::validate_wave18::validate_extgstate_keys::extgstate_keys_rules(document, b"4"),
    );
    findings.extend(
        crate::validate_wave18::validate_annotation_dict::annotation_field_rules(document, b"4"),
    );
    findings.extend(
        crate::validate_wave19::validate_truetype_cmap::truetype_cmap_rules(document, b"4"),
    );
    findings.extend(
        crate::validate_wave19::validate_truetype_cmap_encoding::truetype_cmap_encoding_rules(
            document, b"4",
        ),
    );
    findings.extend(crate::validate_wave19::validate_ocg_name::ocg_name_rules(
        document, b"4",
    ));
    findings.extend(
        crate::validate_wave20::validate_output_intent_class::output_intent_class_rules(
            document, b"4",
        ),
    );
    findings.extend(
        crate::validate_wave20::validate_annotation_blend::annotation_blend_rules(document, b"4"),
    );
    findings.extend(
        crate::validate_wave20::validate_page_transparency::page_transparency_rules(document, b"4"),
    );
    findings.extend(crate::validate_wave20::validate_pdfa4_perms::pdfa4_perms_rules(document));
    findings.extend(
        crate::validate_wave20::validate_output_intent_count::pdfa4_output_intent_count_rules(
            document,
        ),
    );
    findings.extend(crate::validate_wave21::wave21_rules(document));
    findings.extend(crate::validate_wave22::wave22_rules(document, b"4"));
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pdf_with_output_intents(count: usize) -> Vec<u8> {
        let intent = "<< /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile 4 0 R >>";
        let intents = vec![intent; count].join(" ");
        let catalog = format!("<< /Type /Catalog /Pages 2 0 R /OutputIntents [{intents}] >>");
        let objects = [
            catalog,
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
        ];
        let mut profile = vec![0_u8; 40];
        profile[16..20].copy_from_slice(b"RGB ");
        profile[36..40].copy_from_slice(b"acsp");
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        offsets.push(out.len());
        out.extend_from_slice(
            format!("4 0 obj\n<< /N 3 /Length {} >>\nstream\n", profile.len()).as_bytes(),
        );
        out.extend_from_slice(&profile);
        out.extend_from_slice(b"\nendstream\nendobj\n");
        let xref = out.len();
        out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
        );
        out
    }

    #[test]
    fn output_intent_profile_decoding_is_bounded_across_the_array() {
        let document = Document::open(pdf_with_output_intents(10)).expect("open");
        document.set_decoded_limit(100);
        let findings = output_intent_profiles(&document, "6.2.2");
        assert_eq!(
            document.decoded_limit(),
            100,
            "limit restored after each decode"
        );
        assert_eq!(findings.len(), 8, "{findings:?}");
        assert!(
            findings
                .iter()
                .all(|finding| finding.detail.contains("decoding budget")),
            "{findings:?}"
        );
    }
}
