use super::{Function, MAX_FUNCTION_NODES};
use pdf2::{Document, Object};

#[test]
fn a_shared_stitching_function_dag_is_bounded() {
    // Fourteen tiny dictionaries, each naming the next twice, expand to
    // 32 767 parses at depth 14. The depth cap alone accepts that; the node
    // budget must refuse it before the tree is expanded.
    const LAYERS: u32 = 14;
    let objects: Vec<(u32, Vec<u8>)> = (0..LAYERS)
        .map(|layer| {
            let number = 7 + layer;
            let body = if layer + 1 == LAYERS {
                b"<< /FunctionType 2 /Domain [0 1] /Range [0 1] /C0 [0] /C1 [1] /N 1 >>"
                    .to_vec()
            } else {
                let next = number + 1;
                format!(
                    "<< /FunctionType 3 /Domain [0 1] /Range [0 1] /Functions [{next} 0 R {next} 0 R] /Bounds [0.5] /Encode [0 1 0 1] >>"
                )
                .into_bytes()
            };
            (number, body)
        })
        .collect();
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets: Vec<(u32, usize)> = Vec::new();
    for (number, body) in &objects {
        offsets.push((*number, out.len()));
        out.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n0 1\n0000000000 65535 f \n");
    for (number, offset) in &offsets {
        out.extend_from_slice(format!("{number} 1\n{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    let document = Document::open(out).expect("document");
    let error = Function::parse(&document, &Object::Reference(pdf2::ObjectId::new(7, 0)))
        .expect_err("the shared DAG must be refused");
    assert!(
        matches!(error, crate::Error::TooMany { limit, .. } if limit == MAX_FUNCTION_NODES),
        "expected the node budget, got {error:?}"
    );
}
