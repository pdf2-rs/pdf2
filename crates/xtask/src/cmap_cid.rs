//! Generated Unicode-CMap coverage and its inverse CID → Unicode table.

use std::path::Path;

/// Write the existing code-coverage table and a second table keyed by CID.
/// Both come from the same Adobe `begincidrange`/`begincidchar` data.
pub fn write_unicode_coverage(
    directory: &Path,
    unicode_name: &str,
    out_path: &str,
) -> Result<(), String> {
    let unicode = std::fs::read(directory.join(unicode_name))
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    let back = super::parse_cid_cmap(&unicode);
    if back.is_empty() {
        return Err(format!("{unicode_name} CMap parsed to no ranges"));
    }
    let out = super::build_p2vr_table(&back, &[2, 2])?;
    let path = Path::new(out_path);
    std::fs::write(path, &out).map_err(|error| format!("{}: {error}", path.display()))?;
    println!("{}: {} bytes", path.display(), out.len());

    let cid_to_unicode = super::build_cid_to_unicode(&back);
    let pairs: Vec<(u16, u16)> = cid_to_unicode
        .into_iter()
        .filter_map(|(cid, unicode)| Some((u16::try_from(cid).ok()?, u16::try_from(unicode).ok()?)))
        .collect();
    if pairs.is_empty() {
        return Err(format!("{unicode_name} CMap has no BMP CID mappings"));
    }
    let out = super::build_p2cv_table(&pairs, &[2, 2])?;
    let cid_path = format!(
        "{}_cid.bin",
        out_path.strip_suffix(".bin").unwrap_or(out_path)
    );
    std::fs::write(&cid_path, &out).map_err(|error| format!("{cid_path}: {error}"))?;
    println!("{cid_path}: {} mappings, {} bytes", pairs.len(), out.len());
    Ok(())
}
