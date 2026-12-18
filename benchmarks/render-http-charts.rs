//! SVG charts for the HTTP server benchmark (Native × JVM, issue #353).
//!
//! Reads the per-round CSV written for `benchmarks/http/protobuf-ui/results` and
//! renders three self-contained SVG files in the palette of
//! `render-benchmark-charts.rs` (CLJN sky circle, JVM violet diamond):
//!
//! - `throughput.svg`: requests per second by concurrency;
//! - `latency-p99.svg`: P99 latency by concurrency;
//! - `efficiency.svg`: the 32-connection paired medians (CPU per request, peak
//!   memory, startup, throughput, P99) with the JVM/CLJN ratio of each;
//! - `data.js`: the same 32-connection medians as `window.httpBenchmarkData`,
//!   read by the project page's summary tiles (as `docs/assets/benchmarks/data.js`
//!   is for the Cormen/Cracking/Exercism dashboard).
//!
//! Each value is the median of the valid rounds of one runtime at one
//! concurrency. Labels are language-neutral (`CLJN`, `JVM`, units, `.` decimals);
//! the project page translates the captions. Build and run with
//! `make benchmarks-http-charts`; test with `make test-http-charts`.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

/// Native series colour, shared with the Cormen/Cracking/Exercism charts.
const NATIVE_COLOR: &str = "#38bdf8";
/// JVM series colour, shared with the Cormen/Cracking/Exercism charts.
const JVM_COLOR: &str = "#c084fc";
/// Ratio colour when the native runtime is better.
const NATIVE_WINS: &str = "#65d27a";
/// Ratio colour when the JVM is better.
const JVM_WINS: &str = "#ef875c";
/// Width of every chart in SVG user units.
const WIDTH: f64 = 1200.0;
/// Concurrency of the paired rounds summarized by `efficiency.svg`.
const PAIRED_CONCURRENCY: u32 = 32;

/// The runtime that served one round.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Runtime {
    Native,
    Jvm,
}

/// The metrics of one measured round that the charts use.
#[derive(Clone, Debug, PartialEq)]
struct Round {
    runtime: Runtime,
    concurrency: u32,
    goodput: f64,
    p99_ms: f64,
    cpu_us_per_req: f64,
    anon_peak_mib: f64,
    startup_ms: f64,
}

/// Whether a smaller or a larger value of a metric is better.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Better {
    Lower,
    Higher,
}

/// One row of `efficiency.svg`: a metric and its native and JVM medians.
struct EfficiencyRow {
    /// Key of the metric in `data.js`.
    key: &'static str,
    label: &'static str,
    unit: &'static str,
    better: Better,
    native: f64,
    jvm: f64,
}

/// One grouped-bar chart: its title, unit and the (concurrency, native, JVM)
/// values in ascending concurrency.
struct BarChart<'a> {
    title: &'a str,
    unit: &'a str,
    better: Better,
    points: &'a [(u32, f64, f64)],
}

/// Entry point: prints the error and exits with status 1 on failure.
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

/// Reads `CSV` and writes the three SVG files and `data.js` into `DIRECTORY`.
fn run() -> Result<(), String> {
    let arguments: Vec<String> = env::args().collect();
    if arguments.len() != 3 {
        return Err("Uso: render-http-charts CSV DIRETORIO".to_owned());
    }
    let csv = fs::read_to_string(&arguments[1])
        .map_err(|error| format!("Não foi possível ler {}: {error}", arguments[1]))?;
    let rounds = parse_rounds(&csv)?;
    let output = Path::new(&arguments[2]);
    fs::create_dir_all(output)
        .map_err(|error| format!("Não foi possível criar {}: {error}", output.display()))?;
    let throughput = series(&rounds, |round| round.goodput);
    let latency = series(&rounds, |round| round.p99_ms);
    write_file(
        &output.join("throughput.svg"),
        &render_bars(&BarChart {
            title: "Throughput by concurrency",
            unit: "req/s",
            better: Better::Higher,
            points: &throughput,
        }),
    )?;
    write_file(
        &output.join("latency-p99.svg"),
        &render_bars(&BarChart {
            title: "P99 latency by concurrency",
            unit: "ms",
            better: Better::Lower,
            points: &latency,
        }),
    )?;
    let rows = efficiency_rows(&rounds)?;
    write_file(&output.join("efficiency.svg"), &render_efficiency(&rows))?;
    write_file(&output.join("data.js"), &render_page_data(&rows))?;
    println!("Gráficos HTTP gerados em {}", output.display());
    Ok(())
}

/// Parses the round CSV, keeping only valid rounds. Columns are located by
/// header name, so their order may change.
fn parse_rounds(csv: &str) -> Result<Vec<Round>, String> {
    let mut lines = csv.lines().filter(|line| !line.trim().is_empty());
    let header: Vec<&str> = lines
        .next()
        .ok_or("CSV de rodadas vazio")?
        .split(',')
        .collect();
    let column = |name: &str| {
        header
            .iter()
            .position(|field| *field == name)
            .ok_or_else(|| format!("coluna ausente no CSV de rodadas: {name}"))
    };
    let indices = [
        "config",
        "concurrency",
        "goodput",
        "p99_ms",
        "cpu_us_per_req",
        "anon_peak_mib",
        "startup_screen_ms",
        "valid",
    ]
    .map(column);
    let indices: Vec<usize> = indices.into_iter().collect::<Result<_, _>>()?;
    let mut rounds = Vec::new();
    for (offset, line) in lines.enumerate() {
        let fields: Vec<&str> = line.split(',').collect();
        let round = parse_round(&fields, &indices)
            .map_err(|error| format!("linha {}: {error}", offset + 2))?;
        rounds.extend(round);
    }
    if rounds.is_empty() {
        return Err("CSV de rodadas sem rodadas válidas".to_owned());
    }
    Ok(rounds)
}

/// Parses one CSV row through the column `indices` of [`parse_rounds`];
/// returns `None` for a round marked invalid.
fn parse_round(fields: &[&str], indices: &[usize]) -> Result<Option<Round>, String> {
    let field = |position: usize| {
        fields
            .get(indices[position])
            .copied()
            .ok_or_else(|| "linha com colunas a menos".to_owned())
    };
    if field(7)? != "True" {
        return Ok(None);
    }
    let runtime = match field(0)? {
        "native" => Runtime::Native,
        config if config.starts_with("jvm") => Runtime::Jvm,
        config => return Err(format!("configuração desconhecida: {config}")),
    };
    let number = |position: usize| -> Result<f64, String> {
        let text = field(position)?;
        text.parse::<f64>()
            .ok()
            .filter(|value| value.is_finite() && *value >= 0.0)
            .ok_or_else(|| format!("valor inválido: {text}"))
    };
    Ok(Some(Round {
        runtime,
        concurrency: number(1)? as u32,
        goodput: number(2)?,
        p99_ms: number(3)?,
        cpu_us_per_req: number(4)?,
        anon_peak_mib: number(5)?,
        startup_ms: number(6)?,
    }))
}

/// The median of `metric` per concurrency for both runtimes, in ascending
/// concurrency; a concurrency missing either runtime is skipped.
fn series(rounds: &[Round], metric: fn(&Round) -> f64) -> Vec<(u32, f64, f64)> {
    let mut levels: Vec<u32> = rounds.iter().map(|round| round.concurrency).collect();
    levels.sort_unstable();
    levels.dedup();
    levels
        .into_iter()
        .filter_map(|level| {
            let native = median_of(rounds, Runtime::Native, level, metric)?;
            let jvm = median_of(rounds, Runtime::Jvm, level, metric)?;
            Some((level, native, jvm))
        })
        .collect()
}

/// The median of `metric` over the rounds of `runtime` at `concurrency`.
fn median_of(
    rounds: &[Round],
    runtime: Runtime,
    concurrency: u32,
    metric: fn(&Round) -> f64,
) -> Option<f64> {
    let values: Vec<f64> = rounds
        .iter()
        .filter(|round| round.runtime == runtime && round.concurrency == concurrency)
        .map(metric)
        .collect();
    median(values)
}

/// The median of `values`, or `None` when empty.
fn median(mut values: Vec<f64>) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    Some(if values.len() % 2 == 0 {
        (values[middle - 1] + values[middle]) / 2.0
    } else {
        values[middle]
    })
}

/// The rows of `efficiency.svg` from the paired rounds at
/// [`PAIRED_CONCURRENCY`].
fn efficiency_rows(rounds: &[Round]) -> Result<Vec<EfficiencyRow>, String> {
    let pair = |metric: fn(&Round) -> f64| -> Result<(f64, f64), String> {
        let native = median_of(rounds, Runtime::Native, PAIRED_CONCURRENCY, metric);
        let jvm = median_of(rounds, Runtime::Jvm, PAIRED_CONCURRENCY, metric);
        native
            .zip(jvm)
            .ok_or_else(|| "sem rodadas pareadas a 32 conexões".to_owned())
    };
    let row = |key, label, unit, better, (native, jvm)| EfficiencyRow {
        key,
        label,
        unit,
        better,
        native,
        jvm,
    };
    Ok(vec![
        row(
            "cpuUsPerRequest",
            "CPU per request",
            "µs",
            Better::Lower,
            pair(|r| r.cpu_us_per_req)?,
        ),
        row(
            "anonPeakMib",
            "Peak anonymous memory",
            "MiB",
            Better::Lower,
            pair(|r| r.anon_peak_mib)?,
        ),
        row(
            "startupMs",
            "Startup to first Protobuf",
            "ms",
            Better::Lower,
            pair(|r| r.startup_ms)?,
        ),
        row(
            "goodput",
            "Throughput",
            "req/s",
            Better::Higher,
            pair(|r| r.goodput)?,
        ),
        row(
            "p99Ms",
            "P99 latency",
            "ms",
            Better::Lower,
            pair(|r| r.p99_ms)?,
        ),
    ])
}

/// The colour of a native-to-JVM comparison: green when native is better.
fn winner_color(native: f64, jvm: f64, better: Better) -> &'static str {
    let native_better = match better {
        Better::Lower => native <= jvm,
        Better::Higher => native >= jvm,
    };
    if native_better {
        NATIVE_WINS
    } else {
        JVM_WINS
    }
}

/// Formats `value` compactly: zero as `0`, thousands as `34.4k`, otherwise up
/// to one decimal (two below 10).
fn format_value(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else if value >= 10_000.0 {
        format!("{:.1}k", value / 1000.0)
    } else if value >= 100.0 {
        format!("{value:.0}")
    } else if value >= 10.0 {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
    }
}

/// The smallest of 1, 2 or 5 times a power of ten that is at least `value`,
/// used as the top of a linear axis.
fn nice_ceiling(value: f64) -> f64 {
    if value <= 0.0 {
        return 1.0;
    }
    let magnitude = 10f64.powf(value.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|step| step * magnitude)
        .find(|candidate| *candidate >= value)
        .unwrap_or(10.0 * magnitude)
}

/// Opens an SVG document of `height` with the shared styles, background and
/// accessible title/description.
fn svg_open(height: f64, title: &str, description: &str) -> String {
    let mut svg = String::new();
    let _ = writeln!(svg, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{height}" viewBox="0 0 {WIDTH} {height}" role="img" aria-labelledby="chart-title chart-desc">"#
    );
    let _ = writeln!(
        svg,
        r#"  <title id="chart-title">{}</title>"#,
        xml_escape(title)
    );
    let _ = writeln!(
        svg,
        r#"  <desc id="chart-desc">{}</desc>"#,
        xml_escape(description)
    );
    svg.push_str(concat!(
        "  <style>\n",
        ".title { fill: #f8fafc; font: 700 26px system-ui, sans-serif; }\n",
        ".subtitle { fill: #cbd5e1; font: 14px system-ui, sans-serif; }\n",
        ".label { fill: #e2e8f0; font: 600 15px system-ui, sans-serif; }\n",
        ".value { fill: #e2e8f0; font: 600 13px ui-monospace, SFMono-Regular, Consolas, monospace; }\n",
        ".axis { fill: #94a3b8; font: 12px system-ui, sans-serif; }\n",
        "</style>\n",
    ));
    let _ = writeln!(
        svg,
        r##"  <rect width="{WIDTH}" height="{height}" rx="16" fill="#0f172a"/>"##
    );
    svg
}

/// Writes the CLJN/JVM legend at (`x`, `y`).
fn push_legend(svg: &mut String, x: f64, y: f64) {
    let _ = writeln!(
        svg,
        r#"  <circle cx="{}" cy="{}" r="6" fill="{NATIVE_COLOR}"/>"#,
        x + 6.0,
        y - 5.0
    );
    let _ = writeln!(
        svg,
        r#"  <text x="{}" y="{y}" class="subtitle">CLJN (native)</text>"#,
        x + 20.0
    );
    let diamond = x + 150.0;
    let _ = writeln!(
        svg,
        r#"  <path d="M {diamond} {} L {} {} L {diamond} {} L {} {} Z" fill="{JVM_COLOR}"/>"#,
        y - 12.0,
        diamond + 7.0,
        y - 5.0,
        y + 2.0,
        diamond - 7.0,
        y - 5.0
    );
    let _ = writeln!(
        svg,
        r#"  <text x="{}" y="{y}" class="subtitle">JVM (-Xmx512m)</text>"#,
        diamond + 14.0
    );
}

/// Renders a grouped vertical bar chart: one native and one JVM bar per
/// concurrency, on a linear axis from zero.
fn render_bars(chart: &BarChart) -> String {
    let height = 560.0;
    let (top, bottom, left, right) = (150.0, 480.0, 90.0, WIDTH - 40.0);
    let maximum = chart
        .points
        .iter()
        .map(|&(_, n, j)| n.max(j))
        .fold(0.0, f64::max);
    let ceiling = nice_ceiling(maximum * 1.12);
    let direction = if chart.better == Better::Higher {
        "higher is better"
    } else {
        "lower is better"
    };
    let mut svg = svg_open(
        height,
        &format!("HTTP server · {} · CLJN/JVM", chart.title),
        &format!(
            "unit={}; series=CLJN,JVM; n={}",
            chart.unit,
            chart.points.len()
        ),
    );
    let _ = writeln!(
        svg,
        r#"  <text x="24" y="42" class="title">{}</text>"#,
        xml_escape(chart.title)
    );
    let _ = writeln!(
        svg,
        r#"  <text x="24" y="70" class="subtitle">{} · {direction} · median of valid rounds</text>"#,
        xml_escape(chart.unit)
    );
    push_legend(&mut svg, 24.0, 104.0);
    push_bar_axis(&mut svg, ceiling, (top, bottom, left, right));
    let slot = (right - left) / chart.points.len().max(1) as f64;
    for (index, &(level, native, jvm)) in chart.points.iter().enumerate() {
        let center = left + slot * (index as f64 + 0.5);
        let scale = |value: f64| (bottom - top) * value / ceiling;
        push_bar(
            &mut svg,
            center - 58.0,
            bottom,
            scale(native),
            native,
            NATIVE_COLOR,
        );
        push_bar(&mut svg, center + 6.0, bottom, scale(jvm), jvm, JVM_COLOR);
        let color = winner_color(native, jvm, chart.better);
        let _ = writeln!(
            svg,
            r#"  <text x="{center}" y="{}" class="label" text-anchor="middle">{level} conn</text>"#,
            bottom + 30.0
        );
        let _ = writeln!(
            svg,
            r#"  <text x="{center}" y="{}" class="value" text-anchor="middle" fill="{color}" style="fill: {color}">JVM/CLJN {:.2}×</text>"#,
            bottom + 54.0,
            jvm / native
        );
    }
    svg.push_str("</svg>\n");
    svg
}

/// Draws the horizontal grid lines and tick labels of a bar chart whose
/// plot area is (`top`, `bottom`, `left`, `right`).
fn push_bar_axis(svg: &mut String, ceiling: f64, (top, bottom, left, right): (f64, f64, f64, f64)) {
    for step in 0..=4 {
        let value = ceiling * f64::from(step) / 4.0;
        let y = bottom - (bottom - top) * f64::from(step) / 4.0;
        let _ = writeln!(
            svg,
            r##"  <line x1="{left}" y1="{y}" x2="{right}" y2="{y}" stroke="#334155" opacity="0.6"/>"##
        );
        let _ = writeln!(
            svg,
            r#"  <text x="{}" y="{}" class="axis" text-anchor="end">{}</text>"#,
            left - 10.0,
            y + 4.0,
            format_value(value)
        );
    }
}

/// Draws one 52-unit-wide bar of `bar_height` standing on `bottom` at `x`,
/// labelled with `value`.
fn push_bar(svg: &mut String, x: f64, bottom: f64, bar_height: f64, value: f64, color: &str) {
    let _ = writeln!(
        svg,
        r#"  <rect x="{x}" y="{}" width="52" height="{bar_height}" rx="4" fill="{color}"/>"#,
        bottom - bar_height
    );
    let _ = writeln!(
        svg,
        r#"  <text x="{}" y="{}" class="value" text-anchor="middle">{}</text>"#,
        x + 26.0,
        bottom - bar_height - 8.0,
        format_value(value)
    );
}

/// Renders `efficiency.svg`: per metric, native and JVM bars scaled to the
/// larger of the two, with the JVM/CLJN ratio coloured by the better runtime.
fn render_efficiency(rows: &[EfficiencyRow]) -> String {
    let row_height = 86.0;
    let height = 150.0 + row_height * rows.len() as f64 + 20.0;
    let mut svg = svg_open(
        height,
        "HTTP server · efficiency at 32 connections · CLJN/JVM",
        &format!(
            "metrics={}; series=CLJN,JVM; concurrency={PAIRED_CONCURRENCY}",
            rows.len()
        ),
    );
    let _ = writeln!(
        svg,
        r#"  <text x="24" y="42" class="title">Efficiency at {PAIRED_CONCURRENCY} connections</text>"#
    );
    let _ = writeln!(
        svg,
        r#"  <text x="24" y="70" class="subtitle">median of 5 paired rounds · bars scaled per metric · ratio JVM/CLJN, green favours native</text>"#
    );
    push_legend(&mut svg, 24.0, 104.0);
    for (index, row) in rows.iter().enumerate() {
        push_efficiency_row(&mut svg, row, 140.0 + row_height * index as f64);
    }
    svg.push_str("</svg>\n");
    svg
}

/// Draws one metric of `efficiency.svg` starting at `top`.
fn push_efficiency_row(svg: &mut String, row: &EfficiencyRow, top: f64) {
    let (left, span) = (330.0, 640.0);
    let largest = row.native.max(row.jvm).max(f64::MIN_POSITIVE);
    let direction = if row.better == Better::Lower {
        "lower is better"
    } else {
        "higher is better"
    };
    let _ = writeln!(
        svg,
        r##"  <line x1="24" y1="{top}" x2="{}" y2="{top}" stroke="#1e293b"/>"##,
        WIDTH - 24.0
    );
    let _ = writeln!(
        svg,
        r#"  <text x="24" y="{}" class="label">{}</text>"#,
        top + 36.0,
        xml_escape(row.label)
    );
    let _ = writeln!(
        svg,
        r#"  <text x="24" y="{}" class="axis">{} · {direction}</text>"#,
        top + 58.0,
        xml_escape(row.unit)
    );
    for (offset, value, color) in [(18.0, row.native, NATIVE_COLOR), (48.0, row.jvm, JVM_COLOR)] {
        let width = (span * value / largest).max(2.0);
        let _ = writeln!(
            svg,
            r#"  <rect x="{left}" y="{}" width="{width}" height="22" rx="4" fill="{color}"/>"#,
            top + offset
        );
        let _ = writeln!(
            svg,
            r#"  <text x="{}" y="{}" class="value">{} {}</text>"#,
            left + width + 10.0,
            top + offset + 16.0,
            format_value(value),
            xml_escape(row.unit)
        );
    }
    let color = winner_color(row.native, row.jvm, row.better);
    let _ = writeln!(
        svg,
        r#"  <text x="{}" y="{}" class="title" text-anchor="end" style="fill: {color}">{:.2}×</text>"#,
        WIDTH - 32.0,
        top + 54.0,
        row.jvm / row.native.max(f64::MIN_POSITIVE)
    );
}

/// Renders `data.js`: `window.httpBenchmarkData` maps each row key to its
/// `[native, jvm]` medians, rounded to two decimals.
fn render_page_data(rows: &[EfficiencyRow]) -> String {
    let mut data = String::from(
        "// Generated by benchmarks/render-http-charts.rs. Do not edit.\nwindow.httpBenchmarkData = {\n",
    );
    for (index, row) in rows.iter().enumerate() {
        let separator = if index + 1 == rows.len() { "" } else { "," };
        let _ = writeln!(
            data,
            "  \"{}\": [{:.2}, {:.2}]{separator}",
            row.key, row.native, row.jvm
        );
    }
    data.push_str("};\n");
    data
}

/// Escapes the XML special characters of `value`.
fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Writes `contents` to `path`, failing with a Portuguese diagnostic.
fn write_file(path: &Path, contents: &str) -> Result<(), String> {
    fs::write(path, contents)
        .map_err(|error| format!("Não foi possível gravar {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV: &str = "config,concurrency,round,goodput,p99_ms,cpu_us_per_req,anon_peak_mib,startup_screen_ms,valid\n\
        native,32,1,100,5,30,10,40,True\n\
        native,32,2,300,7,20,12,38,True\n\
        native,32,3,999,1,1,1,1,False\n\
        jvm-512,32,1,200,2,40,180,700,True\n\
        native,8,1,50,4,29,10,39,True\n\
        jvm-512,8,1,25,1,49,170,720,True\n";

    #[test]
    fn invalid_rounds_are_dropped_and_medians_pair_by_concurrency() {
        let rounds = parse_rounds(CSV).unwrap();
        assert_eq!(rounds.len(), 5);
        assert_eq!(
            series(&rounds, |round| round.goodput),
            vec![(8, 50.0, 25.0), (32, 200.0, 200.0)]
        );
    }

    #[test]
    fn efficiency_uses_the_paired_concurrency() {
        let rows = efficiency_rows(&parse_rounds(CSV).unwrap()).unwrap();
        assert_eq!(rows[0].native, 25.0);
        assert_eq!(rows[0].jvm, 40.0);
        assert_eq!(rows[2].native, 39.0);
    }

    #[test]
    fn malformed_input_is_rejected() {
        assert!(parse_rounds("").is_err());
        assert!(parse_rounds("config,valid\nnative,True\n").is_err());
        let bad = CSV.replace("native,8,1,50", "native,8,1,abc");
        assert!(parse_rounds(&bad).unwrap_err().contains("valor inválido"));
        let unknown = CSV.replace("jvm-512,8", "graal,8");
        assert!(parse_rounds(&unknown)
            .unwrap_err()
            .contains("configuração desconhecida"));
    }

    #[test]
    fn winner_colour_follows_the_metric_direction() {
        assert_eq!(winner_color(10.0, 20.0, Better::Lower), NATIVE_WINS);
        assert_eq!(winner_color(10.0, 20.0, Better::Higher), JVM_WINS);
    }

    #[test]
    fn helpers_format_and_bound_values() {
        assert_eq!(format_value(34_362.0), "34.4k");
        assert_eq!(format_value(179.6), "180");
        assert_eq!(format_value(28.7), "28.7");
        assert_eq!(format_value(5.14), "5.14");
        assert_eq!(format_value(0.0), "0");
        assert_eq!(nice_ceiling(43_000.0), 50_000.0);
        assert_eq!(nice_ceiling(9.9), 10.0);
        assert_eq!(median(vec![3.0, 1.0, 2.0, 4.0]), Some(2.5));
        assert_eq!(median(Vec::new()), None);
        assert_eq!(xml_escape("a<b&\"c\""), "a&lt;b&amp;&quot;c&quot;");
    }

    #[test]
    fn charts_are_complete_svg_documents() {
        let rounds = parse_rounds(CSV).unwrap();
        let points = series(&rounds, |round| round.p99_ms);
        let bars = render_bars(&BarChart {
            title: "P99",
            unit: "ms",
            better: Better::Lower,
            points: &points,
        });
        assert!(bars.starts_with("<?xml") && bars.ends_with("</svg>\n"));
        assert!(bars.contains("8 conn") && bars.contains("32 conn"));
        let efficiency = render_efficiency(&efficiency_rows(&rounds).unwrap());
        assert!(efficiency.contains("CPU per request") && efficiency.ends_with("</svg>\n"));
    }

    #[test]
    fn page_data_lists_every_metric_as_a_native_jvm_pair() {
        let data = render_page_data(&efficiency_rows(&parse_rounds(CSV).unwrap()).unwrap());
        assert!(data.starts_with("// Generated by benchmarks/render-http-charts.rs"));
        assert!(data.contains("  \"cpuUsPerRequest\": [25.00, 40.00],\n"));
        assert!(data.contains("  \"p99Ms\": [6.00, 2.00]\n};\n"));
    }
}
