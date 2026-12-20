//! Corpus render-time report: current total, per-group breakdown, history and
//! a standalone SVG graph for the scheduled CI job.

use std::collections::BTreeMap;
use std::path::Path;

use crate::json::{self, Json};
use crate::metrics::Metrics;

pub const HISTORY_FILE: &str = "render-time-history.json";
pub const CURRENT_FILE: &str = "render-time-current.json";
pub const REPORT_FILE: &str = "render-time-report.md";
pub const GRAPH_FILE: &str = "render-time.svg";

const MAX_HISTORY: usize = 520;

/// One dated measurement kept in the report history.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// UTC date, `YYYY-MM-DD`.
    pub date: String,
    /// Commit marker, or `local`.
    pub commit: String,
    /// `os-arch` of the run.
    pub platform: String,
    /// Optional runner host description from `PDF2_BENCH_HOST`.
    pub host: Option<String>,
    /// Sum of all group render medians.
    pub total_render_ms: f64,
    /// Sum of all rendered pages.
    pub total_pages: u64,
    /// Per-group measurements in name order.
    pub groups: Vec<Group>,
}

/// Render time and page count for one group.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// Group name.
    pub name: String,
    /// Pages rendered in one pass.
    pub pages: u64,
    /// Median render time for one pass.
    pub render_ms: f64,
}

/// Update the report directory with the current run.
pub fn update(directory: &Path, metrics: &Metrics, date: &str, commit: &str) -> Result<(), String> {
    std::fs::create_dir_all(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    let history_path = directory.join(HISTORY_FILE);
    let mut entries = load_history(&history_path)?;
    let groups: Vec<Group> = metrics
        .renders
        .iter()
        .map(|(name, render)| Group {
            name: name.clone(),
            pages: render.pages,
            render_ms: render.render_ms,
        })
        .collect();
    let entry = Entry {
        date: date.to_owned(),
        commit: commit.to_owned(),
        platform: metrics.platform.clone(),
        host: host(),
        total_render_ms: groups.iter().map(|group| group.render_ms).sum(),
        total_pages: groups.iter().map(|group| group.pages).sum(),
        groups,
    };
    entries.retain(|existing| {
        !(existing.date == entry.date
            && existing.commit == entry.commit
            && existing.platform == entry.platform
            && existing.host == entry.host)
    });
    entries.push(entry.clone());
    entries.sort_by(|left, right| left.date.cmp(&right.date));
    if entries.len() > MAX_HISTORY {
        entries.drain(..entries.len() - MAX_HISTORY);
    }
    write_history(&history_path, &entries)?;
    write_text(&directory.join(CURRENT_FILE), &entry_json(&entry))?;
    write_text(&directory.join(REPORT_FILE), &markdown(&entry, &entries))?;
    write_text(&directory.join(GRAPH_FILE), &svg(&entry, &entries))?;
    Ok(())
}

fn host() -> Option<String> {
    std::env::var("PDF2_BENCH_HOST")
        .ok()
        .map(|host| host.trim().to_owned())
        .filter(|host| !host.is_empty())
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

pub(crate) fn load_history(path: &Path) -> Result<Vec<Entry>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let document = json::parse(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let entries = document
        .get("entries")
        .and_then(Json::as_array)
        .ok_or_else(|| format!("{}: no `entries` array", path.display()))?;
    entries
        .iter()
        .map(entry_from_json)
        .collect::<Result<Vec<_>, String>>()
}

fn entry_from_json(value: &Json) -> Result<Entry, String> {
    let Json::Object(entries) = value else {
        return Err("render-time history entry is not an object".to_owned());
    };
    let mut strings: BTreeMap<&str, String> = BTreeMap::new();
    let mut numbers: BTreeMap<&str, f64> = BTreeMap::new();
    let mut groups = Vec::new();
    for (key, value) in entries {
        match key.as_str() {
            "date" | "commit" | "platform" | "host" => {
                if let Some(text) = value.as_str() {
                    strings.insert(key.as_str(), text.to_owned());
                }
            }
            "total_render_ms" | "total_pages" => {
                if let Some(number) = value.as_f64() {
                    numbers.insert(key.as_str(), number);
                }
            }
            "groups" => {
                let Some(items) = value.as_array() else {
                    return Err("render-time groups is not an array".to_owned());
                };
                for item in items {
                    groups.push(group_from_json(item)?);
                }
            }
            _ => {}
        }
    }
    Ok(Entry {
        date: strings.remove("date").ok_or("entry without date")?,
        commit: strings.remove("commit").ok_or("entry without commit")?,
        platform: strings.remove("platform").ok_or("entry without platform")?,
        host: strings.remove("host"),
        total_render_ms: numbers
            .get("total_render_ms")
            .copied()
            .ok_or("entry without total_render_ms")?,
        total_pages: numbers
            .get("total_pages")
            .copied()
            .ok_or("entry without total_pages")? as u64,
        groups,
    })
}

fn group_from_json(value: &Json) -> Result<Group, String> {
    let name = value
        .get("name")
        .and_then(Json::as_str)
        .ok_or("group without name")?
        .to_owned();
    let pages = value
        .get("pages")
        .and_then(Json::as_f64)
        .ok_or("group without pages")? as u64;
    let render_ms = value
        .get("render_ms")
        .and_then(Json::as_f64)
        .ok_or("group without render_ms")?;
    Ok(Group {
        name,
        pages,
        render_ms,
    })
}

fn write_history(path: &Path, entries: &[Entry]) -> Result<(), String> {
    let mut out = String::from("{\n  \"entries\": [\n");
    let rendered: Vec<String> = entries.iter().map(entry_json).collect();
    out.push_str(&rendered.join(",\n"));
    out.push_str("\n  ]\n}\n");
    write_text(path, &out)
}

fn entry_json(entry: &Entry) -> String {
    let mut out = String::from("    {\n");
    out.push_str(&format!("      \"date\": {},\n", json::string(&entry.date)));
    out.push_str(&format!(
        "      \"commit\": {},\n",
        json::string(&entry.commit)
    ));
    out.push_str(&format!(
        "      \"platform\": {},\n",
        json::string(&entry.platform)
    ));
    if let Some(host) = &entry.host {
        out.push_str(&format!("      \"host\": {},\n", json::string(host)));
    }
    out.push_str(&format!(
        "      \"total_render_ms\": {},\n",
        json::number(entry.total_render_ms)
    ));
    out.push_str(&format!("      \"total_pages\": {},\n", entry.total_pages));
    let groups: Vec<String> = entry
        .groups
        .iter()
        .map(|group| {
            format!(
                "        {{\"name\": {}, \"pages\": {}, \"render_ms\": {}}}",
                json::string(&group.name),
                group.pages,
                json::number(group.render_ms)
            )
        })
        .collect();
    out.push_str(&format!(
        "      \"groups\": [\n{}\n      ]\n",
        groups.join(",\n")
    ));
    out.push_str("    }");
    out
}

fn series<'a>(entry: &Entry, entries: &'a [Entry]) -> Vec<&'a Entry> {
    let same: Vec<&Entry> = entries
        .iter()
        .filter(|candidate| candidate.platform == entry.platform && candidate.host == entry.host)
        .collect();
    if same.is_empty() {
        entries.iter().collect()
    } else {
        same
    }
}

fn markdown(entry: &Entry, entries: &[Entry]) -> String {
    let mut out = String::new();
    out.push_str("# Corpus render time\n\n");
    out.push_str(&format!(
        "**Total render time: {:.1} ms** across {} pages.\n",
        entry.total_render_ms, entry.total_pages
    ));
    out.push_str(&format!(
        "_{} · {} · commit {}_\n\n",
        entry.date, entry.platform, entry.commit
    ));
    if let Some(host) = &entry.host {
        out.push_str(&format!("_Host: {host}_\n\n"));
    }
    out.push_str("| Group | Pages | Render time (ms) |\n| --- | ---: | ---: |\n");
    for group in &entry.groups {
        out.push_str(&format!(
            "| {} | {} | {:.1} |\n",
            group.name, group.pages, group.render_ms
        ));
    }
    out.push_str(&format!(
        "| **Total** | **{}** | **{:.1}** |\n\n",
        entry.total_pages, entry.total_render_ms
    ));
    let history = series(entry, entries);
    out.push_str("## History\n\n```mermaid\n%%{init: {\"theme\":\"base\",\"xyChart\":{\"showDataLabel\":true},\"themeVariables\":{\"xyChart\":{\"plotColorPalette\":\"#1e40af\",\"dataLabelColor\":\"#111827\"}}}}%%\nxychart-beta\n");
    out.push_str("    title \"Corpus total render time (ms)\"\n");
    let dates: Vec<&str> = history.iter().map(|item| item.date.as_str()).collect();
    out.push_str(&format!("    x-axis [{}]\n", dates.join(", ")));
    let maximum = history
        .iter()
        .map(|item| item.total_render_ms)
        .fold(0.0_f64, f64::max);
    out.push_str(&format!(
        "    y-axis \"Render time (ms)\" 0 --> {}\n",
        nice_max(maximum)
    ));
    let values: Vec<String> = history
        .iter()
        .map(|item| format!("{:.1}", item.total_render_ms))
        .collect();
    out.push_str(&format!("    line [{}]\n```\n\n", values.join(", ")));
    out.push_str("## By group\n\n```mermaid\n%%{init: {\"theme\":\"base\",\"xyChart\":{\"showDataLabel\":true},\"themeVariables\":{\"xyChart\":{\"plotColorPalette\":\"#1e40af, #0369a1, #0f766e, #b45309, #6d28d9, #be123c, #4d7c0f, #475569\",\"dataLabelColor\":\"#111827\"}}}}%%\nxychart-beta\n");
    out.push_str("    title \"Render time by group (ms)\"\n");
    let names: Vec<&str> = entry
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    out.push_str(&format!("    x-axis [{}]\n", names.join(", ")));
    let group_max = entry
        .groups
        .iter()
        .map(|group| group.render_ms)
        .fold(0.0_f64, f64::max);
    out.push_str(&format!(
        "    y-axis \"Render time (ms)\" 0 --> {}\n",
        nice_max(group_max)
    ));
    let bars: Vec<String> = entry
        .groups
        .iter()
        .map(|group| format!("{:.1}", group.render_ms))
        .collect();
    out.push_str(&format!("    bar [{}]\n```\n", bars.join(", ")));
    out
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

fn svg(entry: &Entry, entries: &[Entry]) -> String {
    let data = series(entry, entries);
    let width = 900.0_f64;
    let height = 320.0_f64;
    let left = 64.0_f64;
    let right = 24.0_f64;
    let top = 42.0_f64;
    let bottom = 54.0_f64;
    let plot_width = width - left - right;
    let plot_height = height - top - bottom;
    let maximum = nice_max(
        data.iter()
            .map(|item| item.total_render_ms)
            .fold(0.0_f64, f64::max),
    );
    let x = |index: usize| {
        if data.len() <= 1 {
            left + plot_width / 2.0
        } else {
            left + plot_width * index as f64 / (data.len() - 1) as f64
        }
    };
    let y = |value: f64| top + plot_height * (1.0 - value / maximum);
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.0}\" height=\"{height:.0}\" viewBox=\"0 0 {width:.0} {height:.0}\" role=\"img\" aria-label=\"Corpus total render time\">\n"
    );
    out.push_str("  <title>Corpus total render time (ms)</title>\n");
    out.push_str("  <style>text{font-family:system-ui,sans-serif;fill:#1f2937;font-size:12px} .axis{stroke:#374151;stroke-width:1.2} .grid{stroke:#d1d5db;stroke-width:1} .plot{fill:none;stroke:#1e40af;stroke-width:3;stroke-linejoin:round;stroke-linecap:round} .point{fill:#1d4ed8;stroke:#ffffff;stroke-width:2} .value{font-size:12px;font-weight:600;fill:#111827;paint-order:stroke;stroke:#ffffff;stroke-width:3px} .title{font-size:16px;font-weight:600;fill:#111827}</style>\n");
    out.push_str(&format!(
        "  <text class=\"title\" x=\"{left:.0}\" y=\"24\">Corpus total render time (ms)</text>\n"
    ));
    for tick in 0..=8 {
        let value = maximum * tick as f64 / 8.0;
        let tick_y = y(value);
        out.push_str(&format!(
            "  <line class=\"grid\" x1=\"{left:.0}\" y1=\"{tick_y:.1}\" x2=\"{:.0}\" y2=\"{tick_y:.1}\"/>\n",
            width - right
        ));
        out.push_str(&format!(
            "  <text x=\"{:.0}\" y=\"{:.1}\" text-anchor=\"end\">{value:.0}</text>\n",
            left - 8.0,
            tick_y + 4.0
        ));
    }
    let baseline = y(0.0);
    out.push_str(&format!(
        "  <line class=\"axis\" x1=\"{left:.0}\" y1=\"{baseline:.1}\" x2=\"{:.0}\" y2=\"{baseline:.1}\"/>\n",
        width - right
    ));
    out.push_str(&format!(
        "  <line class=\"axis\" x1=\"{left:.0}\" y1=\"{top:.0}\" x2=\"{left:.0}\" y2=\"{baseline:.1}\"/>\n"
    ));
    let points: Vec<String> = data
        .iter()
        .enumerate()
        .map(|(index, item)| format!("{:.1},{:.1}", x(index), y(item.total_render_ms)))
        .collect();
    if data.len() > 1 {
        out.push_str(&format!(
            "  <polyline class=\"plot\" points=\"{}\"/>\n",
            points.join(" ")
        ));
    }
    for (index, item) in data.iter().enumerate() {
        let point_x = x(index);
        let point_y = y(item.total_render_ms);
        out.push_str(&format!(
            "  <circle class=\"point\" cx=\"{point_x:.1}\" cy=\"{point_y:.1}\" r=\"4\"><title>{}: {:.1} ms</title></circle>\n",
            xml_escape(&item.date),
            item.total_render_ms
        ));
        out.push_str(&format!(
            "  <text class=\"value\" x=\"{point_x:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{:.1}</text>\n",
            if point_y < top + 16.0 {
                point_y + 18.0
            } else {
                point_y - 9.0
            },
            item.total_render_ms
        ));
        if index == 0 || index + 1 == data.len() || data.len() <= 8 || index % (data.len() / 8) == 0
        {
            out.push_str(&format!(
                "  <text x=\"{point_x:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>\n",
                baseline + 18.0,
                xml_escape(&item.date)
            ));
        }
    }
    out.push_str("</svg>\n");
    out
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::{CURRENT_FILE, GRAPH_FILE, HISTORY_FILE, REPORT_FILE, update};
    use crate::json;
    use crate::metrics::{Metrics, Render};
    use std::collections::BTreeMap;

    fn metrics(total: f64) -> Metrics {
        let mut renders = BTreeMap::new();
        renders.insert(
            "fixtures".to_owned(),
            Render {
                pages: 2,
                render_ms: total,
            },
        );
        let mut values = BTreeMap::new();
        values.insert("fixtures.render_pages_s".to_owned(), 1000.0 / total);
        Metrics {
            platform: "test-platform".to_owned(),
            values,
            renders,
        }
    }

    #[test]
    fn report_writes_current_history_and_graph() {
        let directory =
            std::env::temp_dir().join(format!("pdf2-bench-report-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        update(&directory, &metrics(12.5), "2026-12-19", "abc1234").expect("first report");
        update(&directory, &metrics(9.0), "2026-12-20", "def5678").expect("second report");
        let report = std::fs::read_to_string(directory.join(REPORT_FILE)).expect("report");
        assert!(report.contains("**Total render time: 9.0 ms**"), "{report}");
        assert!(report.contains("xychart-beta"), "{report}");
        assert!(report.contains("2026-12-19, 2026-12-20"), "{report}");
        let graph = std::fs::read_to_string(directory.join(GRAPH_FILE)).expect("graph");
        assert!(graph.contains("<polyline"), "{graph}");
        let current = std::fs::read_to_string(directory.join(CURRENT_FILE)).expect("current");
        assert!(json::parse(&current).is_ok());
        let history = std::fs::read_to_string(directory.join(HISTORY_FILE)).expect("history");
        let parsed = json::parse(&history).expect("valid history");
        assert_eq!(
            parsed
                .get("entries")
                .and_then(json::Json::as_array)
                .map(<[json::Json]>::len),
            Some(2)
        );
        update(&directory, &metrics(8.0), "2026-12-20", "def5678").expect("replacement");
        let history = std::fs::read_to_string(directory.join(HISTORY_FILE)).expect("history");
        let parsed = json::parse(&history).expect("valid history");
        assert_eq!(
            parsed
                .get("entries")
                .and_then(json::Json::as_array)
                .map(<[json::Json]>::len),
            Some(2)
        );
        let _ = std::fs::remove_dir_all(&directory);
    }
}
