//! Schema, property, value-type and field description rules.

use pdf2::xmp_xml::Element;

use super::rdf::shown;
use super::{FIELD, PROPERTY, SCHEMA, Scalar, TYPE, Validator};

impl Validator<'_> {
    pub(super) fn schema(&mut self, description: &Element<'_>) {
        let base = if self.part == b"1" { 3 } else { 2 };
        self.check_undefined(
            description,
            SCHEMA,
            &["schema", "namespaceURI", "prefix", "property", "valueType"],
        );
        let entries = self.field(description, SCHEMA, "pdfaSchema", "schema", true, base);
        self.scalar(entries, "schema", Scalar::Text, false, base);
        let entries = self.field(
            description,
            SCHEMA,
            "pdfaSchema",
            "namespaceURI",
            true,
            base + 1,
        );
        self.scalar(entries, "namespaceURI", Scalar::Uri, true, base + 1);
        let entries = self.field(description, SCHEMA, "pdfaSchema", "prefix", true, base + 2);
        self.scalar(entries, "prefix", Scalar::Prefix, true, base + 2);
        let entries = self.field(
            description,
            SCHEMA,
            "pdfaSchema",
            "property",
            true,
            base + 3,
        );
        self.sequence(entries, "property", base + 3, |validator, item| {
            validator.property(item);
        });
        let entries = self.field(
            description,
            SCHEMA,
            "pdfaSchema",
            "valueType",
            false,
            base + 4,
        );
        self.sequence(entries, "valueType", base + 4, |validator, item| {
            validator.value_type(item);
        });
    }

    pub(super) fn property(&mut self, description: &Element<'_>) {
        let base = if self.part == b"1" { 8 } else { 7 };
        self.check_undefined(
            description,
            PROPERTY,
            &["name", "valueType", "category", "description"],
        );
        let entries = self.field(description, PROPERTY, "pdfaProperty", "name", true, base);
        self.scalar(entries, "name", Scalar::Text, true, base);
        let entries = self.field(
            description,
            PROPERTY,
            "pdfaProperty",
            "valueType",
            true,
            base + 1,
        );
        let value = self.scalar(entries, "valueType", Scalar::Text, true, base + 1);
        if value
            .as_deref()
            .is_some_and(|value| !self.defined_type(value))
        {
            self.push(
                base + 1,
                format!(
                    "metadata stream object {} has undefined property valueType {:?}",
                    self.number,
                    shown(value.as_deref().unwrap_or_default())
                ),
            );
        }
        let entries = self.field(
            description,
            PROPERTY,
            "pdfaProperty",
            "category",
            true,
            base + 2,
        );
        let category = self.scalar(entries, "category", Scalar::Text, true, base + 2);
        if category
            .as_deref()
            .is_some_and(|value| !matches!(value, "internal" | "external"))
        {
            self.push(
                base + 2,
                format!(
                    "metadata stream object {} has property category {:?}; expected internal or external",
                    self.number,
                    shown(category.as_deref().unwrap_or_default())
                ),
            );
        }
        let entries = self.field(
            description,
            PROPERTY,
            "pdfaProperty",
            "description",
            true,
            base + 3,
        );
        self.scalar(entries, "description", Scalar::Text, false, base + 3);
    }

    pub(super) fn value_type(&mut self, description: &Element<'_>) {
        let base = if self.part == b"1" { 12 } else { 11 };
        self.check_undefined(
            description,
            TYPE,
            &["type", "namespaceURI", "prefix", "description", "field"],
        );
        let entries = self.field(description, TYPE, "pdfaType", "type", true, base);
        self.scalar(entries, "type", Scalar::Text, true, base);
        let entries = self.field(
            description,
            TYPE,
            "pdfaType",
            "namespaceURI",
            true,
            base + 1,
        );
        self.scalar(entries, "namespaceURI", Scalar::Uri, true, base + 1);
        let entries = self.field(description, TYPE, "pdfaType", "prefix", true, base + 2);
        self.scalar(entries, "prefix", Scalar::Prefix, true, base + 2);
        let entries = self.field(description, TYPE, "pdfaType", "description", true, base + 3);
        self.scalar(entries, "description", Scalar::Text, false, base + 3);
        let entries = self.field(description, TYPE, "pdfaType", "field", false, base + 4);
        self.sequence(entries, "field", base + 4, |validator, item| {
            validator.field_description(item);
        });
    }

    pub(super) fn field_description(&mut self, description: &Element<'_>) {
        let base = if self.part == b"1" { 17 } else { 16 };
        self.check_undefined(description, FIELD, &["name", "valueType", "description"]);
        let entries = self.field(description, FIELD, "pdfaField", "name", true, base);
        self.scalar(entries, "name", Scalar::Text, true, base);
        let entries = self.field(description, FIELD, "pdfaField", "valueType", true, base + 1);
        let value = self.scalar(entries, "valueType", Scalar::Text, true, base + 1);
        if value
            .as_deref()
            .is_some_and(|value| !self.defined_type(value))
        {
            self.push(
                base + 1,
                format!(
                    "metadata stream object {} has undefined field valueType {:?}",
                    self.number,
                    shown(value.as_deref().unwrap_or_default())
                ),
            );
        }
        let entries = self.field(
            description,
            FIELD,
            "pdfaField",
            "description",
            true,
            base + 2,
        );
        self.scalar(entries, "description", Scalar::Text, false, base + 2);
    }
}
