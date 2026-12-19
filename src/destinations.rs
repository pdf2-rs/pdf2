//! Single named-destination lookup on top of the bounded name tree.

use alloc::string::String;

use crate::document::Document;
use crate::error::Result;
use crate::navigate::NamedDestination;

impl Document {
    /// Resolve one named destination by its exact name.
    pub fn named_destination(&self, name: &str) -> Result<Option<NamedDestination>> {
        let Some(value) = self.named_destination_object(name.as_bytes())? else {
            return Ok(None);
        };
        Ok(Some(NamedDestination {
            name: String::from(name),
            destination: self.resolve_destination(&value)?,
        }))
    }

    /// Whether the document has any named destination.
    pub fn has_named_destinations(&self) -> Result<bool> {
        Ok(!self.named_destinations()?.is_empty())
    }

    /// Whether the document has a named destination with this exact name.
    pub fn has_named_destination(&self, name: &str) -> Result<bool> {
        Ok(self.named_destination_object(name.as_bytes())?.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pdf() -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R /Dests 4 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
            "<< /Go [3 0 R /Fit] >>".to_owned(),
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
        );
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }

    #[test]
    fn reads_one_named_destination() {
        let document = Document::open(pdf()).expect("open");
        let destination = document
            .named_destination("Go")
            .expect("lookup")
            .expect("present");
        assert_eq!(destination.name, "Go");
        assert_eq!(destination.destination.page, Some(0));
        assert_eq!(destination.destination.kind, crate::DestinationKind::Fit);
        assert!(
            document
                .named_destination("Missing")
                .expect("lookup")
                .is_none()
        );
        assert!(document.has_named_destination("Go").expect("lookup"));
        assert!(!document.has_named_destination("Missing").expect("lookup"));
        assert!(document.has_named_destinations().expect("lookup"));
    }
}
