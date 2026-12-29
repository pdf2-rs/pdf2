//! File commands return [`Failure`] instead of printing errors; the exit code is decided in one place.
use std::{io::Write as _, path::Path};

use crate::args::{AttachTarget, Failure, Run, Selection};
use crate::{json, validate, validate_profiles};
use pdf2::{
    DestinationKind, Document, ObjectId, OutlineActionStepNode, OutlineItem, Rect, XrefEntry,
};
use pdf2_render::{RenderOptions, render_page_number_traced};
mod actions;
pub(crate) use actions::{action_json_fields, destination_view_json};
pub use actions::{links, open_action};
pub fn open(run: &Run) -> Result<Document, Failure> {
    let bytes = std::fs::read(&run.file).map_err(|error| at(run, error))?;
    Document::open_with_password(bytes, &run.password).map_err(|error| at(run, error))
}
pub fn info(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let pages = document.page_count().map_err(|error| at(run, error))?;
    let metadata = document.has_metadata().map_err(|error| at(run, error))?;
    let xmp = document.metadata_fields().map_err(|error| at(run, error))?;
    let extras = document.metadata_extras().map_err(|error| at(run, error))?;
    let info = document.info_fields().map_err(|error| at(run, error))?;
    let info_extras = document.info_extras().map_err(|error| at(run, error))?;
    let permissions = document.permissions();
    let encryption = document.encryption_info().map_err(|error| at(run, error))?;
    let catalog_permissions = document
        .catalog_permissions()
        .map_err(|error| at(run, error))?;
    if run.json {
        let permissions = match permissions {
            Some(value) => value.to_string(),
            None => "null".to_owned(),
        };
        let catalog_permissions =
            crate::catalog_permissions_json::catalog_permissions_json(catalog_permissions.as_ref());
        let encryption = crate::encryption_json::encryption_json(encryption.as_ref());
        let info = match &info {
            Some(fields) => format!(
                "{{\"title\":{},\"author\":{},\"subject\":{},\"keywords\":{},\"creator\":{},\"producer\":{},\"creationDate\":{},\"modificationDate\":{},\"trapped\":{},\"extras\":{}}}",
                option_json(fields.title.as_deref()),
                option_json(fields.author.as_deref()),
                option_json(fields.subject.as_deref()),
                option_json(fields.keywords.as_deref()),
                option_json(fields.creator.as_deref()),
                option_json(fields.producer.as_deref()),
                option_json(fields.creation_date.as_deref()),
                option_json(fields.modification_date.as_deref()),
                crate::info_extras::trapped_json(info_extras.as_ref()),
                crate::info_extras::entries_json(info_extras.as_ref()),
            ),
            None => "null".to_owned(),
        };
        let xmp = match &xmp {
            Some(fields) => {
                let empty = pdf2::MetadataExtras::default();
                let extras = extras.as_ref().unwrap_or(&empty);
                format!(
                    "{{\"title\":{},\"creator\":{},\"description\":{},\"producer\":{},\"creationDate\":{},\"modificationDate\":{},\"keywords\":[{}],\"language\":{}}}",
                    option_json(fields.title.as_deref()),
                    option_json(fields.creator.as_deref()),
                    option_json(fields.description.as_deref()),
                    option_json(fields.producer.as_deref()),
                    option_json(fields.creation_date.as_deref()),
                    option_json(fields.modification_date.as_deref()),
                    extras
                        .keywords
                        .iter()
                        .map(|keyword| json::string(keyword))
                        .collect::<Vec<_>>()
                        .join(","),
                    option_json(extras.language.as_deref()),
                )
            }
            None => "null".to_owned(),
        };
        println!(
            "{{\"file\":{},\"version\":{},\"pages\":{pages},\"encrypted\":{},\"permissions\":{permissions},\"catalogPermissions\":{catalog_permissions},\"encryption\":{encryption},\"metadata\":{metadata},\"info\":{info},\"xmp\":{xmp}}}",
            json::string(&display(run)),
            json::string(document.version()),
            document.is_encrypted(),
        );
    } else {
        println!("file: {}", display(run));
        println!("version: {}", document.version());
        println!("pages: {pages}");
        println!("encrypted: {}", yes_no(document.is_encrypted()));
        if let Some(value) = permissions {
            println!("permissions: {value}");
        }
        println!("metadata: {}", yes_no(metadata));
        if let Some(fields) = &info {
            for (label, value) in [
                ("info title", fields.title.as_deref()),
                ("info author", fields.author.as_deref()),
                ("info subject", fields.subject.as_deref()),
                ("info keywords", fields.keywords.as_deref()),
                ("info creator", fields.creator.as_deref()),
                ("info producer", fields.producer.as_deref()),
                ("info creation date", fields.creation_date.as_deref()),
                (
                    "info modification date",
                    fields.modification_date.as_deref(),
                ),
            ] {
                if let Some(value) = value {
                    println!("{label}: {value}");
                }
            }
        }
        crate::info_extras::print_text(info_extras.as_ref());
        if let Some(fields) = &xmp {
            if let Some(title) = &fields.title {
                println!("title: {title}");
            }
            if let Some(creator) = &fields.creator {
                println!("creator: {creator}");
            }
            if let Some(description) = &fields.description {
                println!("description: {description}");
            }
            if let Some(producer) = &fields.producer {
                println!("producer: {producer}");
            }
            if let Some(creation) = &fields.creation_date {
                println!("creation date: {creation}");
            }
            if let Some(modification) = &fields.modification_date {
                println!("modification date: {modification}");
            }
        }
    }
    Ok(())
}
pub fn declared_pages(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let declared = document
        .declared_page_count()
        .map_err(|error| at(run, error))?;
    let actual = document.page_count().map_err(|error| at(run, error))?;
    if run.json {
        println!(
            "{{\"file\":{},\"declared\":{declared},\"actual\":{actual}}}",
            json::string(&display(run))
        );
    } else {
        println!("declared: {declared}");
        println!("actual: {actual}");
    }
    Ok(())
}
/// `annotations`: every page annotation with subtype, rectangle and flags.
pub fn annotations(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let annotations = document.annotations().map_err(|error| at(run, error))?;
    if run.json {
        let mut out = json::buffer_stdout();
        let file = json::string(&display(run));
        let _ = write!(out, "{{\"file\":{file},\"annotations\":[");
        for (index, (page, annotation)) in annotations.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"page\":{},\"object\":", page + 1);
            if let Some(id) = annotation.id {
                json::write_string(&mut out, &object_text(id));
            } else {
                let _ = write!(out, "null");
            }
            let _ = write!(out, ",\"subtype\":");
            json::write_string(&mut out, &annotation.subtype);
            let _ = write!(out, ",\"rect\":");
            json::write_numbers(
                &mut out,
                Some([
                    annotation.rect.x0,
                    annotation.rect.y0,
                    annotation.rect.x1,
                    annotation.rect.y1,
                ]),
            );
            let _ = write!(out, ",\"contents\":");
            json::write_string_option(&mut out, annotation.contents.as_deref());
            let _ = write!(out, ",\"flags\":{}}}", annotation.flags);
        }
        let _ = writeln!(out, "]}}");
    } else {
        let mut out = json::buffer_stdout();
        for (page, annotation) in &annotations {
            let object = annotation.id.map_or_else(|| "-".to_owned(), object_text);
            let contents = annotation
                .contents
                .as_deref()
                .map(|text| format!(" contents: {text}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "page {}: {} {object} rect [{}, {}, {}, {}] flags {}{contents}",
                page + 1,
                annotation.subtype,
                annotation.rect.x0,
                annotation.rect.y0,
                annotation.rect.x1,
                annotation.rect.y1,
                annotation.flags,
            );
        }
    }
    Ok(())
}

/// `fill`: set a text or choice field value and write the incremental update.
pub fn fill(
    run: &Run,
    field: &str,
    value: &str,
    need_appearances: bool,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = pdf2::MutableDocument::new(open(run)?);
    edit.set_text(field, value, (need_appearances).then_some(true))
        .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    println!("wrote {}: field `{field}` set to `{value}`", path_text(out));
    Ok(())
}

/// `form-field`: details of one named AcroForm field.
pub fn form_field(run: &Run, name: &str) -> Result<(), Failure> {
    let document = open(run)?;
    let Some(field) = pdf2::field(&document, name).map_err(|error| at(run, error))? else {
        if run.json {
            println!(
                "{{\"file\":{},\"field\":null}}",
                json::string(&display(run))
            );
        } else {
            println!("none");
        }
        return Ok(());
    };
    let value = field.value.as_ref().map(pdf2::FieldValue::as_text);
    let default = field.default.as_ref().map(pdf2::FieldValue::as_text);
    let widget_rects: Vec<String> = field
        .widgets
        .iter()
        .map(|widget| {
            json::numbers(Some([
                widget.rect.x0,
                widget.rect.y0,
                widget.rect.x1,
                widget.rect.y1,
            ]))
        })
        .collect();
    if run.json {
        println!(
            "{{\"file\":{},\"name\":{},\"kind\":{},\"value\":{},\"default\":{},\"flags\":{},\"widgets\":[{}]}}",
            json::string(&display(run)),
            json::string(&field.name),
            json::string(field.kind.as_name()),
            option_json(value),
            option_json(default),
            field.flags,
            widget_rects.join(","),
        );
    } else {
        println!("name: {}", field.name);
        println!("kind: {}", field.kind.as_name());
        println!("value: {}", value.unwrap_or(""));
        println!("default: {}", default.unwrap_or(""));
        println!("flags: {}", field.flags);
        for rect in widget_rects {
            println!("widget: {rect}");
        }
    }
    Ok(())
}

/// `forms`: AcroForm fields with their current values and flags, the
/// document's `/AcroForm /DR` default resources with `--defaults`, or its
/// `/NeedAppearances` and `/SigFlags` settings with `--settings`.
pub fn forms(run: &Run, settings: bool, defaults: bool) -> Result<(), Failure> {
    let document = open(run)?;
    if defaults {
        return crate::form_defaults::forms_defaults(run, &document);
    }
    if settings {
        let need_appearances = document
            .form_need_appearances()
            .map_err(|error| at(run, error))?;
        let signature_flags = document
            .form_signature_flags()
            .map_err(|error| at(run, error))?;
        if run.json {
            println!(
                "{{\"file\":{},\"needAppearances\":{need_appearances},\"signatureFlags\":{signature_flags}}}",
                json::string(&display(run))
            );
        } else {
            println!("need appearances: {need_appearances}");
            println!("signature flags: {signature_flags}");
        }
        return Ok(());
    }
    let fields = pdf2::fields(&document).map_err(|error| at(run, error))?;
    if run.json {
        let mut out = json::buffer_stdout();
        let _ = write!(
            out,
            "{{\"file\":{},\"fields\":[",
            json::string(&display(run))
        );
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"name\":");
            json::write_string(&mut out, &field.name);
            let _ = write!(out, ",\"kind\":");
            json::write_string(&mut out, field.kind.as_name());
            let _ = write!(out, ",\"value\":");
            if let Some(value) = field.value.as_ref() {
                json::write_string(&mut out, value.as_text());
            } else {
                let _ = write!(out, "null");
            }
            let _ = write!(out, ",\"default\":");
            if let Some(value) = field.default.as_ref() {
                json::write_string(&mut out, value.as_text());
            } else {
                let _ = write!(out, "null");
            }
            let _ = write!(out, ",\"flags\":{}}}", field.flags);
        }
        let _ = writeln!(out, "]}}");
    } else {
        let mut out = json::buffer_stdout();
        for field in &fields {
            let value = field
                .value
                .as_ref()
                .map(|value| value.as_text())
                .unwrap_or("-");
            let _ = writeln!(
                out,
                "{}: {} value {} flags {}",
                field.name,
                field.kind.as_name(),
                value,
                field.flags
            );
        }
    }
    Ok(())
}
/// `field-choices`: list the `/Opt` options of a named choice field.
pub fn field_choices(run: &Run, name: &str) -> Result<(), Failure> {
    let document = open(run)?;
    let Some(field) = pdf2::field(&document, name).map_err(|error| at(run, error))? else {
        return Err(Failure::input(format!(
            "{}: no form field named `{name}`",
            display(run)
        )));
    };
    let choices = field.choices(&document).map_err(|error| at(run, error))?;
    if run.json {
        let items: Vec<String> = choices
            .iter()
            .map(|choice| {
                format!(
                    "{{\"export\":{},\"display\":{}}}",
                    json::string(&choice.export),
                    json::string(&choice.display),
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"field\":{},\"choices\":[{}]}}",
            json::string(&display(run)),
            json::string(name),
            items.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for choice in &choices {
            let _ = writeln!(out, "{}: {}", choice.export, choice.display);
        }
    }
    Ok(())
}
/// `set-button`: select a button appearance state and write the incremental update.
pub fn set_button(run: &Run, field: &str, state: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = pdf2::MutableDocument::new(open(run)?);
    edit.set_button(field, state)
        .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    println!(
        "wrote {}: field `{field}` button state `{state}`",
        path_text(out)
    );
    Ok(())
}
/// `destinations`: named destinations with their resolved page and kind.
pub fn destinations(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let entries = document
        .named_destinations()
        .map_err(|error| at(run, error))?;
    if run.json {
        let items: Vec<String> = entries
            .iter()
            .map(|entry| -> Result<String, Failure> {
                let page = match entry.destination.page {
                    Some(index) => (index + 1).to_string(),
                    None => "null".to_owned(),
                };
                let detail = document
                    .named_destination_detail(&entry.name)
                    .map_err(|error| at(run, error))?;
                Ok(format!(
                    "{{\"name\":{},\"page\":{page},\"kind\":{},\"view\":{}}}",
                    json::string(&entry.name),
                    json::string(destination_kind_name(entry.destination.kind)),
                    destination_view_json(detail.as_ref().map(|detail| &detail.view)),
                ))
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        println!(
            "{{\"file\":{},\"destinations\":[{}]}}",
            json::string(&display(run)),
            items.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for entry in &entries {
            let page = entry.destination.page.map_or_else(
                || "unresolved".to_owned(),
                |index| format!("page {}", index + 1),
            );
            let _ = writeln!(
                out,
                "{} -> {} ({})",
                entry.name,
                page,
                destination_kind_name(entry.destination.kind)
            );
        }
    }
    Ok(())
}

/// `fragment`: resolve a URI fragment identifier to a destination.
pub fn fragment(run: &Run, uri: &str) -> Result<(), Failure> {
    let document = open(run)?;
    let destination = document
        .fragment_destination(uri)
        .map_err(|error| at(run, error))?;
    if run.json {
        let value = match &destination {
            Some(destination) => format!(
                "{{\"page\":{},\"kind\":{}}}",
                match destination.page {
                    Some(index) => (index + 1).to_string(),
                    None => "null".to_owned(),
                },
                json::string(destination_kind_name(destination.kind)),
            ),
            None => "null".to_owned(),
        };
        println!(
            "{{\"file\":{},\"uri\":{},\"destination\":{value}}}",
            json::string(&display(run)),
            json::string(uri)
        );
    } else {
        match destination {
            Some(destination) => {
                let page = match destination.page {
                    Some(index) => format!("page {}", index + 1),
                    None => "unresolved".to_owned(),
                };
                println!("{page} ({})", destination_kind_name(destination.kind));
            }
            None => println!("none"),
        }
    }
    Ok(())
}

/// `parts`: the catalog's PDF 2.0 `/DPartRoot` hierarchy.
pub fn parts(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let entries = document.document_parts().map_err(|error| at(run, error))?;
    if run.json {
        let items: Vec<String> = entries
            .iter()
            .map(|part| {
                let id = match part.id {
                    Some(id) => json::string(&object_text(id)),
                    None => "null".to_owned(),
                };
                let parent = match part.parent {
                    Some(id) => json::string(&object_text(id)),
                    None => "null".to_owned(),
                };
                let children = part
                    .children
                    .iter()
                    .map(|id| json::string(&object_text(*id)))
                    .collect::<Vec<_>>()
                    .join(",");
                format!("{{\"id\":{id},\"parent\":{parent},\"children\":[{children}]}}")
            })
            .collect();
        println!(
            "{{\"file\":{},\"parts\":[{}]}}",
            json::string(&display(run)),
            items.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for part in &entries {
            let _ = writeln!(out, "part {}", object_text_or_dash(part.id));
            if let Some(parent) = part.parent {
                let _ = writeln!(out, "  parent: {}", object_text(parent));
            }
            if !part.children.is_empty() {
                let children = part
                    .children
                    .iter()
                    .map(|id| object_text(*id))
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = writeln!(out, "  children: {children}");
            }
        }
    }
    Ok(())
}
/// `stream-data`: decode one object stream and print its bytes as text.
pub fn stream_data(run: &Run, number: u32) -> Result<(), Failure> {
    let document = open(run)?;
    let id = pdf2::ObjectId::new(number, 0);
    let data = document.stream_data(id).map_err(|error| at(run, error))?;
    if run.json {
        println!(
            "{{\"file\":{},\"object\":{number},\"bytes\":{},\"data\":{}}}",
            json::string(&display(run)),
            data.len(),
            json::string(&String::from_utf8_lossy(&data)),
        );
    } else {
        println!("{}", String::from_utf8_lossy(&data));
    }
    Ok(())
}

/// `pieces`: `/PieceInfo` application entries on selected pages.
pub fn pieces(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let indexes: Vec<usize> = match selection {
        Selection::All => (1..=count).collect(),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    display(run)
                )));
            }
            vec![page]
        }
    };
    if run.json {
        let mut entries = Vec::new();
        for page in indexes {
            for piece in document
                .page_piece_info(page - 1)
                .map_err(|error| at(run, error))?
            {
                let modified = piece
                    .last_modified
                    .as_ref()
                    .map(|date| json::string(&date.format()));
                entries.push(format!(
                    "{{\"page\":{page},\"application\":{},\"lastModified\":{},\"privateType\":{}}}",
                    json::string(&piece.application),
                    modified.unwrap_or_else(|| "null".to_owned()),
                    option_json(piece.private_type.as_deref()),
                ));
            }
        }
        println!(
            "{{\"file\":{},\"pieces\":[{}]}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for page in indexes {
            for piece in document
                .page_piece_info(page - 1)
                .map_err(|error| at(run, error))?
            {
                let _ = write!(out, "page {page}: {}", piece.application);
                if let Some(date) = &piece.last_modified {
                    let _ = write!(out, " modified: {}", date.format());
                }
                if let Some(kind) = piece.private_type.as_deref() {
                    let _ = write!(out, " private: {kind}");
                }
                let _ = writeln!(out);
            }
        }
    }
    Ok(())
}

/// `associated-files`: catalog and page `/AF` file specifications.
pub fn associated_files(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let files = document
        .associated_files()
        .map_err(|error| at(run, error))?;
    if run.json {
        let entries: Vec<String> = files
            .iter()
            .map(|(page, file)| {
                let page_json = match page {
                    Some(index) => (index + 1).to_string(),
                    None => "null".to_owned(),
                };
                let stream = match file.stream {
                    Some(id) => json::string(&object_text(id)),
                    None => "null".to_owned(),
                };
                format!(
                    "{{\"page\":{page_json},\"filename\":{},\"description\":{},\"relationship\":{},\"stream\":{stream}}}",
                    option_json(file.filename.as_deref()),
                    option_json(file.description.as_deref()),
                    option_json(file.relationship.as_deref()),
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"associatedFiles\":[{}]}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for (page, file) in &files {
            let scope = page.map_or_else(
                || "catalog".to_owned(),
                |index| format!("page {}", index + 1),
            );
            let filename = file.filename.as_deref().unwrap_or("-");
            let mut details = Vec::new();
            if let Some(description) = &file.description {
                details.push(format!("description: {description}"));
            }
            if let Some(relationship) = &file.relationship {
                details.push(format!("relationship: {relationship}"));
            }
            if let Some(stream) = file.stream {
                details.push(format!("stream: {}", object_text(stream)));
            }
            if details.is_empty() {
                let _ = writeln!(out, "{scope}: {filename}");
            } else {
                let _ = writeln!(out, "{scope}: {filename} ({})", details.join(", "));
            }
        }
    }
    Ok(())
}

/// `associated-file-data`: decode and write one associated file's stream.
pub fn associated_file_data(run: &Run, index: usize, out: &Path) -> Result<(), Failure> {
    let document = open(run)?;
    let files = document
        .associated_files()
        .map_err(|error| at(run, error))?;
    let Some((_, file)) = files.get(index) else {
        return Err(Failure::input(format!(
            "{}: associated file {} does not exist (the document has {})",
            display(run),
            index + 1,
            files.len()
        )));
    };
    let data = document
        .associated_file_data(file)
        .map_err(|error| at(run, error))?;
    std::fs::write(out, &data).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    if run.json {
        println!(
            "{{\"file\":{},\"index\":{index},\"bytes\":{},\"out\":{}}}",
            json::string(&display(run)),
            data.len(),
            json::string(&path_text(out)),
        );
    } else {
        println!("wrote {} ({} bytes)", path_text(out), data.len());
    }
    Ok(())
}

/// `intents`: the catalog's `/OutputIntents` array.
pub fn intents(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let entries = document.output_intents().map_err(|error| at(run, error))?;
    if run.json {
        let items: Vec<String> = entries
            .iter()
            .map(|intent| {
                let profile = match intent.destination_profile {
                    Some(id) => json::string(&object_text(id)),
                    None => "null".to_owned(),
                };
                format!(
                    "{{\"subtype\":{},\"outputConditionIdentifier\":{},\"outputCondition\":{},\"registryName\":{},\"info\":{},\"destinationProfile\":{profile}}}",
                    json::string(&intent.subtype),
                    option_json(intent.output_condition_identifier.as_deref()),
                    option_json(intent.output_condition.as_deref()),
                    option_json(intent.registry_name.as_deref()),
                    option_json(intent.info.as_deref()),
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"intents\":[{}]}}",
            json::string(&display(run)),
            items.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for intent in &entries {
            let mut parts = vec![intent.subtype.clone()];
            for (label, value) in [
                ("identifier", intent.output_condition_identifier.as_deref()),
                ("condition", intent.output_condition.as_deref()),
                ("registry", intent.registry_name.as_deref()),
                ("info", intent.info.as_deref()),
            ] {
                if let Some(value) = value {
                    parts.push(format!("{label}: {value}"));
                }
            }
            if let Some(profile) = intent.destination_profile {
                parts.push(format!("profile: {}", object_text(profile)));
            }
            let _ = writeln!(out, "{}", parts.join(", "));
        }
    }
    Ok(())
}
/// `set-metadata`: replace the catalog XMP packet and write the incremental update.
pub fn set_metadata(run: &Run, xmp: &Path, out: &Path) -> Result<(), Failure> {
    let data = std::fs::read(xmp)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(xmp))))?;
    let mut edit = pdf2::MutableDocument::new(open(run)?);
    edit.set_metadata(&data).map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    println!(
        "wrote {}: embedded XMP packet from {}",
        path_text(out),
        path_text(xmp)
    );
    Ok(())
}

/// `output-profile`: write one output intent's `/DestOutputProfile` bytes.
pub fn output_profile(run: &Run, index: usize, out: &Path) -> Result<(), Failure> {
    let document = open(run)?;
    let intents = document.output_intents().map_err(|error| at(run, error))?;
    let Some(intent) = intents.get(index) else {
        return Err(Failure::input(format!(
            "{}: output intent {} does not exist (the document has {})",
            display(run),
            index + 1,
            intents.len()
        )));
    };
    let Some(data) = document
        .output_intent_profile(intent)
        .map_err(|error| at(run, error))?
    else {
        return Err(Failure::input(format!(
            "{}: output intent {} has no /DestOutputProfile",
            display(run),
            index + 1
        )));
    };
    std::fs::write(out, &data).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    if run.json {
        println!(
            "{{\"file\":{},\"index\":{index},\"subtype\":{},\"bytes\":{},\"out\":{}}}",
            json::string(&display(run)),
            json::string(&intent.subtype),
            data.len(),
            json::string(&path_text(out)),
        );
    } else {
        println!(
            "wrote {} ({} bytes, {})",
            path_text(out),
            data.len(),
            intent.subtype
        );
    }
    Ok(())
}

/// `set-info`: update trailer `/Info` fields and write the incremental update.
pub fn set_info(
    run: &Run,
    changes: &pdf2::DocumentInfo,
    trapped: Option<pdf2::InfoTrapped>,
    entries: &[(String, Option<String>)],
    out: &Path,
) -> Result<(), Failure> {
    let document = open(run)?;
    let mut info = document
        .info_fields()
        .map_err(|error| at(run, error))?
        .unwrap_or_default();
    if changes.title.is_some() {
        info.title.clone_from(&changes.title);
    }
    if changes.author.is_some() {
        info.author.clone_from(&changes.author);
    }
    if changes.subject.is_some() {
        info.subject.clone_from(&changes.subject);
    }
    if changes.keywords.is_some() {
        info.keywords.clone_from(&changes.keywords);
    }
    if changes.creator.is_some() {
        info.creator.clone_from(&changes.creator);
    }
    if changes.producer.is_some() {
        info.producer.clone_from(&changes.producer);
    }
    if changes.creation_date.is_some() {
        info.creation_date.clone_from(&changes.creation_date);
    }
    if changes.modification_date.is_some() {
        info.modification_date
            .clone_from(&changes.modification_date);
    }
    let mut edit = pdf2::MutableDocument::new(document);
    edit.set_info_fields(&info)
        .map_err(|error| at(run, error))?;
    crate::info_extras::apply_set_info_extras(&mut edit, trapped, entries)
        .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    println!("wrote {}: updated /Info", path_text(out));
    Ok(())
}

/// `viewer`: the catalog's `/ViewerPreferences`.
pub fn viewer(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let preferences = document
        .viewer_preferences()
        .map_err(|error| at(run, error))?;
    let print = document
        .viewer_print_preferences()
        .map_err(|error| at(run, error))?;
    let boundaries = document
        .viewer_boundary_preferences()
        .map_err(|error| at(run, error))?
        .unwrap_or_default();
    if run.json {
        let value = match &preferences {
            Some(preferences) => {
                let print = print.clone().unwrap_or_default();
                let ranges = print
                    .print_page_range
                    .iter()
                    .map(|(first, last)| format!("[{first},{last}]"))
                    .collect::<Vec<_>>()
                    .join(",");
                let enforce = print
                    .enforce
                    .iter()
                    .map(|key| json::string(key))
                    .collect::<Vec<_>>()
                    .join(",");
                let copies = print
                    .num_copies
                    .map_or_else(|| "null".to_owned(), |copies| copies.to_string());
                format!(
                    "{{\"hideToolbar\":{},\"hideMenubar\":{},\"hideWindowUI\":{},\"fitWindow\":{},\"centerWindow\":{},\"displayDocTitle\":{},\"directionRightToLeft\":{},\"printScalingNone\":{},\"pickTrayByPdfSize\":{},\"nonFullScreenPageMode\":{},\"duplex\":{},\"printPageRange\":[{ranges}],\"numCopies\":{copies},\"enforce\":[{enforce}],\"viewArea\":{},\"viewClip\":{},\"printArea\":{},\"printClip\":{}}}",
                    preferences.hide_toolbar,
                    preferences.hide_menubar,
                    preferences.hide_window_ui,
                    preferences.fit_window,
                    preferences.center_window,
                    preferences.display_doc_title,
                    preferences.direction_right_to_left,
                    preferences.print_scaling_none,
                    preferences.pick_tray_by_pdf_size,
                    option_json(preferences.non_full_screen_page_mode.as_deref()),
                    option_json(preferences.duplex.as_deref()),
                    option_json(boundaries.view_area.as_deref()),
                    option_json(boundaries.view_clip.as_deref()),
                    option_json(boundaries.print_area.as_deref()),
                    option_json(boundaries.print_clip.as_deref()),
                )
            }
            None => "null".to_owned(),
        };
        println!(
            "{{\"file\":{},\"viewerPreferences\":{value}}}",
            json::string(&display(run))
        );
    } else {
        let Some(preferences) = preferences else {
            println!("none");
            return Ok(());
        };
        for (label, value) in [
            ("hide toolbar", preferences.hide_toolbar),
            ("hide menubar", preferences.hide_menubar),
            ("hide window ui", preferences.hide_window_ui),
            ("fit window", preferences.fit_window),
            ("center window", preferences.center_window),
            ("display doc title", preferences.display_doc_title),
            (
                "direction right to left",
                preferences.direction_right_to_left,
            ),
            ("print scaling none", preferences.print_scaling_none),
            ("pick tray by pdf size", preferences.pick_tray_by_pdf_size),
        ] {
            println!("{label}: {}", yes_no(value));
        }
        if let Some(mode) = &preferences.non_full_screen_page_mode {
            println!("non-full-screen page mode: {mode}");
        }
        if let Some(duplex) = &preferences.duplex {
            println!("duplex: {duplex}");
        }
        for (label, value) in [
            ("view area", boundaries.view_area.as_deref()),
            ("view clip", boundaries.view_clip.as_deref()),
            ("print area", boundaries.print_area.as_deref()),
            ("print clip", boundaries.print_clip.as_deref()),
        ] {
            if let Some(value) = value {
                println!("{label}: {value}");
            }
        }
        let print = print.unwrap_or_default();
        if let Some(copies) = print.num_copies {
            println!("num copies: {copies}");
        }
        for (first, last) in &print.print_page_range {
            println!("print page range: {} {}", first + 1, last + 1);
        }
        if !print.enforce.is_empty() {
            println!("enforce: {}", print.enforce.join(", "));
        }
    }
    Ok(())
}

/// `xmp`: the raw catalog XMP packet.
pub fn xmp(run: &Run, out: Option<&Path>) -> Result<(), Failure> {
    let document = open(run)?;
    let Some(packet) = document.metadata().map_err(|error| at(run, error))? else {
        return Err(Failure::input(format!(
            "{}: the document has no XMP metadata",
            display(run)
        )));
    };
    if let Some(path) = out {
        std::fs::write(path, &packet).map_err(|error| {
            Failure::input(format!("{}: {}: {error}", display(run), path_text(path)))
        })?;
        println!("wrote {} ({} bytes)", path_text(path), packet.len());
    } else {
        use std::io::Write;
        std::io::stdout()
            .write_all(&packet)
            .map_err(|error| Failure::input(error.to_string()))?;
    }
    Ok(())
}

/// `requirements`: the catalog's `/Requirements` document entries.
pub fn requirements(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let entries = document.requirements().map_err(|error| at(run, error))?;
    if run.json {
        let items: Vec<String> = entries
            .iter()
            .map(|entry| {
                format!(
                    "{{\"requirementType\":{},\"subtype\":{},\"version\":{},\"info\":{}}}",
                    option_json(entry.requirement_type.as_deref()),
                    json::string(&entry.subtype),
                    option_json(entry.version.as_deref()),
                    option_json(entry.info.as_deref()),
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"requirements\":[{}]}}",
            json::string(&display(run)),
            items.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for entry in &entries {
            let mut parts = vec![entry.subtype.clone()];
            if let Some(kind) = &entry.requirement_type {
                parts.push(format!("type: {kind}"));
            }
            if let Some(version) = &entry.version {
                parts.push(format!("version: {version}"));
            }
            if let Some(info) = &entry.info {
                parts.push(format!("info: {info}"));
            }
            let _ = writeln!(out, "{}", parts.join(", "));
        }
    }
    Ok(())
}
/// `metadata-fields`: the parsed XMP metadata fields.
pub fn metadata_fields(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let fields = document.metadata_fields().map_err(|error| at(run, error))?;
    let extras = document
        .metadata_extras()
        .map_err(|error| at(run, error))?
        .unwrap_or_default();
    if run.json {
        match fields {
            Some(fields) => println!(
                "{{\"file\":{},\"fields\":{{\"title\":{},\"creator\":{},\"description\":{},\"producer\":{},\"creationDate\":{},\"modificationDate\":{},\"keywords\":[{}],\"language\":{}}}}}",
                json::string(&display(run)),
                option_json(fields.title.as_deref()),
                option_json(fields.creator.as_deref()),
                option_json(fields.description.as_deref()),
                option_json(fields.producer.as_deref()),
                option_json(fields.creation_date.as_deref()),
                option_json(fields.modification_date.as_deref()),
                extras
                    .keywords
                    .iter()
                    .map(|keyword| json::string(keyword))
                    .collect::<Vec<_>>()
                    .join(","),
                option_json(extras.language.as_deref()),
            ),
            None => println!(
                "{{\"file\":{},\"fields\":null}}",
                json::string(&display(run))
            ),
        }
    } else if let Some(fields) = fields {
        for (label, value) in [
            ("title", fields.title.as_deref()),
            ("creator", fields.creator.as_deref()),
            ("description", fields.description.as_deref()),
            ("producer", fields.producer.as_deref()),
            ("creation date", fields.creation_date.as_deref()),
            ("modification date", fields.modification_date.as_deref()),
            ("language", extras.language.as_deref()),
        ] {
            if let Some(value) = value {
                println!("{label}: {value}");
            }
        }
        if !extras.keywords.is_empty() {
            println!("keywords: {}", extras.keywords.join(", "));
        }
    } else {
        println!("none");
    }
    Ok(())
}

/// `extensions`: the catalog's `/Extensions` developer entries.
pub fn extensions(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let entries = document.extensions().map_err(|error| at(run, error))?;
    if run.json {
        let items: Vec<String> = entries
            .iter()
            .map(|entry| {
                let level = entry
                    .extension_level
                    .map_or_else(|| "null".to_owned(), |value| value.to_string());
                format!(
                    "{{\"developer\":{},\"baseVersion\":{},\"extensionLevel\":{level}}}",
                    json::string(&entry.developer),
                    option_json(entry.base_version.as_deref()),
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"extensions\":[{}]}}",
            json::string(&display(run)),
            items.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for entry in &entries {
            let mut parts = vec![entry.developer.clone()];
            if let Some(base) = &entry.base_version {
                parts.push(format!("base: {base}"));
            }
            if let Some(level) = entry.extension_level {
                parts.push(format!("level: {level}"));
            }
            let _ = writeln!(out, "{}", parts.join(", "));
        }
    }
    Ok(())
}

fn destination_kind_name(kind: DestinationKind) -> &'static str {
    match kind {
        DestinationKind::Fit => "fit",
        DestinationKind::FitHorizontally => "fit-horizontal",
        DestinationKind::FitVertically => "fit-vertical",
        DestinationKind::FitRectangle => "fit-rectangle",
        DestinationKind::Xyz => "xyz",
        DestinationKind::Unknown => "unknown",
    }
}

/// `set-default`: set a field's default `/DV` value and write the incremental update.
pub fn set_default(run: &Run, field: &str, value: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = pdf2::MutableDocument::new(open(run)?);
    edit.set_default(field, value)
        .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    println!(
        "wrote {}: field `{field}` default set to `{value}`",
        path_text(out)
    );
    Ok(())
}

/// `outlines`: the bookmark tree, in document order.
pub fn outlines(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let items = document.outlines().map_err(|error| at(run, error))?;
    let actions = document
        .outline_actions_with_next()
        .map_err(|error| at(run, error))?;
    let details = document
        .outline_destinations_detail()
        .map_err(|error| at(run, error))?;
    if run.json {
        println!(
            "{{\"file\":{},\"outlines\":[{}]}}",
            json::string(&display(run)),
            items
                .iter()
                .zip(actions.iter())
                .zip(details.iter())
                .map(|((item, node), detail)| outline_json(item, Some(node), Some(detail)))
                .collect::<Vec<_>>()
                .join(",")
        );
    } else {
        outline_lines(&items, 0, &mut json::buffer_stdout());
    }
    Ok(())
}

fn outline_json(
    item: &OutlineItem,
    node: Option<&OutlineActionStepNode>,
    detail: Option<&pdf2::OutlineDestinationDetail>,
) -> String {
    let destination = item.destination.as_ref().map(|destination| {
        let page = match destination.page {
            Some(index) => (index + 1).to_string(),
            None => "null".to_owned(),
        };
        let view = detail.and_then(|d| d.destination.as_ref()).map(|d| &d.view);
        format!(
            "{{\"page\":{page},\"kind\":{},\"view\":{}}}",
            json::string(destination_kind_name(destination.kind)),
            destination_view_json(view),
        )
    });
    let action = node
        .and_then(|node| node.action.as_ref())
        .map_or_else(|| "null".to_owned(), actions::action_step_json_fields);
    format!(
        "{{\"title\":{},\"open\":{},\"bold\":{},\"italic\":{},\"destination\":{},\"action\":{action},\"children\":[{}]}}",
        json::string(&item.title),
        item.open,
        item.bold,
        item.italic,
        destination.unwrap_or_else(|| "null".to_owned()),
        item.children
            .iter()
            .enumerate()
            .map(|(index, child)| {
                outline_json(
                    child,
                    node.and_then(|node| node.children.get(index)),
                    detail.and_then(|detail| detail.children.get(index)),
                )
            })
            .collect::<Vec<_>>()
            .join(","),
    )
}

fn outline_lines(items: &[OutlineItem], depth: usize, out: &mut impl std::io::Write) {
    for item in items {
        let destination = item
            .destination
            .as_ref()
            .and_then(|destination| destination.page)
            .map(|index| format!(" -> page {}", index + 1))
            .unwrap_or_default();
        let _ = writeln!(out, "{}{}{destination}", "  ".repeat(depth), item.title);
        outline_lines(&item.children, depth + 1, out);
    }
}

/// `attach`: embed a file under a name and write the incremental update.
pub fn attach(
    run: &Run,
    name: &str,
    payload: &Path,
    description: Option<&str>,
    relationship: Option<&str>,
    target: &AttachTarget,
    out: &Path,
) -> Result<(), Failure> {
    let data = std::fs::read(payload)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(payload))))?;
    let mut edit = pdf2::MutableDocument::new(open(run)?);
    match target {
        AttachTarget::Document => {
            edit.attach_file_to_document(name, &data, description, relationship)
                .map_err(|error| at(run, error))?;
        }
        AttachTarget::Annotation { page, annotation } => {
            edit.attach_file_to_annotation(
                *page,
                *annotation,
                name,
                &data,
                description,
                relationship,
            )
            .map_err(|error| at(run, error))?;
        }
        AttachTarget::Embedded if relationship.is_some() => {
            edit.attach_file_with_relationship(name, &data, description, relationship)
                .map_err(|error| at(run, error))?;
        }
        AttachTarget::Embedded => {
            edit.attach_file(name, &data, description)
                .map_err(|error| at(run, error))?;
        }
    }
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    println!(
        "wrote {}: attached `{name}` ({} bytes)",
        path_text(out),
        data.len()
    );
    Ok(())
}

/// `attachments`: list embedded files, extract or verify one by name.
pub fn attachments(
    run: &Run,
    extract: Option<&str>,
    verify: Option<&str>,
    out: Option<&Path>,
) -> Result<(), Failure> {
    let document = open(run)?;
    if let Some(name) = verify {
        return crate::attachment_verify::verify(run, &document, name);
    }
    let files = document.embedded_files().map_err(|error| at(run, error))?;
    if let Some(name) = extract {
        let Some(file) = files.iter().find(|file| file.name == name) else {
            return Err(Failure::input(format!(
                "{}: no attachment named `{name}`",
                display(run)
            )));
        };
        let data = document
            .embedded_file_data(file)
            .map_err(|error| at(run, error))?;
        if let Some(path) = out {
            std::fs::write(path, &data).map_err(|error| {
                Failure::input(format!("{}: {}: {error}", display(run), path_text(path)))
            })?;
            println!("wrote {} ({} bytes)", path_text(path), data.len());
        } else {
            use std::io::Write;
            std::io::stdout()
                .write_all(&data)
                .map_err(|error| Failure::input(error.to_string()))?;
        }
        return Ok(());
    }
    if run.json {
        let entries: Vec<String> = files
            .iter()
            .map(|file| {
                let filename = option_json(file.filename.as_deref());
                let description = option_json(file.description.as_deref());
                format!(
                    "{{\"name\":{},\"filename\":{filename},\"description\":{description},\"object\":{}}}",
                    json::string(&file.name),
                    json::string(&object_text(file.id)),
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"attachments\":[{}]}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for file in &files {
            let description = match file.description.as_deref() {
                Some(text) => format!(" description: {text}"),
                None => String::new(),
            };
            let _ = writeln!(
                out,
                "{}: {} object {}{description}",
                file.name,
                file.filename.as_deref().unwrap_or("-"),
                object_text(file.id),
            );
        }
    }
    Ok(())
}

pub(crate) fn option_json(value: Option<&str>) -> String {
    match value {
        Some(value) => json::string(value),
        None => "null".to_owned(),
    }
}

/// `pages`: one entry per page with its object id, boxes, rotation and content
/// streams.
pub fn pages(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let pages = document.pages().map_err(|error| at(run, error))?;
    let labels = document.page_labels().map_err(|error| at(run, error))?;
    let boxes: Vec<_> = pages
        .iter()
        .map(|page| document.page_boxes(page).map_err(|error| at(run, error)))
        .collect::<Result<_, _>>()?;
    let label_of = |index: usize| {
        labels
            .get(index)
            .map(String::as_str)
            .filter(|label| !label.is_empty())
    };
    if run.json {
        let box_colors: Vec<_> = (0..pages.len())
            .map(|index| {
                document
                    .page_box_color_info(index)
                    .map_err(|error| at(run, error))
            })
            .collect::<Result<_, _>>()?;
        let separations: Vec<_> = (0..pages.len())
            .map(|index| {
                document
                    .page_separation_info(index)
                    .map_err(|error| at(run, error))
            })
            .collect::<Result<_, _>>()?;
        let mut out = json::buffer_stdout();
        let file = json::string(&display(run));
        let _ = write!(out, "{{\"file\":{file},\"pages\":[");
        for (index, page) in pages.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"index\":{},\"object\":", index + 1);
            let object = page.id.map(object_text);
            json::write_string_option(&mut out, object.as_deref());
            let _ = write!(out, ",\"mediaBox\":");
            json::write_numbers(&mut out, page.media_box.map(rect_array));
            let _ = write!(out, ",\"cropBox\":");
            json::write_numbers(&mut out, page.crop_box.map(rect_array));
            let _ = write!(out, ",\"trimBox\":");
            json::write_numbers(&mut out, boxes[index].trim_box.map(rect_array));
            let _ = write!(out, ",\"bleedBox\":");
            json::write_numbers(&mut out, boxes[index].bleed_box.map(rect_array));
            let _ = write!(out, ",\"artBox\":");
            json::write_numbers(&mut out, boxes[index].art_box.map(rect_array));
            let _ = write!(out, ",\"rotate\":{},\"contents\":[", page.rotate);
            for (position, id) in page.contents.iter().enumerate() {
                if position > 0 {
                    let _ = write!(out, ",");
                }
                json::write_string(&mut out, &object_text(*id));
            }
            let _ = write!(out, "],\"label\":");
            json::write_string_option(&mut out, label_of(index));
            let _ = write!(
                out,
                ",\"boxColorInfo\":{},\"separationInfo\":{}",
                crate::page_prepress_json::box_color_info(box_colors[index].as_ref()),
                crate::page_prepress_json::separation_info(separations[index].as_ref())
            );
            let _ = write!(out, "}}");
        }
        let _ = writeln!(out, "]}}");
    } else {
        let mut out = json::buffer_stdout();
        for (index, page) in pages.iter().enumerate() {
            let _ = writeln!(out, "page {}", index + 1);
            if let Some(label) = label_of(index) {
                let _ = writeln!(out, "  label: {label}");
            }
            let _ = writeln!(out, "  object: {}", object_text_or_dash(page.id));
            let _ = writeln!(out, "  media box: {}", box_text(page.media_box));
            let _ = writeln!(out, "  crop box: {}", box_text(page.crop_box));
            let _ = writeln!(out, "  trim box: {}", box_text(boxes[index].trim_box));
            let _ = writeln!(out, "  bleed box: {}", box_text(boxes[index].bleed_box));
            let _ = writeln!(out, "  art box: {}", box_text(boxes[index].art_box));
            let _ = writeln!(out, "  rotate: {}", page.rotate);
            let _ = writeln!(
                out,
                "  contents: {}",
                if page.contents.is_empty() {
                    "-".to_owned()
                } else {
                    page.contents
                        .iter()
                        .map(|id| object_text(*id))
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            );
        }
    }
    Ok(())
}

/// `set-box`: set one page box and write the incremental update.
pub fn set_box(
    run: &Run,
    page: usize,
    box_name: &str,
    rect: [f64; 4],
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = pdf2::MutableDocument::new(open(run)?);
    let rect = Rect::new(rect[0], rect[1], rect[2], rect[3]);
    match box_name {
        "media" => edit.set_page_media_box(page - 1, rect),
        "crop" => edit.set_page_crop_box(page - 1, rect),
        "trim" => edit.set_page_trim_box(page - 1, rect),
        "bleed" => edit.set_page_bleed_box(page - 1, rect),
        "art" => edit.set_page_art_box(page - 1, rect),
        _ => return Err(Failure::usage(format!("unknown box `{box_name}`"))),
    }
    .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    println!("wrote {}: page {page} {box_name} box set", path_text(out));
    Ok(())
}

/// `geospatial`: a page's `/GEO` measure dictionary.
pub fn geospatial(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let indexes: Vec<usize> = match selection {
        Selection::All => (1..=count).collect(),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    display(run)
                )));
            }
            vec![page]
        }
    };
    if run.json {
        let mut entries = Vec::new();
        for page in indexes {
            let Some(geo) = document
                .geospatial(page - 1)
                .map_err(|error| at(run, error))?
            else {
                continue;
            };
            let gcs = coordinate_json(&geo.gcs);
            let dcs = geo
                .dcs
                .as_ref()
                .map(coordinate_json)
                .unwrap_or_else(|| "null".to_owned());
            let pdu = geo
                .pdu
                .iter()
                .map(|name| json::string(name))
                .collect::<Vec<_>>()
                .join(",");
            entries.push(format!(
                "{{\"page\":{page},\"bounds\":[{}],\"gcs\":{gcs},\"dcs\":{dcs},\"pdu\":[{pdu}],\"gpts\":[{}],\"lpts\":[{}],\"pcsm\":{}}}",
                geo.bounds.iter().map(|v| format!("{v}")).collect::<Vec<_>>().join(","),
                geo.gpts.iter().map(|v| format!("{v}")).collect::<Vec<_>>().join(","),
                geo.lpts.iter().map(|v| format!("{v}")).collect::<Vec<_>>().join(","),
                match &geo.pcsm {
                    Some(values) => format!("[{}]", values.iter().map(|v| format!("{v}")).collect::<Vec<_>>().join(",")),
                    None => "null".to_owned(),
                },
            ));
        }
        println!(
            "{{\"file\":{},\"geospatial\":[{}]}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for page in indexes {
            if let Some(geo) = document
                .geospatial(page - 1)
                .map_err(|error| at(run, error))?
            {
                let _ = writeln!(out, "page {page}:");
                let _ = writeln!(out, "  gcs: {}", coordinate_text(&geo.gcs));
                if let Some(dcs) = &geo.dcs {
                    let _ = writeln!(out, "  dcs: {}", coordinate_text(dcs));
                }
                if !geo.pdu.is_empty() {
                    let _ = writeln!(out, "  pdu: {}", geo.pdu.join(" "));
                }
                let _ = writeln!(out, "  bounds: {}", number_list(&geo.bounds));
                let _ = writeln!(out, "  gpts: {}", number_list(&geo.gpts));
                let _ = writeln!(out, "  lpts: {}", number_list(&geo.lpts));
                if let Some(pcsm) = &geo.pcsm {
                    let _ = writeln!(out, "  pcsm: {}", number_list(pcsm));
                }
            }
        }
    }
    Ok(())
}

fn coordinate_json(cs: &pdf2::CoordinateSystem) -> String {
    format!(
        "{{\"type\":{},\"epsg\":{},\"wkt\":{}}}",
        option_json(cs.kind.as_deref()),
        match cs.epsg {
            Some(value) => value.to_string(),
            None => "null".to_owned(),
        },
        option_json(cs.wkt.as_deref()),
    )
}

fn coordinate_text(cs: &pdf2::CoordinateSystem) -> String {
    let mut parts = Vec::new();
    if let Some(kind) = &cs.kind {
        parts.push(kind.clone());
    }
    if let Some(epsg) = cs.epsg {
        parts.push(format!("EPSG {epsg}"));
    }
    if let Some(wkt) = &cs.wkt {
        parts.push(wkt.clone());
    }
    parts.join(" ")
}

fn number_list(values: &[f64]) -> String {
    values
        .iter()
        .map(|value| format!("{value}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `add-page`: append a page (with optional content) and write the incremental update.
pub fn add_page(run: &Run, content: Option<&str>, out: &Path) -> Result<(), Failure> {
    let mut edit = pdf2::MutableDocument::new(open(run)?);
    let id = edit
        .add_page(content.unwrap_or("").as_bytes())
        .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    println!(
        "wrote {}: added page object {} {}",
        path_text(out),
        id.number,
        id.generation
    );
    Ok(())
}

/// `page-boxes`: effective media, crop, trim, bleed and art boxes.
pub fn page_boxes(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let indexes: Vec<usize> = match selection {
        Selection::All => (1..=count).collect(),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    display(run)
                )));
            }
            vec![page]
        }
    };
    let mut rows = Vec::with_capacity(indexes.len());
    for page in indexes {
        let page_ref = document.page(page - 1).map_err(|error| at(run, error))?;
        let boxes = document
            .page_boxes(&page_ref)
            .map_err(|error| at(run, error))?;
        rows.push((page, boxes));
    }
    if run.json {
        let mut out = json::buffer_stdout();
        let file = json::string(&display(run));
        let _ = write!(out, "{{\"file\":{file},\"pages\":[");
        for (index, (page, boxes)) in rows.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"page\":{page},\"mediaBox\":");
            json::write_numbers(&mut out, boxes.media_box.map(rect_array));
            let _ = write!(out, ",\"cropBox\":");
            json::write_numbers(&mut out, boxes.crop_box.map(rect_array));
            let _ = write!(out, ",\"trimBox\":");
            json::write_numbers(&mut out, boxes.trim_box.map(rect_array));
            let _ = write!(out, ",\"bleedBox\":");
            json::write_numbers(&mut out, boxes.bleed_box.map(rect_array));
            let _ = write!(out, ",\"artBox\":");
            json::write_numbers(&mut out, boxes.art_box.map(rect_array));
            let _ = write!(out, "}}");
        }
        let _ = writeln!(out, "]}}");
    } else {
        let mut out = json::buffer_stdout();
        for (page, boxes) in rows {
            let rects = [
                boxes.media_box,
                boxes.crop_box,
                boxes.trim_box,
                boxes.bleed_box,
                boxes.art_box,
            ];
            json::write_page_boxes(&mut out, page, rects.map(|rect| rect.map(rect_array)));
        }
    }
    Ok(())
}
/// `page-units`: each page's effective `/UserUnit` and media-box dimensions.
pub fn page_units(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let mut rows = Vec::with_capacity(count);
    for index in 0..count {
        let page = document.page(index).map_err(|error| at(run, error))?;
        let unit = document
            .page_user_unit(&page)
            .map_err(|error| at(run, error))?;
        let (width, height) = page
            .media_box
            .map_or((0.0, 0.0), |rect| (rect.width(), rect.height()));
        rows.push((index + 1, unit, width, height));
    }
    if run.json {
        let mut out = json::buffer_stdout();
        let file = json::string(&display(run));
        let _ = write!(out, "{{\"file\":{file},\"pages\":[");
        for (index, (page, unit, width, height)) in rows.iter().enumerate() {
            if index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"page\":{page},\"userUnit\":");
            json::write_number(&mut out, Some(*unit));
            let _ = write!(out, ",\"mediaWidth\":");
            json::write_number(&mut out, Some(*width));
            let _ = write!(out, ",\"mediaHeight\":");
            json::write_number(&mut out, Some(*height));
            let _ = write!(out, "}}");
        }
        let _ = writeln!(out, "]}}");
    } else {
        let mut out = json::buffer_stdout();
        for (page, unit, width, height) in rows {
            let _ = write!(out, "page {page}: user unit ");
            json::write_number(&mut out, Some(unit));
            let _ = write!(out, " media ");
            json::write_number(&mut out, Some(width));
            let _ = write!(out, " x ");
            json::write_number(&mut out, Some(height));
            let _ = writeln!(out);
        }
    }
    Ok(())
}
/// `page-labels`: each page's label from the catalog `/PageLabels` tree.
pub fn page_labels(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let labels = document.page_labels().map_err(|error| at(run, error))?;
    if run.json {
        let entries: Vec<String> = labels.iter().map(|label| json::string(label)).collect();
        println!(
            "{{\"file\":{},\"labels\":[{}]}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        json::print_labels(&labels);
    }
    Ok(())
}
/// `transparency`: whether the selected pages request transparency (Annex Q).
pub fn transparency(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let indexes: Vec<usize> = match selection {
        Selection::All => (1..=count).collect(),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    display(run)
                )));
            }
            vec![page]
        }
    };
    let mut pages = Vec::with_capacity(indexes.len());
    for page in indexes {
        let value = document
            .page_uses_transparency(page - 1)
            .map_err(|error| at(run, error))?;
        pages.push((page, value));
    }
    if run.json {
        let entries = pages
            .iter()
            .map(|(page, value)| format!("{{\"page\":{page},\"transparent\":{value}}}"))
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "{{\"file\":{},\"pages\":[{}]}}",
            json::string(&display(run)),
            entries
        );
    } else {
        let mut out = json::buffer_stdout();
        for (page, value) in pages {
            let _ = writeln!(out, "page {page}: {}", yes_no(value));
        }
    }
    Ok(())
}

/// `linearization`: the first object's `/Linearized` dictionary.
pub fn linearization(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let info = document.linearization().map_err(|error| at(run, error))?;
    if run.json {
        let value = match &info {
            Some(info) => {
                let number = |value: Option<u64>| {
                    value.map_or_else(|| "null".to_owned(), |value| value.to_string())
                };
                format!(
                    "{{\"version\":{},\"fileLength\":{},\"firstPageObject\":{},\"firstPageEnd\":{},\"pageCount\":{},\"mainXrefOffset\":{},\"hintOffset\":{}}}",
                    info.version,
                    number(info.file_length),
                    info.first_page_object
                        .map_or_else(|| "null".to_owned(), |v| v.to_string()),
                    number(info.first_page_end),
                    info.page_count
                        .map_or_else(|| "null".to_owned(), |v| v.to_string()),
                    number(info.main_xref_offset),
                    number(info.hint_offset),
                )
            }
            None => "null".to_owned(),
        };
        println!(
            "{{\"file\":{},\"linearization\":{value}}}",
            json::string(&display(run))
        );
    } else if let Some(info) = info {
        println!("version: {}", info.version);
        let optional =
            |value: Option<u64>| value.map_or_else(|| "none".to_owned(), |value| value.to_string());
        println!("file length: {}", optional(info.file_length));
        println!(
            "first page object: {}",
            info.first_page_object
                .map_or_else(|| "none".to_owned(), |v| v.to_string())
        );
        println!("first page end: {}", optional(info.first_page_end));
        println!(
            "page count: {}",
            info.page_count
                .map_or_else(|| "none".to_owned(), |v| v.to_string())
        );
        println!("main xref offset: {}", optional(info.main_xref_offset));
        println!("hint offset: {}", optional(info.hint_offset));
    } else {
        println!("none");
    }
    Ok(())
}

/// `page-content-count`: the number of content streams on each selected page.
pub fn page_content_count(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let indexes: Vec<usize> = match selection {
        Selection::All => (1..=count).collect(),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    display(run)
                )));
            }
            vec![page]
        }
    };
    let mut rows = Vec::with_capacity(indexes.len());
    for page_number in indexes {
        let page = document
            .page(page_number - 1)
            .map_err(|error| at(run, error))?;
        rows.push((page_number, page.contents.len()));
    }
    if run.json {
        let entries: Vec<String> = rows
            .iter()
            .map(|(page, streams)| format!("{{\"page\":{page},\"count\":{streams}}}"))
            .collect();
        println!(
            "{{\"file\":{},\"pages\":[{}]}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for (page, streams) in rows {
            let _ = writeln!(out, "page {page}: {streams}");
        }
    }
    Ok(())
}
/// `page-content`: decoded content streams of the selected pages.
pub fn page_content(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let indexes: Vec<usize> = match selection {
        Selection::All => (1..=count).collect(),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    display(run)
                )));
            }
            vec![page]
        }
    };
    let mut pages = Vec::with_capacity(indexes.len());
    for page_number in indexes {
        let page = document
            .page(page_number - 1)
            .map_err(|error| at(run, error))?;
        let content = document
            .page_content(&page)
            .map_err(|error| at(run, error))?;
        pages.push((page_number, content));
    }
    if run.json {
        let items: Vec<String> = pages
            .iter()
            .map(|(page, content)| {
                format!(
                    "{{\"page\":{page},\"content\":{}}}",
                    json::string(&String::from_utf8_lossy(content)),
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"pages\":[{}]}}",
            json::string(&display(run)),
            items.join(",")
        );
    } else {
        let multiple = pages.len() > 1;
        let mut out = json::buffer_stdout();
        for (page, content) in pages {
            if multiple {
                let _ = writeln!(out, "page {page}:");
            }
            let _ = out.write_all(&content);
            if !content.ends_with(b"\n") {
                let _ = out.write_all(b"\n");
            }
        }
    }
    Ok(())
}

/// `measurements`: page and annotation `/Measure` dictionaries.
pub fn measurements(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let indexes: Vec<usize> = match selection {
        Selection::All => (1..=count).collect(),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    display(run)
                )));
            }
            vec![page]
        }
    };
    if run.json {
        let mut entries = Vec::new();
        for page in indexes {
            for measure in document
                .measurements(page - 1)
                .map_err(|error| at(run, error))?
            {
                entries.push(format!(
                    "{{\"page\":{page},\"subtype\":{},\"scaleRatio\":{}}}",
                    json::string(&measure.subtype),
                    option_json(measure.scale_ratio.as_deref()),
                ));
            }
        }
        println!(
            "{{\"file\":{},\"measurements\":[{}]}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for page in indexes {
            for measure in document
                .measurements(page - 1)
                .map_err(|error| at(run, error))?
            {
                let _ = write!(out, "page {page}: {}", measure.subtype);
                if let Some(ratio) = measure.scale_ratio.as_deref() {
                    let _ = write!(out, " ratio: {ratio}");
                }
                let _ = writeln!(out);
            }
        }
    }
    Ok(())
}
/// `search`: find a phrase and print each match's page, text and rectangle.
pub fn search(run: &Run, needle: &str) -> Result<(), Failure> {
    let document = open(run)?;
    let pages = document.search(needle).map_err(|error| at(run, error))?;
    if run.json {
        let entries: Vec<String> = pages
            .iter()
            .flat_map(|page| {
                page.hits.iter().map(move |hit| {
                    format!(
                        "{{\"page\":{},\"text\":{},\"bounds\":{}}}",
                        page.page + 1,
                        json::string(&hit.text),
                        json::numbers(Some(rect_array(hit.bounds))),
                    )
                })
            })
            .collect();
        println!(
            "{{\"file\":{},\"needle\":{},\"matches\":[{}]}}",
            json::string(&display(run)),
            json::string(needle),
            entries.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for page in &pages {
            for hit in &page.hits {
                let _ = writeln!(
                    out,
                    "page {}: {} [{}, {}, {}, {}]",
                    page.page + 1,
                    hit.text,
                    hit.bounds.x0,
                    hit.bounds.y0,
                    hit.bounds.x1,
                    hit.bounds.y1,
                );
            }
        }
    }
    Ok(())
}
/// `glyphs`: painted glyphs with page-space position, advance and size.
pub fn glyphs(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let indexes: Vec<usize> = match selection {
        Selection::All => (1..=count).collect(),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    display(run)
                )));
            }
            vec![page]
        }
    };
    let mut rows = Vec::with_capacity(indexes.len());
    for page_number in indexes {
        let traced =
            render_page_number_traced(&document, page_number - 1, &RenderOptions::default())
                .map_err(|error| at(run, error))?;
        rows.push((page_number, traced.glyphs));
    }
    if run.json {
        let mut out = json::buffer_stdout();
        let file = json::string(&display(run));
        let _ = write!(out, "{{\"file\":{file},\"pages\":[");
        for (row_index, (page, glyphs)) in rows.iter().enumerate() {
            if row_index > 0 {
                let _ = write!(out, ",");
            }
            let _ = write!(out, "{{\"page\":{page},\"glyphs\":[");
            for (index, glyph) in glyphs.iter().enumerate() {
                if index > 0 {
                    let _ = write!(out, ",");
                }
                let _ = write!(out, "{{\"text\":");
                json::write_string(&mut out, &glyph.text);
                let _ = write!(
                    out,
                    ",\"x\":{},\"y\":{},\"advance\":{},\"size\":{}}}",
                    glyph.x, glyph.y, glyph.advance, glyph.size,
                );
            }
            let _ = write!(out, "]}}");
        }
        let _ = writeln!(out, "]}}");
    } else {
        let mut out = json::buffer_stdout();
        for (page, glyphs) in rows {
            let _ = writeln!(out, "page {page}:");
            for glyph in glyphs {
                let _ = writeln!(
                    out,
                    "{} {} {} {} {}",
                    glyph.x, glyph.y, glyph.advance, glyph.size, glyph.text
                );
            }
        }
    }
    Ok(())
}

/// `spans`: extracted text lines with their page-space bounds.
pub fn spans(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let indexes: Vec<usize> = match selection {
        Selection::All => (1..=count).collect(),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    display(run)
                )));
            }
            vec![page]
        }
    };
    let mut rows = Vec::with_capacity(indexes.len());
    for page_number in indexes {
        let page = document
            .page(page_number - 1)
            .map_err(|error| at(run, error))?;
        let spans = document.spans(&page).map_err(|error| at(run, error))?;
        rows.push((page_number, spans));
    }
    if run.json {
        let entries: Vec<String> = rows
            .iter()
            .map(|(page, spans)| {
                let items: Vec<String> = spans
                    .iter()
                    .map(|span| {
                        format!(
                            "{{\"text\":{},\"bounds\":{}}}",
                            json::string(&span.text),
                            json::numbers(Some([
                                span.bounds.x0,
                                span.bounds.y0,
                                span.bounds.x1,
                                span.bounds.y1,
                            ])),
                        )
                    })
                    .collect();
                format!("{{\"page\":{page},\"spans\":[{}]}}", items.join(","))
            })
            .collect();
        println!(
            "{{\"file\":{},\"pages\":[{}]}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for (page, spans) in rows {
            let _ = writeln!(out, "page {page}:");
            for span in spans {
                let _ = writeln!(
                    out,
                    "[{:.2} {:.2} {:.2} {:.2}] {}",
                    span.bounds.x0, span.bounds.y0, span.bounds.x1, span.bounds.y1, span.text
                );
            }
        }
    }
    Ok(())
}
/// `text`: extracted text for the selected pages.
pub fn text(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let indexes: Vec<usize> = match selection {
        Selection::All => (1..=count).collect(),
        Selection::Page(page) => vec![page],
    };
    let mut extracted = Vec::with_capacity(indexes.len());
    for index in indexes {
        if index > count {
            return Err(Failure::input(format!(
                "{}: page {index} does not exist (the document has {count})",
                display(run)
            )));
        }
        let page = document.page(index - 1).map_err(|error| at(run, error))?;
        let page_text = document
            .extract_text(&page)
            .map_err(|error| at(run, error))?;
        extracted.push((index, page_text));
    }
    if run.json {
        let entries: Vec<String> = extracted
            .iter()
            .map(|(index, page_text)| {
                format!("{{\"index\":{index},\"text\":{}}}", json::string(page_text))
            })
            .collect();
        println!(
            "{{\"file\":{},\"pages\":[{}]}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for (position, (_, page_text)) in extracted.iter().enumerate() {
            if position > 0 {
                let _ = writeln!(out);
            }
            let _ = write!(out, "{page_text}");
            if !page_text.ends_with('\n') {
                let _ = writeln!(out);
            }
        }
    }
    Ok(())
}

/// `check`: open, walk, decode and extract every page, and report what fails.
///
/// With `strict`, the structural checks of `docs/plans/validation.md` run
/// beside the functional one and every finding is reported with its clause;
/// findings exit 1, a page failure exits 2 as before. Without `strict` the
/// output is byte-identical to the functional mode alone, so adopting the mode
/// is opt-in.
pub fn check(run: &Run, strict: bool) -> Result<(), Failure> {
    let document = open(run)?;
    let pages = document.pages().map_err(|error| at(run, error))?;
    let mut failures: Vec<(usize, String)> = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        let number = index + 1;
        if let Err(error) = document.page_content(page) {
            failures.push((number, format!("content: {error}")));
            continue;
        }
        if let Err(error) = document.extract_text(page) {
            failures.push((number, format!("text: {error}")));
        }
    }
    let mut findings: Vec<(Option<&str>, validate::Finding)> = if strict {
        validate::validate(&document)
            .into_iter()
            .map(|finding| (None, finding))
            .collect()
    } else {
        Vec::new()
    };
    // Each repeated `--profile` contributes its own findings beside the
    // structural ones. Unknown names are usage errors, never silent no-ops.
    for profile in &run.profiles {
        for finding in validate_profiles::findings(&document, profile)? {
            findings.push((Some(profile.as_str()), finding));
        }
    }
    let multiple_profiles = run.profiles.len() > 1;
    let ok = failures.is_empty() && findings.is_empty();
    if run.json {
        let entries: Vec<String> = failures
            .iter()
            .map(|(page, error)| format!("{{\"page\":{page},\"error\":{}}}", json::string(error)))
            .collect();
        let findings_json: Vec<String> = findings
            .iter()
            .map(|(profile, finding)| {
                let profile_field = match (multiple_profiles, profile) {
                    (true, Some(profile)) => {
                        format!("\"profile\":{},", json::string(profile))
                    }
                    _ => String::new(),
                };
                format!(
                    "{{{profile_field}\"check\":{},\"clause\":{},\"detail\":{}}}",
                    json::string(finding.check),
                    json::string(finding.clause),
                    json::string(&finding.detail)
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"pages\":{},\"ok\":{ok},\"failures\":[{}],\"findings\":[{}]}}",
            json::string(&display(run)),
            pages.len(),
            entries.join(","),
            findings_json.join(",")
        );
    } else if !strict && run.profiles.is_empty() {
        // The functional mode's output, byte for byte as it was.
        if ok {
            println!("ok: {}: {} page(s) readable", display(run), pages.len());
        } else {
            for (page, error) in &failures {
                println!("page {page}: {error}");
            }
            println!(
                "failed: {}: {} of {} page(s) unreadable",
                display(run),
                failures.len(),
                pages.len()
            );
        }
    } else {
        if ok {
            println!(
                "ok: {}: {} page(s) readable, no structural findings",
                display(run),
                pages.len()
            );
        } else {
            for (page, error) in &failures {
                println!("page {page}: {error}");
            }
            for (profile, finding) in &findings {
                if multiple_profiles && let Some(profile) = profile {
                    println!(
                        "{profile}: {} ({}): {}",
                        finding.check, finding.clause, finding.detail
                    );
                } else {
                    println!("{} ({}): {}", finding.check, finding.clause, finding.detail);
                }
            }
            if !failures.is_empty() {
                println!(
                    "failed: {}: {} of {} page(s) unreadable",
                    display(run),
                    failures.len(),
                    pages.len()
                );
            }
            println!(
                "findings: {}: {} structural finding(s)",
                display(run),
                findings.len()
            );
        }
    }
    if ok {
        return Ok(());
    }
    if !failures.is_empty() {
        return Err(Failure::input(format!(
            "{}: {} page(s) failed",
            display(run),
            failures.len()
        )));
    }
    Err(Failure::findings(format!(
        "{}: {} structural finding(s)",
        display(run),
        findings.len()
    )))
}

/// `permissions`: decode the encrypted document's /P permission bits.
pub fn permissions(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let Some(value) = document.permissions() else {
        if run.json {
            println!(
                "{{\"file\":{},\"permissions\":null}}",
                json::string(&display(run))
            );
        } else {
            println!("unencrypted");
        }
        return Ok(());
    };
    let flags = [
        ("print", 4_i64, "print"),
        ("modify", 8, "modify"),
        ("copy", 16, "copy"),
        ("annotate", 32, "annotate"),
        ("fillForms", 256, "fill forms"),
        ("accessibility", 512, "accessibility"),
        ("assemble", 1024, "assemble"),
        ("highQualityPrint", 2048, "high-quality print"),
    ];
    if run.json {
        let entries: Vec<String> = flags
            .iter()
            .map(|(key, mask, _)| format!("\"{key}\":{}", value & mask != 0))
            .collect();
        println!(
            "{{\"file\":{},\"permissions\":{{{}}}}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        for (_, mask, label) in flags {
            println!("{label}: {}", yes_no(value & mask != 0));
        }
    }
    Ok(())
}

/// `remove-page`: delete one page and write the incremental update.
pub fn remove_page(run: &Run, page: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = pdf2::MutableDocument::new(open(run)?);
    edit.remove_page(page - 1).map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    println!("wrote {}: removed page {page}", path_text(out));
    Ok(())
}

/// `page-rotation`: each selected page's effective `/Rotate` in degrees.
pub fn page_rotation(run: &Run, selection: Selection) -> Result<(), Failure> {
    let document = open(run)?;
    let count = document.page_count().map_err(|error| at(run, error))?;
    let indexes: Vec<usize> = match selection {
        Selection::All => (1..=count).collect(),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    display(run)
                )));
            }
            vec![page]
        }
    };
    if run.json {
        let entries: Vec<String> = indexes
            .iter()
            .map(|page| {
                let rotation = document
                    .page(page - 1)
                    .map_err(|error| at(run, error))
                    .map(|p| p.rotate);
                match rotation {
                    Ok(rotation) => Ok(format!("{{\"page\":{page},\"rotation\":{rotation}}}")),
                    Err(error) => Err(error),
                }
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        println!(
            "{{\"file\":{},\"pages\":[{}]}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for page in indexes {
            let rotation = document
                .page(page - 1)
                .map_err(|error| at(run, error))?
                .rotate;
            let _ = writeln!(out, "page {page}: {rotation}");
        }
    }
    Ok(())
}
/// `page-at`: pages whose media box contains a point.
pub fn page_at(run: &Run, x: f64, y: f64) -> Result<(), Failure> {
    let document = open(run)?;
    let pages = document.pages().map_err(|error| at(run, error))?;
    let matches: Vec<usize> = pages
        .iter()
        .enumerate()
        .filter(|(_, page)| page.contains(x, y))
        .map(|(index, _)| index + 1)
        .collect();
    if run.json {
        let list: Vec<String> = matches.iter().map(usize::to_string).collect();
        println!(
            "{{\"file\":{},\"x\":{x},\"y\":{y},\"pages\":[{}]}}",
            json::string(&display(run)),
            list.join(","),
        );
    } else if matches.is_empty() {
        println!("none");
    } else {
        let list: Vec<String> = matches.iter().map(usize::to_string).collect();
        println!("pages: {}", list.join(" "));
    }
    Ok(())
}

/// `stream-offset`: file offset of a stream object's payload.
pub fn stream_offset(run: &Run, number: u32) -> Result<(), Failure> {
    let document = open(run)?;
    document
        .get_object(pdf2::ObjectId::new(number, 0))
        .map_err(|error| at(run, error))?;
    let offset = document.stream_payload_offset(number);
    if run.json {
        let value = offset.map_or_else(|| "null".to_owned(), |offset| offset.to_string());
        println!(
            "{{\"file\":{},\"object\":{number},\"offset\":{value}}}",
            json::string(&display(run)),
        );
    } else if let Some(offset) = offset {
        println!("offset: {offset}");
    } else {
        println!("offset: none");
    }
    Ok(())
}

/// `xref-summary`: counts of cross-reference entries by kind.
pub fn xref_summary(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let (mut free, mut in_use, mut compressed) = (0_u64, 0_u64, 0_u64);
    for entry in document.xref().values() {
        match entry {
            XrefEntry::Free { .. } => free += 1,
            XrefEntry::InUse { .. } => in_use += 1,
            XrefEntry::Compressed { .. } => compressed += 1,
        }
    }
    let total = free + in_use + compressed;
    if run.json {
        println!(
            "{{\"file\":{},\"xref\":{{\"total\":{total},\"free\":{free},\"inUse\":{in_use},\"compressed\":{compressed}}}}}",
            json::string(&display(run)),
        );
    } else {
        println!("entries: {total}");
        println!("free: {free}");
        println!("in-use: {in_use}");
        println!("compressed: {compressed}");
    }
    Ok(())
}

/// `contains-object`: whether an object number exists in the xref.
pub fn contains_object(run: &Run, number: u32) -> Result<(), Failure> {
    let document = open(run)?;
    let exists = document.contains_object(number);
    if run.json {
        println!(
            "{{\"file\":{},\"object\":{number},\"exists\":{exists}}}",
            json::string(&display(run)),
        );
    } else {
        println!("{}", yes_no(exists));
    }
    Ok(())
}

/// `limits`: active reader limits and recovery state.
pub fn limits(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let decoded = document.decoded_limit();
    let objects = document.object_limit();
    let pages = document.page_limit();
    let repaired = document.repaired();
    if run.json {
        println!(
            "{{\"file\":{},\"limits\":{{\"decoded\":{decoded},\"objects\":{objects},\"pages\":{pages},\"repaired\":{repaired}}}}}",
            json::string(&display(run)),
        );
    } else {
        println!("decoded limit: {decoded}");
        println!("object limit: {objects}");
        println!("page limit: {pages}");
        println!("repaired: {}", yes_no(repaired));
    }
    Ok(())
}

/// `document-id`: the trailer `/ID` permanent and changing bytes as hex.
pub fn document_id(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    if run.json {
        let value = match document.identifier() {
            Some(id) => format!(
                "{{\"permanent\":{},\"changing\":{}}}",
                json::string(&hex(&id.permanent)),
                json::string(&hex(&id.changing)),
            ),
            None => "null".to_owned(),
        };
        println!(
            "{{\"file\":{},\"documentId\":{value}}}",
            json::string(&display(run))
        );
    } else if let Some(id) = document.identifier() {
        println!("permanent: {}", hex(&id.permanent));
        println!("changing: {}", hex(&id.changing));
    } else {
        println!("none");
    }
    Ok(())
}

/// `rotate`: set one page's `/Rotate` and write the incremental update.
pub fn rotate(run: &Run, page: usize, degrees: i64, out: &Path) -> Result<(), Failure> {
    let mut edit = pdf2::MutableDocument::new(open(run)?);
    edit.set_page_rotation(page - 1, degrees)
        .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    println!(
        "wrote {}: page {page} rotated to {degrees} degrees",
        path_text(out)
    );
    Ok(())
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub(crate) fn at(run: &Run, error: impl std::fmt::Display) -> Failure {
    Failure::input(format!("{}: {error}", display(run)))
}

pub(crate) fn display(run: &Run) -> String {
    path_text(&run.file)
}

pub(crate) fn path_text(path: &Path) -> String {
    path.display().to_string()
}

pub(crate) fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn object_text(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

fn object_text_or_dash(id: Option<ObjectId>) -> String {
    id.map_or_else(|| "-".to_owned(), object_text)
}

fn rect_array(rect: Rect) -> [f64; 4] {
    [rect.x0, rect.y0, rect.x1, rect.y1]
}

fn box_text(rect: Option<Rect>) -> String {
    match rect {
        Some(rect) => format!(
            "{} {} {} {}",
            number_text(rect.x0),
            number_text(rect.y0),
            number_text(rect.x1),
            number_text(rect.y1)
        ),
        None => "none".to_owned(),
    }
}

fn number_text(value: f64) -> String {
    if value.fract() == 0.0 && value.is_finite() {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

/// `set-field-flag`: set or clear one field `/Ff` bit and write the incremental update.
pub fn set_field_flag(
    run: &Run,
    field: &str,
    flag: &str,
    on: bool,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = pdf2::MutableDocument::new(open(run)?);
    match flag {
        "read-only" => edit.set_field_read_only(field, on),
        "required" => edit.set_field_required(field, on),
        "no-export" => edit.set_field_no_export(field, on),
        "multiline" => edit.set_field_multiline(field, on),
        "comb" => edit.set_field_comb(field, on),
        "file-select" => edit.set_field_file_select(field, on),
        "do-not-spell-check" => edit.set_field_do_not_spell_check(field, on),
        "do-not-scroll" => edit.set_field_do_not_scroll(field, on),
        _ => return Err(Failure::usage(format!("unknown field flag `{flag}`"))),
    }
    .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    println!(
        "wrote {}: field `{field}` flag `{flag}` {}",
        path_text(out),
        if on { "set" } else { "cleared" }
    );
    Ok(())
}

/// `structure`: whether the document is tagged and its structure tree.
pub fn structure(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let tagged = document.is_tagged().map_err(|error| at(run, error))?;
    let tree = document.structure_tree().map_err(|error| at(run, error))?;
    if run.json {
        let tree_json = tree
            .as_ref()
            .map_or_else(|| "null".to_owned(), struct_node_json);
        println!(
            "{{\"file\":{},\"tagged\":{tagged},\"structure\":{tree_json}}}",
            json::string(&display(run)),
        );
    } else {
        println!("tagged: {}", yes_no(tagged));
        if let Some(root) = &tree {
            struct_lines(root, 0, &mut json::buffer_stdout());
        }
    }
    Ok(())
}

fn struct_node_json(node: &pdf2::StructNode) -> String {
    let id = match node.id {
        Some(id) => json::string(&object_text(id)),
        None => "null".to_owned(),
    };
    let children: Vec<String> = node
        .children
        .iter()
        .map(|child| match child {
            pdf2::StructChild::Element(element) => {
                format!("{{\"element\":{}}}", struct_node_json(element))
            }
            pdf2::StructChild::Content(index) => format!("{{\"content\":{index}}}"),
            pdf2::StructChild::Marked(name) => {
                format!("{{\"marked\":{}}}", json::string(name))
            }
        })
        .collect();
    format!(
        "{{\"id\":{id},\"kind\":{},\"actualText\":{},\"altText\":{},\"language\":{},\"children\":[{}]}}",
        option_json(node.kind.as_deref()),
        option_json(node.actual_text.as_deref()),
        option_json(node.alt_text.as_deref()),
        option_json(node.language.as_deref()),
        children.join(","),
    )
}

fn struct_lines(node: &pdf2::StructNode, depth: usize, out: &mut impl std::io::Write) {
    let kind = node.kind.as_deref().unwrap_or("marker");
    let mut details = Vec::new();
    if let Some(text) = &node.actual_text {
        details.push(format!("actual: {text}"));
    }
    if let Some(text) = &node.alt_text {
        details.push(format!("alt: {text}"));
    }
    if let Some(language) = &node.language {
        details.push(format!("lang: {language}"));
    }
    let suffix = if details.is_empty() {
        String::new()
    } else {
        format!(" ({})", details.join(", "))
    };
    let _ = writeln!(out, "{}{kind}{suffix}", "  ".repeat(depth));
    for child in &node.children {
        match child {
            pdf2::StructChild::Element(element) => struct_lines(element, depth + 1, out),
            pdf2::StructChild::Content(index) => {
                let _ = writeln!(out, "{}content {index}", "  ".repeat(depth + 1));
            }
            pdf2::StructChild::Marked(name) => {
                let _ = writeln!(out, "{}marked {name}", "  ".repeat(depth + 1));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{box_text, number_text, object_text_or_dash};
    use pdf2::{ObjectId, Rect};

    #[test]
    fn whole_numbers_print_without_a_decimal_point() {
        assert_eq!(number_text(612.0), "612");
        assert_eq!(number_text(0.5), "0.5");
    }

    #[test]
    fn boxes_render_as_four_numbers_or_none() {
        assert_eq!(
            box_text(Some(Rect::new(0.0, 0.0, 612.0, 792.0))),
            "0 0 612 792"
        );
        assert_eq!(box_text(None), "none");
    }

    #[test]
    fn a_direct_page_has_no_object_id() {
        assert_eq!(object_text_or_dash(None), "-");
        assert_eq!(object_text_or_dash(Some(ObjectId::new(5, 0))), "5 0");
    }
}
