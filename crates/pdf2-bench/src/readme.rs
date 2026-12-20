//! Update the README's render-time history block from the committed history.

use std::path::Path;

use crate::report::{Entry, load_history};

const START: &str = "<!-- render-history:start -->";
const END: &str = "<!-- render-history:end -->";

pub fn update(readme: &Path, history: &Path) -> Result<(), String> {
    let entries = load_history(history)?;
    let Some(latest) = entries.last() else {
        return Err(format!("{} has no render-time entries", history.display()));
    };
    let block = render(latest, &entries);
    let text = std::fs::read_to_string(readme)
        .map_err(|error| format!("{}: {error}", readme.display()))?;
    let start = text
        .find(START)
        .ok_or_else(|| format!("{}: missing {START}", readme.display()))?;
    let end = text[start..]
        .find(END)
        .map(|offset| start + offset)
        .ok_or_else(|| format!("{}: missing {END}", readme.display()))?;
    let updated = format!("{}{}{}", &text[..start], block, &text[end..]);
    if updated != text {
        std::fs::write(readme, updated)
            .map_err(|error| format!("{}: {error}", readme.display()))?;
    }
    Ok(())
}

fn render(latest: &Entry, entries: &[Entry]) -> String {
    let mut out = String::from(START);
    out.push_str("\n\n");
    out.push_str(&format!(
        "**Latest corpus render wall time: {:.1} ms** across {} pages ({} · {} · {}).\n\n",
        latest.total_render_ms,
        latest.total_pages,
        label(latest),
        latest.date,
        latest.platform,
    ));
    if let Some(host) = &latest.host {
        out.push_str(&format!("_Measured on: {host}._\n\n"));
    }
    out.push_str(
        "| Release / commit | Date | Platform | Host | Pages | Render time (ms) |\n| --- | --- | --- | --- | ---: | ---: |\n",
    );
    for entry in entries.iter().rev().take(20) {
        let host = entry.host.as_deref().unwrap_or("-");
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {:.1} |\n",
            label(entry),
            entry.date,
            entry.platform,
            host,
            entry.total_pages,
            entry.total_render_ms
        ));
    }
    let same: Vec<&Entry> = entries
        .iter()
        .filter(|entry| entry.platform == latest.platform && entry.host == latest.host)
        .collect();
    let series: Vec<&Entry> = if same.is_empty() {
        entries.iter().collect()
    } else {
        same
    };
    let labels: Vec<String> = series.iter().map(|entry| label(entry)).collect();
    let values: Vec<String> = series
        .iter()
        .map(|entry| format!("{:.1}", entry.total_render_ms))
        .collect();
    let maximum = series
        .iter()
        .map(|entry| entry.total_render_ms)
        .fold(0.0_f64, f64::max);
    out.push_str("\n```mermaid\n%%{init: {\"theme\":\"base\",\"xyChart\":{\"showDataLabel\":true},\"themeVariables\":{\"xyChart\":{\"plotColorPalette\":\"#1e40af\",\"dataLabelColor\":\"#111827\"}}}}%%\nxychart-beta\n");
    out.push_str("    title \"Corpus total render wall time (ms)\"\n");
    out.push_str(&format!("    x-axis [{}]\n", labels.join(", ")));
    out.push_str(&format!(
        "    y-axis \"Render time (ms)\" 0 --> {}\n",
        nice_max(maximum)
    ));
    out.push_str(&format!("    line [{}]\n```\n\n", values.join(", ")));
    out.push_str("Full counter-aware history: [`docs/render-time-history.json`](docs/render-time-history.json) · report: [`docs/render-time-report.md`](docs/render-time-report.md) · graph: [`docs/render-time.svg`](docs/render-time.svg)\n\n");
    out
}

fn label(entry: &Entry) -> String {
    let text = entry.commit.trim();
    if text.starts_with(|c: char| c.is_ascii_digit()) && text.contains('.') {
        text.to_owned()
    } else if text.is_empty() || text == "local" {
        entry.date.clone()
    } else {
        text.chars().take(7).collect()
    }
}

fn nice_max(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 1.0;
    }
    let magnitude = 10.0_f64.powf(value.log10().floor());
    let scaled = value / magnitude;
    let step = if scaled <= 1.0 {
        1.0
    } else if scaled <= 2.0 {
        2.0
    } else if scaled <= 5.0 {
        5.0
    } else {
        10.0
    };
    step * magnitude
}

#[cfg(test)]
mod tests {
    use super::{END, START, update};

    #[test]
    fn replaces_only_the_marked_block() {
        let directory =
            std::env::temp_dir().join(format!("pdf2-readme-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("temp dir");
        let history = directory.join("history.json");
        std::fs::write(
            &history,
            r#"{"entries":[{"date":"2026-12-19","commit":"1.48.0","platform":"macos-aarch64","host":"test host","total_render_ms":12.5,"total_pages":3,"groups":[]}]}"#,
        )
        .expect("history");
        let readme = directory.join("README.md");
        std::fs::write(&readme, format!("before\n{START}\nold\n{END}\nafter\n")).expect("readme");
        update(&readme, &history).expect("update");
        let text = std::fs::read_to_string(&readme).expect("readme");
        assert!(text.contains("**Latest corpus render wall time: 12.5 ms**"));
        assert!(text.contains("| 1.48.0 | 2026-12-19 |"));
        assert!(text.matches(START).count() == 1);
        assert!(text.matches(END).count() == 1);
        assert!(text.starts_with("before\n"));
        assert!(text.ends_with("\nafter\n"));
        let _ = std::fs::remove_dir_all(&directory);
    }
}
