//! Analyze paired native benchmark samples for ADR-0014.
//!
//! The tool intentionally uses only the Rust standard library so the benchmark
//! gate can be reproduced with the repository's existing Rust toolchain.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;

/// One row of the raw A/B sample CSV.
#[derive(Clone, Debug)]
struct Sample {
    benchmark: String,
    repetition: usize,
    profile: String,
    wall: f64,
    cpu: f64,
    rss: u64,
    checksum: String,
    status: String,
}

/// Control and candidate measurements of one benchmark in one repetition.
#[derive(Clone, Copy, Debug)]
struct Pair {
    control_wall: f64,
    candidate_wall: f64,
    control_cpu: f64,
    candidate_cpu: f64,
    control_rss: u64,
    candidate_rss: u64,
}

impl Pair {
    /// Candidate wall time over control wall time.
    fn wall_ratio(self) -> f64 {
        ratio(self.candidate_wall, self.control_wall)
    }

    /// Candidate CPU time over control CPU time.
    fn cpu_ratio(self) -> f64 {
        ratio(self.candidate_cpu, self.control_cpu)
    }
}

/// Median of a ratio with its median absolute deviation and 95% bootstrap
/// interval (`low`, `high`).
#[derive(Clone, Copy, Debug)]
struct Estimate {
    median: f64,
    mad: f64,
    low: f64,
    high: f64,
}

/// Effective build settings that control and candidate must share, so that a
/// measured difference comes from the IR profile rather than from the backend,
/// the Cranelift level or the host emulation (#495).
const SHARED_SETTINGS: [&str; 4] = ["ir_pipeline", "opt_level", "jvm_interop", "jdk_emulation"];

/// One side of a comparison: its metadata key prefix and its Portuguese name.
#[derive(Clone, Copy)]
struct Side {
    prefix: &'static str,
    name: &'static str,
}

/// The control side of the metadata.
const CONTROL: Side = Side {
    prefix: "control",
    name: "controle",
};

/// The candidate side of the metadata.
const CANDIDATE: Side = Side {
    prefix: "candidate",
    name: "candidato",
};

/// Entry point: prints the error and exits with status 1 on failure.
///
/// `--check-metadata PATH` only validates the metadata of a comparison;
/// any other argument list analyzes a raw sample file.
fn main() {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    let result = match arguments.as_slice() {
        [flag, path] if flag == "--check-metadata" => check_metadata_file(path),
        _ => run(&arguments),
    };
    if let Err(error) = result {
        eprintln!("análise IR A/B: {error}");
        std::process::exit(1);
    }
}

/// Reads the metadata file at `path` and checks it with [`check_metadata`].
///
/// # Errors
///
/// Returns a Portuguese message when the file cannot be read or when the
/// effective configuration of the two sides does not match the request.
fn check_metadata_file(path: &str) -> Result<(), String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("não foi possível ler {path}: {error}"))?;
    check_metadata(&text)
}

/// Checks that the effective build configuration each compiler reported
/// matches the requested comparison and differs only in the IR profile.
///
/// Every side must report its configuration; its `opt_level`, `ir_opt` and
/// `ir_experiment` must equal the requested ones (the control always runs
/// without an experiment), and the [`SHARED_SETTINGS`] must agree.
///
/// # Errors
///
/// Returns a Portuguese message naming the first unavailable, missing or
/// divergent setting.
fn check_metadata(text: &str) -> Result<(), String> {
    let values = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect::<BTreeMap<_, _>>();
    let requested = |key: &str| lookup(&values, &format!("requested_{key}"));
    for side in [CONTROL, CANDIDATE] {
        if values.contains_key(format!("{}_build_config", side.prefix).as_str()) {
            return Err(format!(
                "{}: configuração efetiva indisponível (build_config)",
                side.name
            ));
        }
        require_effective(&values, side, "opt_level", requested("opt_level")?)?;
    }
    require_effective(&values, CONTROL, "ir_opt", requested("control_ir_opt")?)?;
    require_effective(&values, CONTROL, "ir_experiment", "none")?;
    require_effective(&values, CANDIDATE, "ir_opt", requested("candidate_ir_opt")?)?;
    let experiment = requested("candidate_ir_experiment")?;
    require_effective(&values, CANDIDATE, "ir_experiment", experiment)?;
    SHARED_SETTINGS
        .iter()
        .try_for_each(|setting| require_shared(&values, setting))
}

/// The value of `key` in the metadata.
///
/// # Errors
///
/// Returns a message when the key is absent.
fn lookup<'a>(values: &BTreeMap<&str, &'a str>, key: &str) -> Result<&'a str, String> {
    values
        .get(key)
        .copied()
        .ok_or_else(|| format!("{key} ausente nos metadados"))
}

/// Requires the effective `setting` of `side` to equal `expected`.
///
/// # Errors
///
/// Returns a message with both values when they differ or the key is absent.
fn require_effective(
    values: &BTreeMap<&str, &str>,
    side: Side,
    setting: &str,
    expected: &str,
) -> Result<(), String> {
    let effective = lookup(values, &format!("{}_{setting}", side.prefix))?;
    if effective == expected {
        Ok(())
    } else {
        Err(format!(
            "{}: {setting} efetivo {effective}, pedido {expected}",
            side.name
        ))
    }
}

/// Requires control and candidate to report the same effective `setting`.
///
/// # Errors
///
/// Returns a message with both values when they differ or a key is absent.
fn require_shared(values: &BTreeMap<&str, &str>, setting: &str) -> Result<(), String> {
    let control = lookup(values, &format!("{}_{setting}", CONTROL.prefix))?;
    let candidate = lookup(values, &format!("{}_{setting}", CANDIDATE.prefix))?;
    if control == candidate {
        Ok(())
    } else {
        Err(format!(
            "{setting} diverge entre controle ({control}) e candidato ({candidate})"
        ))
    }
}

/// Reads the raw samples, pairs control and candidate, and writes the Markdown
/// report.
///
/// # Errors
///
/// Returns a Portuguese message for invalid arguments, samples or I/O, and
/// after writing the report when the gate fails.
fn run(arguments: &[String]) -> Result<(), String> {
    if arguments.len() < 2 {
        return Err(
            "uso: analyze-ir-ab RAW.csv REPORT.md --repetitions N --scale N \
             [--partial] [--control-profile ID] [--candidate-profile ID] \
             [--control-label TEXT] [--candidate-label TEXT] \
             | analyze-ir-ab --check-metadata METADATA.txt"
                .to_string(),
        );
    }
    let raw = &arguments[0];
    let report = &arguments[1];
    let mut repetitions = None;
    let mut scale = None;
    let mut partial = false;
    let mut control_profile = "none".to_string();
    let mut candidate_profile = "safe".to_string();
    let mut control_label = "--ir-opt none --opt-level none".to_string();
    let mut candidate_label = "--ir-opt safe --opt-level none".to_string();
    let mut index = 2;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--repetitions" => {
                repetitions = Some(parse_usize(arguments.get(index + 1), "--repetitions")?);
                index += 2;
            }
            "--scale" => {
                scale = Some(parse_usize(arguments.get(index + 1), "--scale")?);
                index += 2;
            }
            "--partial" => {
                partial = true;
                index += 1;
            }
            "--control-profile" => {
                control_profile = parse_string(arguments.get(index + 1), "--control-profile")?;
                index += 2;
            }
            "--candidate-profile" => {
                candidate_profile = parse_string(arguments.get(index + 1), "--candidate-profile")?;
                index += 2;
            }
            "--control-label" => {
                control_label = parse_string(arguments.get(index + 1), "--control-label")?;
                index += 2;
            }
            "--candidate-label" => {
                candidate_label = parse_string(arguments.get(index + 1), "--candidate-label")?;
                index += 2;
            }
            option => return Err(format!("opção desconhecida: {option}")),
        }
    }
    let repetitions = repetitions.ok_or_else(|| "--repetitions ausente".to_string())?;
    let scale = scale.ok_or_else(|| "--scale ausente".to_string())?;
    let samples = parse_samples(raw)?;
    let pairs = pair_samples(&samples, repetitions, &control_profile, &candidate_profile)?;
    let markdown = render_report(
        &pairs,
        repetitions,
        scale,
        partial,
        &control_label,
        &candidate_label,
    );
    if let Some(parent) = Path::new(report).parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("não foi possível criar {}: {error}", parent.display()))?;
    }
    fs::write(report, markdown)
        .map_err(|error| format!("não foi possível gravar {report}: {error}"))?;

    let gate_passed = evaluate_gate(&pairs, repetitions, scale, partial);
    if gate_passed {
        println!("Gate IR A/B aprovado; relatório: {report}");
        Ok(())
    } else {
        Err(format!(
            "o perfil ainda não satisfaz o gate da ADR-0014; consulte {report}"
        ))
    }
}

/// The non-empty value of `option`.
///
/// # Errors
///
/// Returns a message when the value is missing or empty.
fn parse_string(value: Option<&String>, option: &str) -> Result<String, String> {
    value
        .filter(|value| !value.is_empty())
        .cloned()
        .ok_or_else(|| format!("{option} requer um valor"))
}

/// The value of `option` as an unsigned integer.
///
/// # Errors
///
/// Returns a message when it is missing or invalid.
fn parse_usize(value: Option<&String>, option: &str) -> Result<usize, String> {
    value
        .ok_or_else(|| format!("{option} requer um valor"))?
        .parse()
        .map_err(|_| format!("valor inválido para {option}"))
}

/// Parses the nine-column raw CSV at `path`, skipping its header.
///
/// # Errors
///
/// Returns a message naming the line of a malformed row or metric.
fn parse_samples(path: &str) -> Result<Vec<Sample>, String> {
    let input = fs::read_to_string(path)
        .map_err(|error| format!("não foi possível ler {path}: {error}"))?;
    let mut samples = Vec::new();
    for (line_number, line) in input.lines().enumerate().skip(1) {
        let fields = line.split(',').collect::<Vec<_>>();
        if fields.len() != 9 {
            return Err(format!(
                "{path}:{}: esperadas 9 colunas, encontradas {}",
                line_number + 1,
                fields.len()
            ));
        }
        samples.push(Sample {
            benchmark: fields[0].to_string(),
            repetition: fields[1]
                .parse()
                .map_err(|_| format!("{path}:{}: repetição inválida", line_number + 1))?,
            profile: fields[3].to_string(),
            wall: parse_f64(fields[4], path, line_number)?,
            cpu: parse_f64(fields[5], path, line_number)?,
            rss: fields[6]
                .parse()
                .map_err(|_| format!("{path}:{}: RSS inválido", line_number + 1))?,
            checksum: fields[7].to_string(),
            status: fields[8].to_string(),
        });
    }
    if samples.is_empty() {
        return Err("o CSV não contém amostras".to_string());
    }
    Ok(samples)
}

/// A finite, non-negative metric.
///
/// # Errors
///
/// Returns a message naming the line otherwise.
fn parse_f64(value: &str, path: &str, zero_based_line: usize) -> Result<f64, String> {
    let number = value
        .parse::<f64>()
        .map_err(|_| format!("{path}:{}: métrica inválida", zero_based_line + 1))?;
    if number.is_finite() && number >= 0.0 {
        Ok(number)
    } else {
        Err(format!(
            "{path}:{}: métrica fora do domínio",
            zero_based_line + 1
        ))
    }
}

/// Groups the samples into control/candidate pairs per benchmark.
///
/// # Errors
///
/// Returns a message for a sample whose status is not OK, a duplicate or
/// missing profile, diverging checksums, or a benchmark without
/// `expected_repetitions` pairs.
fn pair_samples(
    samples: &[Sample],
    expected_repetitions: usize,
    control_profile: &str,
    candidate_profile: &str,
) -> Result<BTreeMap<String, Vec<Pair>>, String> {
    let mut grouped = BTreeMap::<(String, usize), BTreeMap<String, &Sample>>::new();
    for sample in samples {
        if sample.status != "OK" {
            return Err(format!(
                "{} repetição {} terminou com {}",
                sample.benchmark, sample.repetition, sample.status
            ));
        }
        let profiles = grouped
            .entry((sample.benchmark.clone(), sample.repetition))
            .or_default();
        if profiles.insert(sample.profile.clone(), sample).is_some() {
            return Err(format!(
                "amostra duplicada para {} repetição {} perfil {}",
                sample.benchmark, sample.repetition, sample.profile
            ));
        }
    }

    let mut result = BTreeMap::<String, Vec<Pair>>::new();
    for ((benchmark, repetition), profiles) in grouped {
        let control = profiles
            .get(control_profile)
            .ok_or_else(|| format!("{benchmark} repetição {repetition}: controle ausente"))?;
        let candidate = profiles
            .get(candidate_profile)
            .ok_or_else(|| format!("{benchmark} repetição {repetition}: candidato ausente"))?;
        if control.checksum != candidate.checksum {
            return Err(format!(
                "{benchmark} repetição {repetition}: checksums divergem ({} != {})",
                control.checksum, candidate.checksum
            ));
        }
        result.entry(benchmark).or_default().push(Pair {
            control_wall: control.wall,
            candidate_wall: candidate.wall,
            control_cpu: control.cpu,
            candidate_cpu: candidate.cpu,
            control_rss: control.rss,
            candidate_rss: candidate.rss,
        });
    }
    for (benchmark, values) in &result {
        if values.len() != expected_repetitions {
            return Err(format!(
                "{benchmark}: esperadas {expected_repetitions} repetições, encontradas {}",
                values.len()
            ));
        }
    }
    Ok(result)
}

/// `candidate / control`; 1 when both are zero, infinity when only `control` is.
fn ratio(candidate: f64, control: f64) -> f64 {
    if control == 0.0 {
        if candidate == 0.0 {
            1.0
        } else {
            f64::INFINITY
        }
    } else {
        candidate / control
    }
}

/// Median, MAD and 95% interval of `values` from 10,000 bootstrap medians.
///
/// The resampling uses a fixed linear congruential generator seeded by `seed`, so
/// reports are reproducible.
fn estimate(values: &[f64], seed: u64) -> Estimate {
    let point = median(values);
    let deviations = values
        .iter()
        .map(|value| (value - point).abs())
        .collect::<Vec<_>>();
    let mad = median(&deviations);
    let mut state = seed;
    let mut bootstrap = Vec::with_capacity(10_000);
    for _ in 0..10_000 {
        let selected = (0..values.len())
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                values[(state as usize) % values.len()]
            })
            .collect::<Vec<_>>();
        bootstrap.push(median(&selected));
    }
    bootstrap.sort_by(f64::total_cmp);
    Estimate {
        median: point,
        mad,
        low: percentile(&bootstrap, 0.025),
        high: percentile(&bootstrap, 0.975),
    }
}

/// Median of `values`; panics when empty.
fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    if sorted.len() % 2 == 0 {
        (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
    } else {
        sorted[sorted.len() / 2]
    }
}

/// Nearest-rank `quantile` of sorted, non-empty values.
fn percentile(sorted: &[f64], quantile: f64) -> f64 {
    let index = ((sorted.len() - 1) as f64 * quantile).round() as usize;
    sorted[index]
}

/// Whether a ratio regresses: median above 1.01 and the whole interval above 1.
fn confirmed_regression(estimate: Estimate) -> bool {
    estimate.median > 1.01 && estimate.low > 1.0
}

/// The ADR-0014 gate: passes only for a complete run.
///
/// A complete run has 30 benchmarks, at least seven repetitions and scale 25.
/// The aggregate wall median must be at most 0.97 and the CPU median at most 1;
/// no benchmark may exceed 1.03 or confirm a regression, and no chapter may
/// confirm one.
fn evaluate_gate(
    pairs: &BTreeMap<String, Vec<Pair>>,
    repetitions: usize,
    scale: usize,
    partial: bool,
) -> bool {
    if partial || repetitions < 7 || scale != 25 || pairs.len() != 30 {
        return false;
    }
    let all = aggregate_pairs(pairs);
    let wall = estimate(
        &all.iter().map(|pair| pair.wall_ratio()).collect::<Vec<_>>(),
        1,
    );
    let cpu = estimate(
        &all.iter().map(|pair| pair.cpu_ratio()).collect::<Vec<_>>(),
        2,
    );
    if wall.median > 0.97 || wall.median > 1.0 || cpu.median > 1.0 {
        return false;
    }
    for values in pairs.values() {
        let wall = estimate(
            &values
                .iter()
                .map(|pair| pair.wall_ratio())
                .collect::<Vec<_>>(),
            3,
        );
        let cpu = estimate(
            &values
                .iter()
                .map(|pair| pair.cpu_ratio())
                .collect::<Vec<_>>(),
            4,
        );
        if wall.median > 1.03
            || cpu.median > 1.03
            || confirmed_regression(wall)
            || confirmed_regression(cpu)
        {
            return false;
        }
    }
    for values in chapter_pairs(pairs).values() {
        let wall = estimate(
            &values
                .iter()
                .map(|pair| pair.wall_ratio())
                .collect::<Vec<_>>(),
            5,
        );
        let cpu = estimate(
            &values
                .iter()
                .map(|pair| pair.cpu_ratio())
                .collect::<Vec<_>>(),
            6,
        );
        if confirmed_regression(wall) || confirmed_regression(cpu) {
            return false;
        }
    }
    true
}

/// One pair per repetition, summing every benchmark's measurements.
fn aggregate_pairs(pairs: &BTreeMap<String, Vec<Pair>>) -> Vec<Pair> {
    let repetitions = pairs.values().next().map_or(0, Vec::len);
    (0..repetitions)
        .map(|index| {
            let values = pairs.values().map(|pairs| pairs[index]).collect::<Vec<_>>();
            Pair {
                control_wall: values.iter().map(|pair| pair.control_wall).sum(),
                candidate_wall: values.iter().map(|pair| pair.candidate_wall).sum(),
                control_cpu: values.iter().map(|pair| pair.control_cpu).sum(),
                candidate_cpu: values.iter().map(|pair| pair.candidate_cpu).sum(),
                control_rss: values.iter().map(|pair| pair.control_rss).sum(),
                candidate_rss: values.iter().map(|pair| pair.candidate_rss).sum(),
            }
        })
        .collect()
}

/// Pairs summed per chapter (the benchmark name before `/`) and repetition.
fn chapter_pairs(pairs: &BTreeMap<String, Vec<Pair>>) -> BTreeMap<String, Vec<Pair>> {
    let mut chapters = BTreeMap::<String, Vec<Vec<Pair>>>::new();
    for (benchmark, values) in pairs {
        let chapter = benchmark.split('/').next().unwrap_or(benchmark).to_string();
        chapters.entry(chapter).or_default().push(values.clone());
    }
    chapters
        .into_iter()
        .map(|(chapter, cases)| {
            let repetitions = cases.first().map_or(0, Vec::len);
            let values = (0..repetitions)
                .map(|index| {
                    let samples = cases.iter().map(|case| case[index]).collect::<Vec<_>>();
                    Pair {
                        control_wall: samples.iter().map(|pair| pair.control_wall).sum(),
                        candidate_wall: samples.iter().map(|pair| pair.candidate_wall).sum(),
                        control_cpu: samples.iter().map(|pair| pair.control_cpu).sum(),
                        candidate_cpu: samples.iter().map(|pair| pair.candidate_cpu).sum(),
                        control_rss: samples.iter().map(|pair| pair.control_rss).sum(),
                        candidate_rss: samples.iter().map(|pair| pair.candidate_rss).sum(),
                    }
                })
                .collect();
            (chapter, values)
        })
        .collect()
}

/// The Markdown report: run parameters, aggregate, chapter and benchmark
/// estimates, memory medians and the gate verdict.
fn render_report(
    pairs: &BTreeMap<String, Vec<Pair>>,
    repetitions: usize,
    scale: usize,
    partial: bool,
    control_label: &str,
    candidate_label: &str,
) -> String {
    let mut output = String::new();
    let chapters = chapter_pairs(pairs);
    let aggregate = aggregate_pairs(pairs);
    let aggregate_wall = estimate(
        &aggregate
            .iter()
            .map(|pair| pair.wall_ratio())
            .collect::<Vec<_>>(),
        10,
    );
    let aggregate_cpu = estimate(
        &aggregate
            .iter()
            .map(|pair| pair.cpu_ratio())
            .collect::<Vec<_>>(),
        11,
    );
    let gate = evaluate_gate(pairs, repetitions, scale, partial);
    output.push_str("# Cormen native IR A/B\n\n");
    output.push_str(&format!(
        "- Control: `{control_label}`\n\
         - Candidate: `{candidate_label}`\n\
         - Repetitions: {repetitions} paired and alternating\n\
         - Scale: {scale}\n\
         - Cases: {}\n\
         - Gate: **{}**\n\n",
        pairs.len(),
        if gate { "PASS" } else { "NOT PROMOTED" }
    ));
    if partial {
        output.push_str(
            "> This is a chapter-scoped diagnostic run and cannot promote the profile.\n\n",
        );
    } else if repetitions < 7 || scale != 25 || pairs.len() != 30 {
        output.push_str(
            "> This run does not meet the ADR-0014 sample, scale, or case-count contract.\n\n",
        );
    }
    output.push_str(
        "| Scope | Wall candidate/control | Wall MAD | Wall 95% CI | CPU candidate/control | CPU MAD | CPU 95% CI |\n\
         | --- | ---: | ---: | ---: | ---: | ---: | ---: |\n",
    );
    push_estimate_row(&mut output, "Aggregate", aggregate_wall, aggregate_cpu);
    for (chapter, values) in &chapters {
        push_estimate_row(
            &mut output,
            chapter,
            estimate(
                &values
                    .iter()
                    .map(|pair| pair.wall_ratio())
                    .collect::<Vec<_>>(),
                stable_seed(chapter, 20),
            ),
            estimate(
                &values
                    .iter()
                    .map(|pair| pair.cpu_ratio())
                    .collect::<Vec<_>>(),
                stable_seed(chapter, 21),
            ),
        );
    }
    output.push_str("\n## Cases\n\n");
    output.push_str(
        "| Benchmark | Wall candidate/control | Wall 95% CI | CPU candidate/control | CPU 95% CI | RSS control KiB | RSS candidate KiB |\n\
         | --- | ---: | ---: | ---: | ---: | ---: | ---: |\n",
    );
    for (benchmark, values) in pairs {
        let wall = estimate(
            &values
                .iter()
                .map(|pair| pair.wall_ratio())
                .collect::<Vec<_>>(),
            stable_seed(benchmark, 30),
        );
        let cpu = estimate(
            &values
                .iter()
                .map(|pair| pair.cpu_ratio())
                .collect::<Vec<_>>(),
            stable_seed(benchmark, 31),
        );
        output.push_str(&format!(
            "| `{benchmark}` | {:.4} | {:.4}–{:.4} | {:.4} | {:.4}–{:.4} | {} | {} |\n",
            wall.median,
            wall.low,
            wall.high,
            cpu.median,
            cpu.low,
            cpu.high,
            median_u64(values.iter().map(|pair| pair.control_rss)),
            median_u64(values.iter().map(|pair| pair.candidate_rss)),
        ));
    }
    output
}

/// Appends a table row with the wall and CPU estimates of `scope`.
fn push_estimate_row(output: &mut String, scope: &str, wall: Estimate, cpu: Estimate) {
    output.push_str(&format!(
        "| {scope} | {:.4} | {:.4} | {:.4}–{:.4} | {:.4} | {:.4} | {:.4}–{:.4} |\n",
        wall.median, wall.mad, wall.low, wall.high, cpu.median, cpu.mad, cpu.low, cpu.high
    ));
}

/// Upper median of the values; panics when empty.
fn median_u64(values: impl Iterator<Item = u64>) -> u64 {
    let mut values = values.collect::<Vec<_>>();
    values.sort_unstable();
    values[values.len() / 2]
}

/// FNV-1a hash of `text` mixed with `salt`, used as a reproducible bootstrap seed.
fn stable_seed(text: &str, salt: u64) -> u64 {
    text.bytes()
        .fold(1_469_598_103_934_665_603_u64 ^ salt, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(1_099_511_628_211)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn median_and_mad_are_deterministic() {
        let result = estimate(&[1.0, 0.9, 1.1, 1.0, 1.0, 0.8, 1.2], 42);
        assert_eq!(result.median, 1.0);
        assert!((result.mad - 0.1).abs() < f64::EPSILON);
        assert!(result.low <= result.median);
        assert!(result.high >= result.median);
    }

    #[test]
    fn pairs_require_matching_checksums() {
        let samples = vec![
            Sample {
                benchmark: "case".to_string(),
                repetition: 1,
                profile: "control".to_string(),
                wall: 1.0,
                cpu: 1.0,
                rss: 1,
                checksum: "10".to_string(),
                status: "OK".to_string(),
            },
            Sample {
                benchmark: "case".to_string(),
                repetition: 1,
                profile: "candidate".to_string(),
                wall: 0.9,
                cpu: 0.9,
                rss: 1,
                checksum: "11".to_string(),
                status: "OK".to_string(),
            },
        ];
        let error =
            pair_samples(&samples, 1, "control", "candidate").expect_err("checksum mismatch");
        assert!(error.contains("checksums divergem"));
    }

    #[test]
    fn partial_runs_never_promote_the_profile() {
        let pairs = BTreeMap::from([(
            "01/case".to_string(),
            vec![
                Pair {
                    control_wall: 1.0,
                    candidate_wall: 0.5,
                    control_cpu: 1.0,
                    candidate_cpu: 0.5,
                    control_rss: 10,
                    candidate_rss: 10,
                };
                7
            ],
        )]);
        assert!(!evaluate_gate(&pairs, 7, 25, true));
    }

    /// A sample of `benchmark` in `repetition` for `profile` with `checksum`.
    fn sample(benchmark: &str, repetition: usize, profile: &str, checksum: &str) -> Sample {
        Sample {
            benchmark: benchmark.to_string(),
            repetition,
            profile: profile.to_string(),
            wall: 1.0,
            cpu: 1.0,
            rss: 1,
            checksum: checksum.to_string(),
            status: "OK".to_string(),
        }
    }

    /// Seven identical pairs of one case, which never regress.
    fn neutral_pairs() -> Vec<Pair> {
        vec![
            Pair {
                control_wall: 1.0,
                candidate_wall: 0.9,
                control_cpu: 1.0,
                candidate_cpu: 0.9,
                control_rss: 10,
                candidate_rss: 10,
            };
            7
        ]
    }

    /// A metadata file of a speed comparison whose two sides agree.
    const MATCHING_METADATA: &str = "schema=clojure-compiler-ir-ab-v1
control_compiler=/a
control_ir_pipeline=direct
control_ir_opt=none
control_ir_experiment=none
control_opt_level=speed
control_jvm_interop=false
control_jdk_emulation=enabled
candidate_compiler=/b
candidate_ir_pipeline=direct
candidate_ir_opt=safe
candidate_ir_experiment=none
candidate_opt_level=speed
candidate_jvm_interop=false
candidate_jdk_emulation=enabled
requested_opt_level=speed
requested_control_ir_opt=none
requested_candidate_ir_opt=safe
requested_candidate_ir_experiment=none
";

    #[test]
    fn a_case_missing_a_side_is_refused() {
        let samples = vec![
            sample("case", 1, "control", "1"),
            sample("case", 1, "candidate", "1"),
            sample("other", 1, "control", "1"),
        ];
        let error = pair_samples(&samples, 1, "control", "candidate").expect_err("missing side");
        assert!(error.contains("other repetição 1: candidato ausente"));
    }

    #[test]
    fn a_case_with_fewer_pairs_is_refused() {
        let samples = vec![
            sample("case", 1, "control", "1"),
            sample("case", 1, "candidate", "1"),
            sample("case", 2, "control", "1"),
            sample("case", 2, "candidate", "1"),
            sample("short", 1, "control", "1"),
            sample("short", 1, "candidate", "1"),
        ];
        let error = pair_samples(&samples, 2, "control", "candidate").expect_err("short case");
        assert!(error.contains("short: esperadas 2 repetições, encontradas 1"));
    }

    #[test]
    fn runs_without_every_case_or_enough_pairs_never_pass() {
        let complete = (0..30)
            .map(|index| (format!("{:02}/case-{index}", index / 5), neutral_pairs()))
            .collect::<BTreeMap<_, _>>();
        assert!(evaluate_gate(&complete, 7, 25, false));
        let mut missing = complete.clone();
        missing.pop_first();
        assert!(!evaluate_gate(&missing, 7, 25, false));
        assert!(!evaluate_gate(&complete, 6, 25, false));
        assert!(!evaluate_gate(&complete, 7, 5, false));
    }

    #[test]
    fn matching_metadata_is_accepted() {
        assert_eq!(check_metadata(MATCHING_METADATA), Ok(()));
    }

    #[test]
    fn an_opt_level_other_than_the_requested_one_is_refused() {
        let metadata =
            MATCHING_METADATA.replace("control_opt_level=speed", "control_opt_level=none");
        assert_eq!(
            check_metadata(&metadata),
            Err("controle: opt_level efetivo none, pedido speed".to_string())
        );
    }

    #[test]
    fn a_backend_change_is_refused() {
        let metadata = MATCHING_METADATA.replace(
            "candidate_ir_pipeline=direct",
            "candidate_ir_pipeline=integral",
        );
        assert_eq!(
            check_metadata(&metadata),
            Err("ir_pipeline diverge entre controle (direct) e candidato (integral)".to_string())
        );
    }

    #[test]
    fn an_ir_profile_other_than_the_requested_one_is_refused() {
        let metadata =
            MATCHING_METADATA.replace("\ncandidate_ir_opt=safe", "\ncandidate_ir_opt=none");
        assert_eq!(
            check_metadata(&metadata),
            Err("candidato: ir_opt efetivo none, pedido safe".to_string())
        );
        let metadata =
            MATCHING_METADATA.replace("control_ir_experiment=none", "control_ir_experiment=adr15");
        assert_eq!(
            check_metadata(&metadata),
            Err("controle: ir_experiment efetivo adr15, pedido none".to_string())
        );
    }

    #[test]
    fn an_unavailable_build_configuration_is_refused() {
        let metadata = MATCHING_METADATA
            .lines()
            .filter(|line| {
                !line.starts_with("candidate_") || line.starts_with("candidate_compiler")
            })
            .chain(["candidate_build_config=unavailable"])
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            check_metadata(&metadata),
            Err("candidato: configuração efetiva indisponível (build_config)".to_string())
        );
    }

    #[test]
    fn chapter_names_are_collected_stably() {
        let pairs = BTreeMap::from([
            ("02/b".to_string(), Vec::new()),
            ("01/a".to_string(), Vec::new()),
        ]);
        assert_eq!(
            chapter_pairs(&pairs)
                .keys()
                .cloned()
                .collect::<BTreeSet<_>>(),
            BTreeSet::from(["01".to_string(), "02".to_string()])
        );
    }
}
