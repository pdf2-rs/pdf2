//! Page dictionary property readers beyond the page tree's inherited boxes.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

const MAX_PAGE_PROP_NAME_BYTES: usize = 4096;

/// A page's `/Trans` transition dictionary (§12.4.4).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageTransition {
    /// `/S` transition style.
    pub style: Option<String>,
    /// `/D` duration in seconds.
    pub duration: Option<f64>,
    /// `/Dm` dimensions for Split, Box or Blinds.
    pub dimension: Option<String>,
    /// `/M` motion for Fly.
    pub motion: Option<String>,
    /// `/Di` direction for Wipe or other styles.
    pub direction: Option<String>,
}

impl Document {
    fn page_writer_dict(&self, index: usize) -> Result<Option<Dictionary>> {
        let page = self.page(index)?;
        let Some(id) = page.id else {
            return Ok(None);
        };
        match self.get_object(id)? {
            Object::Dictionary(dict) => {
                if dict.entries().len() > 4096 {
                    return Err(Error::TooMany {
                        what: "page dictionary entries",
                        limit: 4096,
                    });
                }
                Ok(Some(dict))
            }
            _ => Err(Error::malformed("the page object is not a dictionary")),
        }
    }

    /// Whether the page has an effective `/Resources` dictionary.
    pub fn page_has_resources(&self, index: usize) -> Result<bool> {
        Ok(self.page(index)?.resources.is_some())
    }

    /// Number of entries in the page's effective `/Resources` dictionary.
    pub fn page_resource_count(&self, index: usize) -> Result<usize> {
        Ok(self
            .page(index)?
            .resources
            .map_or(0, |resources| resources.entries().len()))
    }

    /// Whether the page has at least one content stream.
    pub fn page_has_content(&self, index: usize) -> Result<bool> {
        Ok(!self.page(index)?.contents.is_empty())
    }

    /// Whether the page has a `/Dur` automatic-advance duration.
    pub fn page_has_duration(&self, index: usize) -> Result<bool> {
        Ok(self.page_duration(index)?.is_some())
    }

    /// Read the page's `/Tabs` order name, or `None` when absent.
    pub fn page_tab_order(&self, index: usize) -> Result<Option<String>> {
        let Some(dict) = self.page_writer_dict(index)? else {
            return Ok(None);
        };
        let Some(value) = dict.get(b"Tabs") else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(value))? {
            Some(Object::Name(name)) => {
                if name.len() > MAX_PAGE_PROP_NAME_BYTES {
                    return Err(Error::TooMany {
                        what: "a page /Tabs name",
                        limit: MAX_PAGE_PROP_NAME_BYTES,
                    });
                }
                Ok(Some(String::from_utf8_lossy(&name).into_owned()))
            }
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed("/Tabs must be a name")),
        }
    }

    /// Whether the page has a `/Trans` transition dictionary.
    pub fn page_has_transition(&self, index: usize) -> Result<bool> {
        Ok(self.page_transition(index)?.is_some())
    }

    /// The page's `/Trans /S` transition style, when present.
    pub fn page_transition_style(&self, index: usize) -> Result<Option<String>> {
        Ok(self.page_transition(index)?.and_then(|t| t.style))
    }

    /// The page's `/Trans /D` transition duration in seconds, when present.
    pub fn page_transition_duration(&self, index: usize) -> Result<Option<f64>> {
        Ok(self.page_transition(index)?.and_then(|t| t.duration))
    }

    /// The page's `/Trans /Dm` transition dimension, when present.
    pub fn page_transition_dimension(&self, index: usize) -> Result<Option<String>> {
        Ok(self.page_transition(index)?.and_then(|t| t.dimension))
    }

    /// Read the page's `/Trans` transition dictionary, or `None` when absent.
    pub fn page_transition(&self, index: usize) -> Result<Option<PageTransition>> {
        let Some(dict) = self.page_writer_dict(index)? else {
            return Ok(None);
        };
        let Some(value) = dict.get(b"Trans") else {
            return Ok(None);
        };
        let transition = match self.resolve_shallow(Some(value))? {
            Some(Object::Dictionary(dict)) => dict,
            Some(Object::Null) | None => return Ok(None),
            _ => return Err(Error::malformed("/Trans must be a dictionary")),
        };
        if transition.entries().len() > 4096 {
            return Err(Error::TooMany {
                what: "/Trans entries",
                limit: 4096,
            });
        }
        let name = |key: &[u8]| -> Result<Option<String>> {
            let Some(value) = transition.get(key) else {
                return Ok(None);
            };
            match self.resolve_shallow(Some(value))? {
                Some(Object::Name(name)) => {
                    if name.len() > MAX_PAGE_PROP_NAME_BYTES {
                        return Err(Error::TooMany {
                            what: "a page transition name",
                            limit: MAX_PAGE_PROP_NAME_BYTES,
                        });
                    }
                    Ok(Some(String::from_utf8_lossy(&name).into_owned()))
                }
                Some(Object::Null) | None => Ok(None),
                _ => Err(Error::malformed("page transition entry must be a name")),
            }
        };
        let number = |key: &[u8]| -> Result<Option<f64>> {
            let Some(value) = transition.get(key) else {
                return Ok(None);
            };
            match self.resolve_shallow(Some(value))? {
                Some(Object::Real(value)) if value >= 0.0 => Ok(Some(value)),
                Some(Object::Integer(value)) if value >= 0 => Ok(Some(value as f64)),
                Some(Object::Real(_)) | Some(Object::Integer(_)) => {
                    Err(Error::malformed("page transition /D must be non-negative"))
                }
                Some(Object::Null) | None => Ok(None),
                _ => Err(Error::malformed("page transition /D must be a number")),
            }
        };
        let direction = match transition.get(b"Di") {
            Some(value) => match self.resolve_shallow(Some(value))? {
                Some(Object::Name(name)) => {
                    if name.len() > MAX_PAGE_PROP_NAME_BYTES {
                        return Err(Error::TooMany {
                            what: "a page transition direction",
                            limit: MAX_PAGE_PROP_NAME_BYTES,
                        });
                    }
                    Some(String::from_utf8_lossy(&name).into_owned())
                }
                Some(Object::Integer(value)) => Some(alloc::format!("{value}")),
                Some(Object::Real(value)) => Some(alloc::format!("{value}")),
                Some(Object::Null) | None => None,
                _ => return Err(Error::malformed("page transition /Di is invalid")),
            },
            None => None,
        };
        Ok(Some(PageTransition {
            style: name(b"S")?,
            duration: number(b"D")?,
            dimension: name(b"Dm")?,
            motion: name(b"M")?,
            direction,
        }))
    }

    /// Count the link annotations on the page.
    pub fn page_link_count(&self, index: usize) -> Result<usize> {
        let page = self.page(index)?;
        Ok(self.links_on(&page)?.len())
    }

    /// URI targets of the page's URI links, in declaration order.
    pub fn page_link_uris(&self, index: usize) -> Result<Vec<String>> {
        let page = self.page(index)?;
        Ok(self
            .links_on(&page)?
            .into_iter()
            .filter_map(|link| match link.action {
                crate::navigate::LinkAction::Uri(uri) => Some(uri),
                _ => None,
            })
            .collect())
    }

    /// Destination page of each link on the page, or `None` for non-GoTo links.
    pub fn page_link_pages(&self, index: usize) -> Result<Vec<Option<usize>>> {
        let page = self.page(index)?;
        Ok(self
            .links_on(&page)?
            .into_iter()
            .map(|link| match link.action {
                crate::navigate::LinkAction::GoTo(destination) => destination.page,
                _ => None,
            })
            .collect())
    }

    /// Whether the page has any link annotations.
    pub fn page_has_links(&self, index: usize) -> Result<bool> {
        let page = self.page(index)?;
        Ok(!self.links_on(&page)?.is_empty())
    }

    /// Whether the page has any annotations.
    pub fn page_has_annotations(&self, index: usize) -> Result<bool> {
        let page = self.page(index)?;
        Ok(!self.annotations_on(&page)?.is_empty())
    }

    /// The rectangles of the page's annotations, in declaration order.
    pub fn page_annotation_rects(&self, index: usize) -> Result<Vec<crate::Rect>> {
        let page = self.page(index)?;
        Ok(self
            .annotations_on(&page)?
            .into_iter()
            .map(|annotation| annotation.rect)
            .collect())
    }

    /// The contents strings of the page's annotations, in declaration order.
    pub fn page_annotation_contents(&self, index: usize) -> Result<Vec<Option<String>>> {
        let page = self.page(index)?;
        Ok(self
            .annotations_on(&page)?
            .into_iter()
            .map(|annotation| annotation.contents)
            .collect())
    }

    /// The subtypes of the page's annotations, in declaration order.
    pub fn page_annotation_subtypes(&self, index: usize) -> Result<Vec<String>> {
        let page = self.page(index)?;
        Ok(self
            .annotations_on(&page)?
            .into_iter()
            .map(|annotation| annotation.subtype)
            .collect())
    }

    /// The page's widget annotations in declaration order.
    pub fn page_widgets(&self, index: usize) -> Result<Vec<crate::navigate::Annotation>> {
        let page = self.page(index)?;
        Ok(self
            .annotations_on(&page)?
            .into_iter()
            .filter(|annotation| annotation.subtype == "Widget")
            .collect())
    }

    /// Whether the page has any widget annotations.
    pub fn page_has_widgets(&self, index: usize) -> Result<bool> {
        Ok(self.page_widget_count(index)? > 0)
    }

    /// Count the widget annotations on the page.
    pub fn page_widget_count(&self, index: usize) -> Result<usize> {
        let page = self.page(index)?;
        Ok(self
            .annotations_on(&page)?
            .iter()
            .filter(|annotation| annotation.subtype == "Widget")
            .count())
    }

    /// Count the annotations on the page using the bounded annotation traversal.
    pub fn page_annotation_count(&self, index: usize) -> Result<usize> {
        let page = self.page(index)?;
        Ok(self.annotations_on(&page)?.len())
    }

    /// Read the page's `/Dur` automatic-advance duration in seconds.
    pub fn page_duration(&self, index: usize) -> Result<Option<f64>> {
        let Some(dict) = self.page_writer_dict(index)? else {
            return Ok(None);
        };
        let Some(value) = dict.get(b"Dur") else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(value))? {
            Some(Object::Real(value)) if value >= 0.0 => Ok(Some(value)),
            Some(Object::Integer(value)) if value >= 0 => Ok(Some(value as f64)),
            Some(Object::Real(_)) | Some(Object::Integer(_)) => {
                Err(Error::malformed("/Dur must be non-negative"))
            }
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed("/Dur must be a number")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::vec::Vec;

    #[test]
    fn non_numeric_duration_is_refused() {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Dur (slow) >>",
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
        let document = Document::open(out).expect("opens");
        assert!(matches!(
            document.page_duration(0),
            Err(Error::Malformed { .. })
        ));
    }

    #[test]
    fn non_name_transition_style_is_refused() {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Trans << /S (bad) >> >>",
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
        let document = Document::open(out).expect("opens");
        assert!(matches!(
            document.page_transition(0),
            Err(Error::Malformed { .. })
        ));
    }

    #[test]
    fn transition_reads_numeric_direction() {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Trans << /S /Wipe /D 1 /Di 90 >> >>",
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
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
        let document = Document::open(out).expect("opens");
        let transition = document
            .page_transition(0)
            .expect("reads")
            .expect("present");
        assert_eq!(transition.direction.as_deref(), Some("90"));
    }

    #[test]
    fn oversized_page_tabs_name_is_refused() {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Tabs /{} >>",
                "x".repeat(4097)
            ),
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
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
        let document = Document::open(out).expect("opens");
        assert!(matches!(
            document.page_tab_order(0),
            Err(Error::TooMany { limit: 4096, .. })
        ));
    }

    #[test]
    fn oversized_page_dictionary_is_refused() {
        let entries = (0..=4096)
            .map(|index| format!("/K{index} 0"))
            .collect::<Vec<_>>()
            .join(" ");
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Tabs /R {entries} >>"),
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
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
        let document = Document::open(out).expect("opens");
        assert!(matches!(
            document.page_tab_order(0),
            Err(Error::TooMany {
                what: "page dictionary entries",
                limit: 4096
            })
        ));
    }
}
