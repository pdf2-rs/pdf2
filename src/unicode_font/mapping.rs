//! Source-text assignment for shaped GID clusters.
//!
//! A HarfRust cluster can contain several glyphs. Mapping every one of them to
//! the whole cluster duplicates text in readers that do not honor ActualText.
//! This module assigns the source in logical order instead: Arabic visual
//! clusters are reversed, while Devanagari clusters already run left to right.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::run::{OpenTypeRun, OpenTypeScript};
use super::shape::is_zero_width;

/// Return one destination for every emitted glyph, including empty destinations
/// for dots and other components that have no independent source character.
pub(crate) fn mappings(run: &OpenTypeRun) -> Vec<(u16, String)> {
    let mut groups: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (index, glyph) in run.glyphs.iter().enumerate() {
        groups.entry(glyph.cluster).or_default().push(index);
    }
    let mut values: Vec<String> = (0..run.glyphs.len()).map(|_| String::new()).collect();
    for indices in groups.values() {
        assign_cluster(run, indices, &mut values);
    }
    run.glyphs
        .iter()
        .zip(values)
        .map(|(glyph, source)| (glyph.gid, source))
        .collect()
}

fn assign_cluster(run: &OpenTypeRun, indices: &[usize], values: &mut [String]) {
    let Some(&first) = indices.first() else {
        return;
    };
    let source = run.source(first);
    if indices.len() == 1 {
        values[first] = if source.is_empty() {
            String::from("\u{FFFD}")
        } else {
            String::from(source)
        };
        return;
    }

    let mut logical: Vec<usize> = indices.to_vec();
    if run.script == OpenTypeScript::Arabic {
        logical.reverse();
    }
    let characters: Vec<char> = source.chars().collect();
    let mut character_index = 0;
    for (position, &glyph_index) in logical.iter().enumerate() {
        let glyph = &run.glyphs[glyph_index];
        if character_index >= characters.len() {
            break;
        }
        if glyph.advance == 0 {
            // A zero-advance dot has no source character of its own. A real
            // combining mark consumes the next zero-width source character.
            if is_zero_width(characters[character_index]) {
                values[glyph_index].push(characters[character_index]);
                character_index += 1;
            }
            continue;
        }

        // An advancing glyph owns one source character. If the next glyph is
        // also advancing, following viramas/marks belong to this glyph too;
        // otherwise they are left for the zero-advance glyph that follows.
        values[glyph_index].push(characters[character_index]);
        character_index += 1;
        let next_is_advancing = logical
            .get(position + 1)
            .is_some_and(|&next| run.glyphs[next].advance != 0);
        if next_is_advancing {
            while character_index < characters.len() && is_zero_width(characters[character_index]) {
                values[glyph_index].push(characters[character_index]);
                character_index += 1;
            }
        }
    }
    if character_index < characters.len()
        && let Some(&last) = logical.last()
    {
        for &character in &characters[character_index..] {
            values[last].push(character);
        }
    }
    for &index in indices {
        if values[index].is_empty() {
            // A dot-only component still needs a real CMap destination:
            // MuPDF turns an empty bfchar value into U+FFFD. Its marked
            // content is suppressed by the writer when ActualText is present.
            values[index] = String::from(source);
        }
    }
    if source.is_empty() {
        values[first] = String::from("\u{FFFD}");
    }
}

#[cfg(test)]
mod tests {
    use super::mappings;
    use crate::unicode_font::run::{OpenTypeScript, shape_open_type};

    #[test]
    fn every_gid_has_a_nonempty_destination() {
        let arabic = shape_open_type("بت", OpenTypeScript::Arabic);
        let arabic_mappings = mappings(&arabic);
        assert_eq!(arabic_mappings.len(), arabic.glyphs.len());
        assert!(arabic_mappings.iter().all(|(_, source)| !source.is_empty()));
        assert!(arabic_mappings.iter().any(|(_, source)| source == "ب"));
        assert!(arabic_mappings.iter().any(|(_, source)| source == "ت"));
        assert!(
            arabic
                .glyphs
                .windows(2)
                .all(|pair| pair[0].cluster >= pair[1].cluster)
        );

        let devanagari = shape_open_type("नमस्ते", OpenTypeScript::Devanagari);
        let devanagari_mappings = mappings(&devanagari);
        assert_eq!(devanagari_mappings.len(), devanagari.glyphs.len());
        assert!(
            devanagari_mappings
                .iter()
                .all(|(_, source)| !source.is_empty())
        );
        assert_eq!(
            devanagari_mappings
                .iter()
                .map(|(_, source)| source.as_str())
                .collect::<String>(),
            "नमस्ते"
        );
    }
}
