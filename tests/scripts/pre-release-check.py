#!/usr/bin/env python3
"""Contracts for the pre-release check: judgment, reference loading and orchestration."""

import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("pre_release_check", ROOT / "scripts/pre-release-check.py")
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)

HEADER = (
    "benchmark,scale,native_compile_wall_ms,native_wall_time_s,native_cpu_user_s,"
    "native_cpu_system_s,native_cpu_total_s,native_cpu_percent,native_max_rss_kb,"
    "clojure_version,clojure_compile_wall_ms,clojure_wall_time_s,clojure_cpu_user_s,"
    "clojure_cpu_system_s,clojure_cpu_total_s,clojure_cpu_percent,clojure_max_rss_kb,"
    "native_checksum,clojure_checksum,wall_speedup_vs_clojure,cpu_speedup_vs_clojure,"
    "rss_ratio_clojure_over_native,status"
)
HTTP_HEADER = ",".join(CHECK.HTTP_FIELDS)


def suite_row(name, wall=1.0, cpu=1.0, rss=2000, compile_ms=2400, checksum="42",
              jvm_wall=2.0, status="OK"):
    """One comparison CSV row with the columns the judgment reads."""
    return (f"{name},25,{compile_ms},{wall},{cpu},0,{cpu},100%,{rss},1.12.5,490,{jvm_wall},"
            f"1,0,{jvm_wall},200%,90000,{checksum},{checksum},,,,{status}")


def suite_csv(*rows):
    """Suite comparison CSV text with `rows`."""
    return "\n".join([HEADER, *rows]) + "\n"


def http_row(config, concurrency, round_number, goodput, p99=1.0, cpu=20.0, anon=4.4):
    """One HTTP rounds CSV row with the given measurements."""
    values = {field: "0" for field in CHECK.HTTP_FIELDS}
    values.update(config=config, concurrency=str(concurrency), round=str(round_number),
                  goodput=str(goodput), p99_ms=str(p99), cpu_us_per_req=str(cpu),
                  anon_peak_mib=str(anon), rss_idle_mib="4.5", startup_screen_ms="40",
                  valid="True")
    return ",".join(values[field] for field in CHECK.HTTP_FIELDS)


def http_csv(*rows):
    """HTTP rounds CSV text with `rows`."""
    return "\n".join([HTTP_HEADER, *rows]) + "\n"


EXERCISM_HEADER = ("case\trole\tstatus\terror_code\tcategory\tline\tfirst_error\tsource"
                   "\tupstream_commit\tcompiler_commit")
TIMESTAMP = r"^\[\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}\] "


def exercism_row(case, status="PASS", category="", error="", upstream="u1"):
    """One compile-all.sh report row with the columns the judgment reads."""
    code = "E0101" if status == "FAIL" else ""
    return f"{case}\treference\t{status}\t{code}\t{category}\t\t{error}\tsrc\t{upstream}\tc1"


def exercism_tsv(*rows):
    """Exercism report TSV text with `rows`."""
    return "\n".join([EXERCISM_HEADER, *rows]) + "\n"


def kinds(findings):
    """Sorted (kind, case, metric) triples of `findings`."""
    return sorted((f.kind, f.case, f.metric) for f in findings)


class SuiteJudgment(unittest.TestCase):
    def test_equal_measurements_have_no_finding(self):
        rows = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj"), suite_row("b.clj")))
        self.assertEqual(CHECK.judge_suite("cormen", rows, rows, {}, 1.0), [])

    def test_case_slower_beyond_tolerance_is_a_regression(self):
        reference = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", wall=1.0)))
        candidate = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", wall=1.2)))
        findings = CHECK.judge_suite("cormen", reference, candidate, {}, 1.0)
        self.assertIn(("regression", "a.clj", "native_wall_time_s"), kinds(findings))
        self.assertIn(("regression", "TOTAL", "native_wall_time_s"), kinds(findings))

    def test_noise_within_tolerance_and_timer_resolution_is_accepted(self):
        reference = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", wall=0.0, cpu=0.0),
                                                    suite_row("b.clj", wall=10.0, cpu=10.0)))
        candidate = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", wall=0.01, cpu=0.01),
                                                    suite_row("b.clj", wall=10.1, cpu=10.1)))
        self.assertEqual(CHECK.judge_suite("cormen", reference, candidate, {}, 1.0), [])

    def test_zero_tolerance_factor_is_strict(self):
        reference = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", wall=10.0)))
        candidate = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", wall=10.01)))
        findings = CHECK.judge_suite("cormen", reference, candidate, {}, 0.0)
        self.assertIn(("regression", "a.clj", "native_wall_time_s"), kinds(findings))

    def test_faster_case_is_reported_as_improvement(self):
        reference = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", rss=4000)))
        candidate = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", rss=2000)))
        findings = CHECK.judge_suite("cormen", reference, candidate, {}, 1.0)
        self.assertIn(("improvement", "a.clj", "native_max_rss_kb"), kinds(findings))
        self.assertFalse(any(f.kind == "regression" for f in findings))

    def test_checksum_change_fails_unless_the_source_changed(self):
        reference = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", checksum="1")))
        candidate = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", checksum="2")))
        failed = CHECK.judge_suite("cormen", reference, candidate, {}, 1.0)
        self.assertEqual(kinds(failed), [("failure", "a.clj", "checksum")])
        changed = CHECK.judge_suite("cormen", reference, candidate, {"a.clj"}, 1.0)
        self.assertEqual(kinds(changed), [("changed", "a.clj", "source")])

    def test_missing_failed_and_new_cases(self):
        reference = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj"), suite_row("b.clj")))
        candidate = CHECK.parse_suite_csv(suite_csv(suite_row("b.clj", status="FAIL"),
                                                    suite_row("c.clj")))
        found = kinds(CHECK.judge_suite("cormen", reference, candidate, {}, 1.0))
        self.assertIn(("failure", "a.clj", "missing"), found)
        self.assertIn(("failure", "b.clj", "status"), found)
        self.assertIn(("new", "c.clj", "case"), found)

    def test_jvm_drift_is_an_environment_warning_not_a_regression(self):
        reference = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", jvm_wall=2.0)))
        candidate = CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", jvm_wall=3.0)))
        self.assertEqual(kinds(CHECK.judge_suite("cormen", reference, candidate, {}, 1.0)),
                         [("warning", "TOTAL", "clojure_wall_time_s")])


class HttpJudgment(unittest.TestCase):
    def reference(self):
        """The production HTTP rounds used as the reference."""
        return CHECK.parse_http_csv(http_csv(
            http_row("native", 32, 1, 47000), http_row("native", 32, 2, 47100),
            http_row("native", 32, 3, 46900), http_row("jvm-512", 32, 1, 34000),
            http_row("native", 8, 1, 46000)))

    def test_lower_throughput_at_32_connections_is_a_regression(self):
        candidate = CHECK.parse_http_csv(http_csv(
            http_row("native", 32, 1, 44000), http_row("native", 32, 2, 44100),
            http_row("native", 32, 3, 43900), http_row("jvm-512", 32, 1, 34000),
            http_row("native", 8, 1, 46000)))
        found = kinds(CHECK.judge_http(self.reference(), candidate, 1.0))
        self.assertEqual(found, [("regression", "c32", "goodput")])

    def test_higher_p99_in_the_sweep_beyond_its_tolerance_is_a_regression(self):
        candidate = CHECK.parse_http_csv(http_csv(
            http_row("native", 32, 1, 47000), http_row("native", 32, 2, 47100),
            http_row("native", 32, 3, 46900), http_row("jvm-512", 32, 1, 34000),
            http_row("native", 8, 1, 46000, p99=2.0)))
        found = kinds(CHECK.judge_http(self.reference(), candidate, 1.0))
        self.assertEqual(found, [("regression", "c8", "p99_ms")])

    def test_rounds_with_a_connection_mode_judge_only_keep_alive(self):
        header = HTTP_HEADER.replace("config,", "config,connection_mode,", 1)
        rows = [r.replace("native,", f"native,{mode},", 1)
                for r, mode in ((http_row("native", 32, 1, 47000), "keep-alive"),
                                (http_row("native", 32, 2, 10000), "close"),
                                (http_row("native", 8, 1, 46000), "keep-alive"))]
        candidate = CHECK.parse_http_csv("\n".join([header, *rows]) + "\n")
        self.assertEqual([r["goodput"] for r in candidate], ["47000", "46000"])
        self.assertEqual(kinds(CHECK.judge_http(self.reference(), candidate, 1.0)), [])

    def test_missing_concurrency_is_a_failure(self):
        candidate = CHECK.parse_http_csv(http_csv(http_row("native", 32, 1, 47000)))
        found = kinds(CHECK.judge_http(self.reference(), candidate, 1.0))
        self.assertIn(("failure", "c8", "missing"), found)


class JvmReference(unittest.TestCase):
    """Production's JVM measurements replace the candidate's JVM runs."""

    def test_reference_csv_keeps_ok_rows_whose_source_did_not_change(self):
        rows = CHECK.parse_suite_csv(suite_csv(
            suite_row("a.clj"), suite_row("b.clj"), suite_row("c.clj", status="CLOJURE_RUN_FAIL")))
        text = CHECK.jvm_reference_csv(rows, changed={"b.clj"})
        self.assertEqual(list(CHECK.parse_suite_csv(text)), ["a.clj"])
        self.assertEqual(text.splitlines()[1], suite_row("a.clj"))

    def test_http_rounds_take_production_jvm_rows(self):
        candidate = http_csv(http_row("native", 32, 1, 900), http_row("jvm-512", 32, 1, 1))
        reference = CHECK.parse_http_csv(http_csv(http_row("native", 32, 1, 800),
                                                  http_row("jvm-512", 32, 1, 400),
                                                  http_row("jvm-512", 8, 1, 300)))
        merged = CHECK.parse_http_csv(CHECK.merge_http_jvm(candidate, reference))
        self.assertEqual([(r["config"], r["concurrency"], r["goodput"]) for r in merged],
                         [("native", "32", "900"), ("jvm-512", "32", "400"),
                          ("jvm-512", "8", "300")])

    def test_production_rows_without_a_connection_mode_are_keep_alive(self):
        header = "connection_mode," + HTTP_HEADER
        candidate = f"{header}\nkeep-alive,{http_row('native', 32, 1, 900)}\n"
        reference = CHECK.parse_http_csv(http_csv(http_row("jvm-512", 32, 1, 400)))
        merged = CHECK.merge_http_jvm(candidate, reference).splitlines()
        self.assertEqual(merged[0], header)
        self.assertEqual(merged[2], f"keep-alive,{http_row('jvm-512', 32, 1, 400)}")


class ExercismJudgment(unittest.TestCase):
    def test_pass_to_fail_is_a_regression_and_fail_to_pass_an_improvement(self):
        reference = CHECK.parse_exercism_tsv(exercism_tsv(
            exercism_row("a"), exercism_row("b", "FAIL", "missing-core-function", "x")))
        candidate = CHECK.parse_exercism_tsv(exercism_tsv(
            exercism_row("a", "FAIL", "compiler-other", "boom"), exercism_row("b")))
        findings = CHECK.judge_exercism("references", reference, candidate)
        self.assertEqual(kinds(findings), [("improvement", "b", "status"),
                                           ("regression", "a", "status")])
        regression = next(f for f in findings if f.kind == "regression")
        self.assertEqual(regression.scope, "exercism/references")
        self.assertIn("boom", regression.note)

    def test_equal_reports_have_no_finding(self):
        rows = CHECK.parse_exercism_tsv(exercism_tsv(exercism_row("a"), exercism_row("b", "FAIL")))
        self.assertEqual(CHECK.judge_exercism("all", rows, rows), [])

    def test_missing_and_new_cases(self):
        reference = CHECK.parse_exercism_tsv(exercism_tsv(exercism_row("a"), exercism_row("b")))
        candidate = CHECK.parse_exercism_tsv(exercism_tsv(exercism_row("b"), exercism_row("c")))
        self.assertEqual(kinds(CHECK.judge_exercism("all", reference, candidate)),
                         [("failure", "a", "missing"), ("new", "c", "case")])

    def test_another_upstream_checkout_is_a_warning_without_case_judgment(self):
        reference = CHECK.parse_exercism_tsv(exercism_tsv(exercism_row("a", upstream="u1")))
        candidate = CHECK.parse_exercism_tsv(exercism_tsv(exercism_row("a", "FAIL", upstream="u2")))
        self.assertEqual(kinds(CHECK.judge_exercism("all", reference, candidate)),
                         [("warning", "TOTAL", "upstream")])

    def test_unexpected_schema_is_rejected(self):
        with self.assertRaises(CHECK.CheckError):
            CHECK.parse_exercism_tsv("case\tstatus\na\tPASS\n")

    def test_summary_table_counts_and_compares_passes(self):
        reference = {"references": CHECK.parse_exercism_tsv(exercism_tsv(exercism_row("a")))}
        candidate = {"references": CHECK.parse_exercism_tsv(exercism_tsv(
            exercism_row("a"), exercism_row("b"), exercism_row("c", "FAIL", "missing-arity")))}
        table = CHECK.exercism_table(reference, candidate)
        self.assertEqual(table[0], "| Escopo | PASS | FAIL | Total | PASS prod | Δ PASS |")
        self.assertEqual(table[2], "| references | 2 | 1 | 3 | 1 | +1 |")

    def test_blockers_are_counted_per_category(self):
        candidate = {"all": CHECK.parse_exercism_tsv(exercism_tsv(
            exercism_row("a", "FAIL", "missing-arity"), exercism_row("b", "FAIL", "missing-arity"),
            exercism_row("c", "FAIL", "compiler-other"), exercism_row("d")))}
        self.assertEqual(CHECK.exercism_blockers(candidate)[2:],
                         ["| all | missing-arity | 2 |", "| all | compiler-other | 1 |"])


class ConsoleOutput(unittest.TestCase):
    def test_every_line_starts_with_a_timestamp(self):
        lines = CHECK.Console(color=False).format("a\nb")
        self.assertEqual(len(lines), 2)
        for line in lines:
            self.assertRegex(line, TIMESTAMP)

    def test_status_colors_only_when_enabled(self):
        self.assertEqual(CHECK.Console(color=False).paint("ok", "ok"), "ok")
        self.assertEqual(CHECK.Console(color=True).paint("ok", "ok"), "\033[32mok\033[0m")
        self.assertIn("\033[1;31m", CHECK.Console(color=True).paint("FALHOU", "failure"))

    def test_color_mode_honors_flags_terminal_and_environment(self):
        self.assertTrue(CHECK.color_enabled("always", False, {"NO_COLOR": "1"}))
        self.assertFalse(CHECK.color_enabled("never", True, {}))
        self.assertTrue(CHECK.color_enabled("auto", True, {}))
        self.assertFalse(CHECK.color_enabled("auto", True, {"NO_COLOR": "1"}))
        self.assertFalse(CHECK.color_enabled("auto", False, {}))
        self.assertTrue(CHECK.color_enabled("auto", False, {"FORCE_COLOR": "1"}))

    def test_verdict_style_follows_its_severity(self):
        self.assertEqual(CHECK.VERDICT_STYLES["APROVADO"], "ok")
        self.assertEqual(CHECK.VERDICT_STYLES["REGRESSAO"], "failure")
        self.assertEqual(CHECK.VERDICT_STYLES["INCONCLUSIVO"], "warning")


class Verdict(unittest.TestCase):
    def finding(self, kind):
        """A finding of `kind`."""
        return CHECK.Finding(kind, "cormen", "a.clj", "native_wall_time_s", 1.0, 2.0, "")

    def test_precedence(self):
        self.assertEqual(CHECK.decide([], [], []), "APROVADO")
        self.assertEqual(CHECK.decide([self.finding("improvement"), self.finding("warning")],
                                      [], []), "APROVADO")
        self.assertEqual(CHECK.decide([self.finding("regression")], [], []), "REGRESSAO")
        self.assertEqual(CHECK.decide([self.finding("regression")], ["cpu"], []),
                         "INCONCLUSIVO")
        self.assertEqual(CHECK.decide([], ["cpu"], ["quality"]), "FALHA")
        self.assertEqual(CHECK.decide([self.finding("failure")], [], []), "FALHA")

    def test_exit_codes_are_distinct(self):
        codes = {CHECK.EXIT_CODES[v] for v in ("APROVADO", "REGRESSAO", "FALHA", "INCONCLUSIVO")}
        self.assertEqual(len(codes), 4)
        self.assertEqual(CHECK.EXIT_CODES["APROVADO"], 0)


class Environment(unittest.TestCase):
    def test_mismatches_list_the_differing_keys_only(self):
        reference = {"cpu": "Ryzen", "kernel": "k1", "java": "21", "scale": 25, "governor": "performance"}
        candidate = dict(reference, kernel="k2", governor="powersave")
        self.assertEqual(CHECK.environment_mismatches(reference, candidate),
                         ["governor: performance -> powersave", "kernel: k1 -> k2"])

    def test_missing_reference_keys_are_ignored(self):
        self.assertEqual(CHECK.environment_mismatches({"cpu": "Ryzen"}, {"cpu": "Ryzen", "java": "21"}), [])


class Aggregation(unittest.TestCase):
    def test_median_of_rounds_per_case(self):
        rounds = [CHECK.parse_suite_csv(suite_csv(suite_row("a.clj", wall=w))) for w in (3.0, 1.0, 2.0)]
        merged = CHECK.median_rounds(rounds)
        self.assertEqual(float(merged["a.clj"]["native_wall_time_s"]), 2.0)

    def test_rounds_with_different_cases_are_rejected(self):
        rounds = [CHECK.parse_suite_csv(suite_csv(suite_row("a.clj"))),
                  CHECK.parse_suite_csv(suite_csv(suite_row("b.clj")))]
        with self.assertRaises(CHECK.CheckError):
            CHECK.median_rounds(rounds)


class TotalsTables(unittest.TestCase):
    DATA = {"cracking": {"wall": [1.5, 20.25], "cpu": [1.4, 40.0], "memory": [4.0, 100.5]},
            "cormen": {"wall": [11.0, 16.0], "cpu": [11.0, 31.0], "memory": [5.7, 271.0]},
            "exercism": {"wall": [14.0, 8.0], "cpu": [14.0, 12.0], "memory": [5.3, 427.2]}}

    def test_english_rows_are_rewritten(self):
        text = "x\n| Cracking | 3.92 / 22.95 s | 3.84 / 48.60 s | 4.9 / 117.9 MiB |\ny\n"
        updated = CHECK.update_totals_rows(text, self.DATA, decimal=".")
        self.assertIn("| Cracking | 1.50 / 20.25 s | 1.40 / 40.00 s | 4.0 / 100.5 MiB |", updated)
        self.assertTrue(updated.startswith("x\n") and updated.endswith("y\n"))

    def test_portuguese_rows_use_decimal_comma(self):
        text = "| Cormen/CLRS | 11,42 / 16,64 s | 11,34 / 31,25 s | 5,7 / 271,0 MiB |\n"
        updated = CHECK.update_totals_rows(text, self.DATA, decimal=",")
        self.assertEqual(updated, "| Cormen/CLRS | 11,00 / 16,00 s | 11,00 / 31,00 s | 5,7 / 271,0 MiB |\n")

    def test_page_data_is_parsed_from_the_generated_script(self):
        script = ("// Generated by scripts/render-benchmark-page-data.sh. Do not edit.\n"
                  "window.benchmarkPageData = {\n" + json.dumps(self.DATA)[1:-1] + "\n};\n")
        self.assertEqual(CHECK.parse_page_data(script), self.DATA)


def artifact_row(benchmark, digest, round_label="round-01", suite="cracking",
                 retention="retained", compiler="c" * 64):
    """One measured-executable manifest row with every column of the runner."""
    values = {column: "x" for column in CHECK.ARTIFACT_COLUMNS}
    values.update(round=round_label, suite=suite, benchmark=benchmark, elf_sha256=digest,
                  retention=retention, compiler_sha256=compiler)
    return values


class MeasuredExecutables(unittest.TestCase):
    """The retained ELFs must prove which bytes produced every measured case (#657)."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.store = Path(self.tmp.name)
        (self.store / "elf").mkdir()
        self.elf = b"\x7fELF measured"
        self.digest = hashlib.sha256(self.elf).hexdigest()
        (self.store / "elf" / self.digest).write_bytes(self.elf)
        self.measured = {("round-01", "cracking"): ["a.clj", "b.clj"]}

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, *rows, columns=None):
        """Write the artifact manifest with `rows`."""
        columns = columns or CHECK.ARTIFACT_COLUMNS
        lines = ["\t".join(columns), *("\t".join(row[c] for c in columns) for row in rows)]
        (self.store / "manifest.tsv").write_text("\n".join(lines) + "\n")

    def verify(self):
        """Verify the fixture artifact store."""
        return CHECK.verify_artifacts(self.store, self.measured, "c" * 64)

    def test_complete_manifest_summarizes_the_retained_bytes(self):
        self.write(artifact_row("a.clj", self.digest),
                   artifact_row("b.clj", self.digest, retention="deduplicated"))
        summary = self.verify()
        self.assertEqual((summary["rows"], summary["unique_executables"], summary["bytes"],
                          summary["omitted"]), (2, 1, len(self.elf), 0))
        self.assertEqual(summary["manifest_sha256"],
                         hashlib.sha256((self.store / "manifest.tsv").read_bytes()).hexdigest())

    def test_a_measured_case_without_a_row_is_rejected(self):
        self.write(artifact_row("a.clj", self.digest))
        with self.assertRaisesRegex(CHECK.CheckError, "b.clj"):
            self.verify()

    def test_a_missing_or_corrupt_executable_is_rejected(self):
        self.write(artifact_row("a.clj", self.digest), artifact_row("b.clj", "f" * 64))
        with self.assertRaisesRegex(CHECK.CheckError, "ausente"):
            self.verify()
        (self.store / "elf" / self.digest).write_bytes(b"outro")
        self.write(artifact_row("a.clj", self.digest), artifact_row("b.clj", self.digest))
        with self.assertRaisesRegex(CHECK.CheckError, "corrompido"):
            self.verify()

    def test_mismatched_metadata_is_rejected(self):
        self.write(artifact_row("a.clj", self.digest),
                   artifact_row("b.clj", self.digest, compiler="d" * 64))
        with self.assertRaisesRegex(CHECK.CheckError, "compilador"):
            self.verify()
        self.write(artifact_row("a.clj", self.digest), artifact_row("a.clj", self.digest),
                   artifact_row("b.clj", self.digest))
        with self.assertRaisesRegex(CHECK.CheckError, "repetid"):
            self.verify()
        self.write(artifact_row("a.clj", self.digest), artifact_row("b.clj", self.digest),
                   columns=CHECK.ARTIFACT_COLUMNS[:-1])
        with self.assertRaisesRegex(CHECK.CheckError, "colunas"):
            self.verify()
        (self.store / "manifest.tsv").unlink()
        with self.assertRaisesRegex(CHECK.CheckError, "manifesto"):
            self.verify()

    def test_budget_omissions_are_counted_not_rejected(self):
        self.write(artifact_row("a.clj", self.digest),
                   artifact_row("b.clj", "e" * 64, retention="omitted-budget"))
        self.assertEqual(self.verify()["omitted"], 1)


class Orchestration(unittest.TestCase):
    """Runs the CLI against a fake `make` and a reference directory, without Git history."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.log = self.root / "calls"
        fake = self.root / "make"
        fake.write_text(
            "#!/usr/bin/env bash\n"
            'printf "%s\\n" "$*" >> "$FAKE_LOG"\n'
            'if [[ "$1" = "$FAKE_FAIL" ]]; then echo boom; exit 1; fi\n'
            'for a in "$@"; do case "$a" in *_COMPARISON_CSV=*) cp "$FAKE_CSV" "${a#*=}"\n'
            '  if [[ -n "${CLJN_BENCHMARK_ARTIFACT_DIR:-}" && -z "${FAKE_NO_ARTIFACTS:-}" ]]; then\n'
            '    suite=${a%%_COMPARISON_CSV=*}; source "$FAKE_ARTIFACTS_LIB"\n'
            '    artifact_init "$PRE_RELEASE_COMPILER" "${suite,,}" extreme 25 "" none none\n'
            '    artifact_capture a.clj "$FAKE_ELF" "$FAKE_ELF" "$FAKE_ELF" clojure-native build\n'
            '  fi;; esac; done\n')
        fake.chmod(0o755)
        self.fake_make = fake
        exercism = self.root / "compile-all.sh"
        exercism.write_text(
            "#!/usr/bin/env bash\n"
            'while (($#)); do case "$1" in --scope) scope=$2;; --report) report=$2;; esac; shift 2; done\n'
            'printf "%s\\n" "exercism $scope" >> "$FAKE_LOG"\n'
            'cp "$FAKE_TSV" "$report"\n'
            'echo "PASS  a"\n')
        exercism.chmod(0o755)
        self.exercism = exercism
        self.tsv = self.root / "exercism.tsv"
        self.tsv.write_text(exercism_tsv(exercism_row("a")))
        self.elf = self.root / "app"
        self.elf.write_text("#!/bin/sh\necho 42\n")
        self.compiler = self.root / "clojure-native"
        self.compiler.write_text("#!/bin/sh\n")
        self.csv = self.root / "case.csv"
        self.csv.write_text(suite_csv(suite_row("a.clj")))
        self.reference = self.root / "reference"
        for path in [*(CHECK.PUBLISHED_CSV.format(suite=s) for s in CHECK.SUITES), CHECK.METADATA_PATH]:
            (self.reference / path).parent.mkdir(parents=True, exist_ok=True)
            (self.reference / path).write_text((ROOT / path).read_text())
        for path in CHECK.EXERCISM_REPORTS.values():
            (self.reference / path).parent.mkdir(parents=True, exist_ok=True)
            (self.reference / path).write_text(exercism_tsv(exercism_row("a")))

    def tearDown(self):
        self.tmp.cleanup()

    def run_cli(self, *args, fail="", artifacts=True):
        """Run pre-release-check.py with a fake make in the fixture environment."""
        env = {"PATH": "/usr/bin:/bin", "FAKE_LOG": str(self.log), "FAKE_FAIL": fail,
               "FAKE_CSV": str(self.csv), "FAKE_TSV": str(self.tsv), "HOME": str(self.root),
               "PRE_RELEASE_EXERCISM_SCRIPT": str(self.exercism), "FAKE_ELF": str(self.elf),
               "FAKE_ARTIFACTS_LIB": str(ROOT / "benchmarks/cracking/artifacts.sh"),
               "PRE_RELEASE_COMPILER": str(self.compiler)}
        if not artifacts:
            env["FAKE_NO_ARTIFACTS"] = "1"
        return subprocess.run(
            [sys.executable, str(ROOT / "scripts/pre-release-check.py"), "--make", str(self.fake_make),
             "--work-dir", str(self.root / "work"), "--no-memory-limit",
             "--reference", str(self.reference), *args],
            cwd=ROOT, env=env, capture_output=True, text=True, check=False)

    def test_a_failing_test_stage_stops_before_measurement(self):
        result = self.run_cli("--rounds", "1", "--skip-http", "--no-publish", fail="compatibility")
        self.assertEqual(result.returncode, CHECK.EXIT_CODES["FALHA"], result.stdout + result.stderr)
        calls = self.log.read_text().splitlines()
        self.assertEqual(calls, ["quality", "test-runtime-sanitize", "compatibility"])
        self.assertIn("boom", result.stdout)
        self.assertTrue((self.root / "work/verdict.json").is_file())

    def test_parallel_checks_failure_blocks_measurement(self):
        result = self.run_cli("--check-jobs", "3", "--rounds", "1", "--skip-http",
                              "--no-publish", fail="compatibility")
        self.assertEqual(result.returncode, CHECK.EXIT_CODES["FALHA"], result.stderr)
        calls = self.log.read_text().splitlines()
        self.assertIn("compatibility", calls)
        self.assertFalse(any(call.startswith("benchmarks-compare") for call in calls))

    def test_pinned_round_retains_every_suite_and_blocks_publication(self):
        cpus = sorted(os.sched_getaffinity(0))[:2]
        result = self.run_cli("--benchmark-cpus", ",".join(map(str, cpus)),
                              "--check-jobs", "3", "--rounds", "1", "--skip-http",
                              "--force-publish")
        state = json.loads((self.root / "work/state.json").read_text())
        self.assertEqual(state["failed"], [], result.stdout + result.stderr)
        self.assertEqual(state["benchmark_cpus"], cpus)
        self.assertEqual(state["artifacts"]["rows"], len(CHECK.SUITES))
        self.assertIn("publicação exige o perfil serial", result.stdout)
        calls = self.log.read_text().splitlines()
        first_measurement = next(i for i, call in enumerate(calls)
                                 if call.startswith("-o release benchmarks-compare-"))
        self.assertIn("-o release benchmarks-cormen", calls[:first_measurement])
        self.assertIn("exercism all", calls[:first_measurement])

    def test_stages_run_in_order_and_measure_every_round(self):
        self.run_cli("--rounds", "2", "--skip-http", "--no-publish")
        calls = self.log.read_text().splitlines()
        self.assertEqual(calls[:6], ["quality", "test-runtime-sanitize", "compatibility",
                                     "runtime-modules-check", "benchmarks", "release"])
        compares = [c for c in calls if c.startswith("benchmarks-compare ")]
        self.assertEqual(len(compares), 2)
        self.assertTrue((self.root / "work/round-02/cormen.csv").is_file())
        self.assertTrue((self.root / "work/report.md").is_file())

    def test_rounds_reuse_production_jvm_measurements_by_default(self):
        self.run_cli("--rounds", "1", "--skip-http", "--no-publish", "--skip-exercism")
        compare = next(c for c in self.log.read_text().splitlines()
                       if c.startswith("benchmarks-compare "))
        for suite in CHECK.SUITES:
            path = self.root / "work" / "jvm-reference" / f"{suite}.csv"
            self.assertIn(f"{suite.upper()}_COMPARE_ARGS=--jvm-reference {path}", compare)
            self.assertTrue(CHECK.parse_suite_csv(path.read_text()))
        state = json.loads((self.root / "work/state.json").read_text())
        self.assertEqual(state["jvm"]["mode"], "reference")
        # The fixture case is absent from production, so every suite measures it on the JVM.
        self.assertEqual(state["jvm"]["measured"], {suite: ["a.clj"] for suite in CHECK.SUITES})
        self.assertIn("JVM: reaproveitada de prod", (self.root / "work/report.md").read_text())

    def test_measure_jvm_runs_the_jvm_in_every_round(self):
        self.run_cli("--rounds", "1", "--skip-http", "--no-publish", "--skip-exercism",
                     "--measure-jvm")
        calls = self.log.read_text().splitlines()
        self.assertFalse(any("_COMPARE_ARGS=" in call for call in calls))
        state = json.loads((self.root / "work/state.json").read_text())
        self.assertEqual(state["jvm"], {"mode": "measured"})
        self.assertIn("JVM: medida nesta execução", (self.root / "work/report.md").read_text())

    def test_every_round_retains_its_measured_executables(self):
        self.run_cli("--rounds", "2", "--skip-http", "--no-publish", "--skip-exercism")
        manifest = (self.root / "work/artifacts/manifest.tsv").read_text().splitlines()
        rounds = sorted({line.split("\t")[0] for line in manifest[1:]})
        self.assertEqual((len(manifest) - 1, rounds), (6, ["round-01", "round-02"]))
        state = json.loads((self.root / "work/state.json").read_text())
        self.assertEqual(state["failed"], [])
        self.assertEqual((state["artifacts"]["rows"], state["artifacts"]["unique_executables"]),
                         (6, 1))
        self.assertIn("## Executáveis medidos", (self.root / "work/report.md").read_text())

    def test_a_round_without_retained_executables_fails(self):
        result = self.run_cli("--rounds", "1", "--skip-http", "--no-publish", "--skip-exercism",
                              artifacts=False)
        self.assertEqual(result.returncode, CHECK.EXIT_CODES["FALHA"], result.stdout)
        state = json.loads((self.root / "work/state.json").read_text())
        self.assertEqual(state["failed"], ["artifacts"])
        self.assertIn("manifesto", result.stdout)

    def test_exercism_scopes_run_after_release_and_enter_the_report(self):
        result = self.run_cli("--rounds", "1", "--skip-http", "--no-publish")
        calls = self.log.read_text().splitlines()
        release = calls.index("release")
        self.assertEqual(calls[release + 1:release + 4],
                         ["exercism references", "exercism concepts", "exercism all"])
        self.assertTrue(calls[release + 4].startswith("benchmarks-compare "))
        report = (self.root / "work/report.md").read_text()
        self.assertIn("## Compatibilidade Exercism", report)
        self.assertIn("| references | 1 | 0 | 1 | 1 | +0 |", report)
        self.assertIn("| a | PASS |", report)
        self.assertIn("| references | 1 | 0 | 1 | 1 | +0 |", result.stdout)

    def test_skip_exercism_omits_the_scopes(self):
        self.run_cli("--rounds", "1", "--skip-http", "--no-publish", "--skip-exercism")
        self.assertFalse(any(c.startswith("exercism") for c in self.log.read_text().splitlines()))

    def test_console_and_stage_logs_are_timestamped_without_color_off_a_terminal(self):
        result = self.run_cli("--rounds", "1", "--skip-http", "--no-publish", fail="compatibility")
        self.assertNotIn("\033[", result.stdout)
        for line in result.stdout.splitlines():
            if line:
                self.assertRegex(line, TIMESTAMP)
        log = (self.root / "work/logs/03-compatibility.log").read_text().splitlines()
        self.assertTrue(log)
        for line in log:
            self.assertRegex(line, TIMESTAMP)

    def test_color_always_paints_the_stage_status(self):
        result = self.run_cli("--rounds", "1", "--skip-http", "--no-publish", "--color", "always",
                              fail="compatibility")
        self.assertIn("\033[32mok", result.stdout)
        self.assertIn("\033[1;31mFALHOU", result.stdout)


if __name__ == "__main__":
    unittest.main()
