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
