# ADR 0004 · Host logging and performance instrumentation

Status — Proposed. Researched on 2026-11-29.

## Recommendation

Start Dawn with structured `tracing` events and spans, configured by `tracing-subscriber` in the executables. Put host diagnostics on stderr and use the guest stdout or console stream for guest output. Record operation duration and a bounded exit summary from the start. Choose runtime metrics and an exporter when there is a long-lived process to own aggregation. Use Criterion for pure Rust benchmarks and Linux `perf` on native KVM for whole-run CPU and resource measurements.

## Library comparison

| Area | Options and fit for Apsis |
| --- | --- |
| Structured diagnostics | **`tracing` + `tracing-subscriber`** provide typed fields, nested spans, runtime filters and text or JSON output. A span can carry one run's context across setup and execution within a process. The supervisor and worker must explicitly share a correlation ID. [tracing](https://docs.rs/tracing/0.1.44/tracing/) · [Subscriber formatting](https://docs.rs/tracing-subscriber/0.3.23/tracing_subscriber/fmt/) |
| Simpler logging | `log` + `env_logger` give an inexpensive facade, environment filtering and stderr output. The `log` facade also supports structured key-value fields, but Apsis would add its own operation/span model. `slog` has contextual structured logging and composable drains. Keeping one `tracing` API avoids running two logging stacks. [log](https://docs.rs/log/latest/log/) · [env_logger](https://docs.rs/env_logger/latest/env_logger/) · [slog](https://docs.rs/slog/latest/slog/) |
| Log destinations | `tracing-appender` offers a bounded off-thread writer with a configurable drop policy and a drop counter. It needs a live guard to flush and cannot recover queued records from a killed worker. `tracing-journald` preserves structured fields for an eventual systemd service. Start with coarse events written to stderr and evaluate buffering with the daemon. [Appender](https://docs.rs/tracing-appender/latest/tracing_appender/non_blocking/) · [journald layer](https://docs.rs/tracing-journald/latest/tracing_journald/) |
| Runtime metrics | **`metrics` + `metrics-exporter-prometheus`** are the leading candidate for counters, gauges and histograms with a replaceable recorder. A recorder-only configuration can render snapshots without opening a port. It needs an upkeep schedule once used in a long-running process. `prometheus-client` provides an explicit typed registry and encoding if the daemon commits to Prometheus. [metrics](https://docs.rs/metrics/latest/metrics/) · [Prometheus exporter](https://docs.rs/metrics-exporter-prometheus/latest/metrics_exporter_prometheus/) · [Prometheus client](https://docs.rs/prometheus-client/latest/prometheus_client/) |
| Host and KVM statistics | Sample specific worker PIDs at a low frequency using Linux procfs or evaluate `sysinfo` when portable process sampling is useful. Explore KVM's binary stats fd when the host advertises `KVM_CAP_BINARY_STATS_FD`, and use the returned statistic descriptors for names and units. Leave unsupported data missing. Worker RSS measures host resident memory and has different semantics from configured guest RAM. [procfs process stats](https://man7.org/linux/man-pages/man5/proc_pid_stat.5.html) · [sysinfo](https://docs.rs/sysinfo/latest/sysinfo/) · [KVM UAPI](https://github.com/torvalds/linux/blob/v6.12/include/uapi/linux/kvm.h) |
| Local performance tools | **Criterion.rs** fits parser, memory-range and UART microbenchmarks that measure wall time. Gungraun can use Callgrind for instruction-count regression tests off the KVM path. Use native Linux `perf stat` for whole-run counters and `perf record` or cargo-flamegraph to find hot stacks. Revisit `pprof` for on-demand userspace sampling and `hdrhistogram` if bounded local latency distributions are needed before a metrics recorder exists. [Criterion](https://bheisler.github.io/criterion.rs/book/) · [Gungraun](https://docs.rs/gungraun/latest/gungraun/) · [perf stat](https://man7.org/linux/man-pages/man1/perf-stat.1.html) · [Flamegraph](https://github.com/flamegraph-rs/flamegraph) · [pprof](https://docs.rs/crate/pprof/latest) · [hdrhistogram](https://docs.rs/hdrhistogram/latest/hdrhistogram/) |
| Cross-service telemetry | Revisit OpenTelemetry when the daemon and API need traces across service boundaries or the operator already uses an OTLP collector. Keep collection and export optional for the standalone VMM. [OpenTelemetry Rust](https://opentelemetry.io/docs/languages/rust/) |

## Dawn logging contract

- Initialize the subscriber once in each executable process. Let libraries return typed errors and emit an error at the boundary that owns the outcome. Configure a quiet default of WARN or higher for one-shot commands. Support `RUST_LOG` filtering and explicit JSON output on stderr. Keep parse errors and the guest output contract intact. Add any new CLI options through `clap`.
- Have the supervisor generate a per-run correlation ID and pass it to the worker. Record structured fields such as `run_id`, `role`, `phase`, and typed numeric duration. Report bounded outcome values such as `halted`, `shutdown`, `timeout`, `setup_error`, and `runtime_error`. Use stable event names for worker start, KVM setup, guest entry, timeout, and worker reap, and attach syscall names or errno when available.
- Use a monotonic clock for durations. The worker reports setup and execution timing when it exits normally. The supervisor measures spawn-to-reap and records timeouts after killing and reaping the worker, because SIGKILL can prevent the worker from emitting a final event. Keep stdout for the guest marker or selected output. Update the QEMU harness, which currently combines stdout and stderr, to check those streams independently.
- Keep raw kernel command lines, paths, configuration, guest buffers, and serial text out of default host events. Bound any future console buffer separately. Avoid per-exit formatting and writes in the vCPU loop. Start with fixed reason counters local to the vCPU thread and publish aggregates after execution. Add detailed exit sampling only for an explicit diagnostic mode with bounded output.
- Acceptance in the QEMU lab includes an exact guest stdout marker, valid JSON stderr sharing a run ID across processes, a timeout event emitted by the supervisor, an unsupported-exit error with a distinct stage, and successful teardown. Check that verbose logging remains opt-in and that guest data stays out of the host fields.

## Metrics and baseline

Start with timing and aggregate counters in the Dawn run summary. A short-lived worker's recorder lives in that process. When Orbit has a daemon, send bounded worker snapshots over its control channel and aggregate them in the daemon. Reuse the existing Apogee work for persistent samples, API access, and display. [Host and guest metrics](https://linear.app/jcore-apsis/issue/APS-79/apo-05-implement-host-and-guest-metrics) · [Metrics API and CLI](https://linear.app/jcore-apsis/issue/APS-83/apo-06-expose-metrics-in-api-and-cli)

| Proposed measure | Meaning |
| --- | --- |
| `apsis_guest_runs_total{result}` | Supervisor increments once per completed launch attempt, including startup failure. |
| `apsis_guest_run_duration_seconds{result}` | Histogram from the supervisor's launch attempt through reap or spawn failure. Worker phase timings can be separate. |
| `apsis_kvm_exits_total{reason}` | Aggregate decoded KVM exits by a fixed set of reasons, including `other`. A killed worker can lose a final snapshot. |
| `apsis_worker_rss_bytes` | Sampled resident bytes in the host worker, with exit and missing data represented explicitly in the sampling API. |

Keep run IDs, VM IDs, paths, PIDs, and raw errors out of metric labels. Keep labels such as result and exit reason bounded and use seconds and bytes as base units. Establish histogram buckets against measurements. Measure normal starts and failures separately so faster failure paths do not improve successful boot latency. [Prometheus naming](https://prometheus.io/docs/practices/naming/) · [Prometheus histograms](https://prometheus.io/docs/practices/histograms/)

Use QEMU TCG for behavior checks. Use a native x86_64 Linux/KVM host for performance comparisons. Record the Apsis commit, fixture checksum, hardware, kernel, Rust version and release profile. Compare the same workload with diagnostics off, at the default, and with JSON logging enabled to the intended sink. Repeat and report median and tail wall time, CPU time, exit mix, peak RSS where measured, and log bytes or dropped events. Compare First Light startup overhead separately from the Dawn time-to-userspace marker once that path lands.

A starting native baseline for the current runner includes both the supervisor and worker. Hardware events depend on host PMU access.

```sh
fixture_dir=$(mktemp -d)
fixtures/build-small.sh "$fixture_dir"
cargo build --release --locked -p apsis-vmm
perf stat -r 20 -e task-clock,context-switches,page-faults,cycles,instructions -- \
    target/release/apsis-vmm run-fixture "$fixture_dir/tiny.bin" --memory-mib 64
```

## Research evidence

A disposable Rust 1.100.0 prototype statically linked `tracing` 0.1.44 and `tracing-subscriber` 0.3.23 targeting `x86_64-unknown-linux-gnu`. Both declare MIT and Rust 1.65 support. The prototype produced exact `A\n` stdout under both default and opt-in INFO filtering. The default emitted no success event on stderr, and INFO emitted a parseable JSON stderr event with a typed duration and run correlation field. This verified output routing and toolchain compatibility. Native timing and the integrated worker/timeout checks remain part of the implementation work.

A second Rust 1.100.0 prototype used `metrics` 0.24.6 (MIT) and `metrics-exporter-prometheus` 0.18.3 (MIT AND Apache-2.0). With exporter defaults disabled and only the recorder installed, it rendered an exit counter and a seconds histogram. Both declare Rust 1.71.1 support. This tested recorder-only operation without adding an HTTP listener or estimating hot-path overhead.

[Research review](https://linear.app/jcore-apsis/issue/APS-131/evaluate-logging-metrics-and-profiling-for-apsis) · [Dawn implementation](https://linear.app/jcore-apsis/issue/APS-132/add-structured-logging-to-the-dawn-vmm)
