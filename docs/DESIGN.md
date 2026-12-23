# PlasmaTop design

## Problem and goal

PlasmaTop replaced a shell script that repeatedly started processes for every sensor and render. That design cost roughly 2 W on the original machine. The current system keeps hardware inventory, metric samples, histories, formatting, and owner state behind one current-thread Tokio daemon shell. Plasma receives ready-to-display HTML rather than owning sensor logic or another polling clock.

Compatibility drives the shape: the Rust backend preserves the config, CLI, sensor formulas, rendering, and graceful absence behavior. The applet talks to the daemon over the session bus ([ADR 0003](adr/0003-applet-protocol-over-session-dbus.md)).

## Repository architecture

```text
src/
  lib.rs, cli.rs             command parsing and dispatch
  daemon.rs                  lifecycle, reload, poll, publish, shutdown
  diagnostics.rs             render, probe, profiling, list-items
  adapters.rs, adapters/     host clock, owned async I/O services, applet bus service
  domain/                    forms, metrics, tokens, readings, state, boundaries
  config/                    typed TOML, merges, assets, geometry
  sensors/                   discovery, one-attempt reads, and owner state
  render/                    cells, dispatch, formatter, mono layout, pages, chart
  fs_atomic.rs               atomic file replacement

plasmoid/                    Plasma display/interaction boundary
config/, style/, lang/       shipped data and presentation assets
service/, packaging/         native Rust runtime installation
tests/                      integration tests, fixtures, and fixed snapshots
```

`lib.rs` is the process composition root. `daemon.rs` owns the runtime loop; feature modules own their rules and state. Host effects cross explicit traits in `domain/boundary.rs`, with production implementations in `adapters.rs` and deterministic fakes under `test_support/`.

## Applet protocol

The production daemon owns `com.github.bogdan_d.PlasmaTop` on the session bus and serves `com.github.bogdan_d.PlasmaTop1` at `/com/github/bogdan_d/PlasmaTop`. The trailing `1` is the protocol version.

```text
properties  PanelHtml s, TooltipHtml s, Page u, PageCount u
methods     StepPage(i delta)          +1 or -1, wraps; no-op with one page
            Present(t instance)        lease (sender, instance)
            Dismiss(t instance)        unknown lease is a no-op
            SetGeometry(d usable_px, d glyph_advance, b vertical, d tooltip_advance)
```

HTML properties change only when published bytes change; `TooltipHtml` changes only while presented. `Page` and `PageCount` are announced together, independently of HTML, and `Page` is clamped below `PageCount`. Arguments out of range return `InvalidArgs` and change nothing. The adapter in `src/adapters/applet.rs` dispatches calls in receive order onto a bounded channel that the daemon loop selects on; a full channel holds calls back instead of dropping them. Client disconnects arrive as `ClientGone`; the daemon's own connection loss clears every lease, reconnects with backoff, and reacquires the name without replacement. A second daemon fails at startup, and diagnostics never export the interface.

Page, leases, and geometry live in daemon memory. Accepted geometry is also written to `~/.cache/plasma-top/geom`, which cold start, `render`, and `probe` read so the first paint is width-fitted. The daemon watches config, style, theme, and Plasma config directories with nonblocking inotify, debounces each logical source for 50 ms, and rescans and re-arms after overflow, ignored watches, or directory recreation; there is no periodic file polling fallback.

The applet's `Properties` binding receives pushed values in-process, and it calls methods with `SessionBus.asyncCall` and explicit signatures. It measures panel geometry and sends it only when every measurement is positive. `display.poll_interval` remains the system's only display cadence.

## Config and assets

Rust parses TOML with `toml` and `serde` into a typed `Config`. Unknown TOML keys remain harmless, while invalid field types produce contextual errors. Reload keeps the last good config rather than replacing live output with a partial state.

Layers apply in this order:

1. shipped or user `config.toml` defaults;
2. the `machines.toml` block selected by DMI detection;
3. horizontal or vertical panel override;
4. live geometry auto-fit.

Surface sections support replacement plus `items_add`, `items_remove`, and `order_add`. Unknown item tokens and tokens placed on an unsupported surface are dropped with warnings. Colors stay in CSS, glyphs in `style/icons.toml`, labels in `lang/*.toml`; config contains behavior and data only.

Styles and config hot-reload. Plasma theme changes and new applet geometry also re-resolve output without restarting the daemon.

## Metric × form model

An item is a validated `metric[:form]` token, not a flat implementation name.

- `domain/metric.rs` defines what a metric means, its hardware gate, supported forms, capabilities, and surfaces.
- `domain/form.rs` defines presentation forms and surface eligibility.
- `domain/item.rs` validates tokens.
- `domain/registry.rs` derives capabilities and placement.
- `render/registry.rs` and `render/formatter.rs` select rendered rows.

Real placement is the intersection of metric and form surfaces. The current demand set is derived from the final configured panel and tooltip items, notification requirements, configured graph history, and selected-page work. A new form does not create a second sensor implementation.

## Readings and state

`HardwareInventory` contains the latest discovered paths, devices, and feature flags and is owned by discovery in `src/sensors/discovery.rs`. `DisplaySnapshot` retains the latest independently captured metric samples for publication. CPU, memory, network, disk, process, power, NVIDIA, Intel GPU, external-file, and GPU-history state live in independent bounded owner loops. Each matching sensor module owns its cache reconciliation and source invalidation rules. `src/sensors/coordinator.rs` provides only short-lived borrowed `OwnerRefs`; it owns no domain state. `src/scheduler/` owns deterministic cadence, demand, deadlines, backoff, coalescing, generations, cancellation acknowledgement, and lifecycle policy, while `src/sensors/scheduled.rs` executes one cadence-free attempt for the matching owner. Cancellation retains the owner reservation until the executor acknowledges it, and every queued start is revalidated immediately before I/O. Notification latches remain separate in `src/domain/state.rs`.

Each independently captured value can be represented as a `MetricSample` with its own monotonic capture time, so sample age is not inferred from `DisplaySnapshot::assembled_at`. Owner completions apply only their owned fields after ticket, generation, source, and run-order checks. Publication is an independent scheduler action rather than the end of a collection barrier.

Sensor modules read explicit `/proc` and `/sys` roots and use injected command, typed D-Bus, clock, notification, and HID boundaries. Missing hardware, unavailable services, malformed files, command failures, and permission errors degrade to absent readings where the compatibility contract requires it; one failed sensor must not block later families.

Production orchestration runs on a manually built current-thread Tokio shell with bounded per-owner and completion channels. One explicitly bounded blocking lane isolates process scans, `statvfs`, HID, NVML, graph rasterization, and synchronous command/D-Bus client waits from publication deadlines. The bounded command service runs at most two process groups, drains both pipes concurrently, deterministically retains at most 1 MiB of combined output, and kills and reaps groups on timeout or shutdown. Persistent bounded zbus system/session services provide typed UPower/UDisks requests, desktop notifications, UPower change events, and logind sleep events; the old `busctl`/`notify-send` production transports no longer exist.

## Rendering

The formatter produces `Cell`, `Row`, and `Block` values. Item identity survives to CSS as `.item-<metric>.form-<form>`. Rust assigns semantic `.good`/`.warn`/`.crit`/`.active` classes; CSS owns their colors.

`render/mono.rs` reduces row shapes to five layout plans and aligns columns with monospace `&nbsp;` padding. Rendered panel and tooltip paths must remain table-free: Qt Quick RichText table layout caused severe plasmashell CPU use. See [LAYOUT.md](LAYOUT.md) and [PERFORMANCE.md](PERFORMANCE.md).

Tooltip width is derived from the main page rendered against bounded, maxed readings and floored by `TOOLTIP_WIDTH_FLOOR`. Deep-dive pages and graph PNGs use that width so page changes do not resize the popup. Any new volatile string or width-driving value needs an explicit bound and canonical-width coverage.

Graphs are raster PNGs built in `render/chart.rs` with a small pure-Rust pixel pipeline and `miniz_oxide`; Qt RichText receives a data URI. SVG is avoided because it has crashed plasmashell on this path.

## Tooltip pages

`pages.order` lists the tooltip pages in wheel order: `main` (the full stats view), `processes`, `cpu_cores`, `connections`, `fastfetch`, and `graphs`. The main page is always present and comes first unless the order places it. The daemon starts on the first page, and a config reload keeps the selected page while it still exists. Only the selected page body is built. Commands, process scans, and chart rasterization therefore cost nothing while another page is selected.

A wheel gesture calls `StepPage`; middle-click runs `plasma-top click`. Hover, pinning, and planar/full representation call `Present` and `Dismiss` with the plasmoid id; any live lease means the tooltip is presented. Page steps and lease changes wake the daemon loop at once, change demand, and republish only the tooltip without running unrelated jobs. Presentation shows the applet's retained tooltip text immediately, then permits one bounded activation refresh. While that refresh, or a newly selected page's jobs, are pending, the daemon publishes no tooltip; the completion or the 100 ms timeout publishes it, so the applet never shows a page whose body is still being built. Presenting an existing lease again requests one more refresh without toggling presentation. Dismissal stops tooltip builds and writes immediately while a one-second work-only grace avoids cancelling page jobs during brief hover gaps; after the grace, tooltip-only demand and disposable page work stop. Multiple instances aggregate safely because one remaining live lease keeps presentation active.

The daemon and loaded QML must come from the same package version; a mismatched interface fails visibly in the plasmashell log. Upgrades leave the old daemon and old loaded QML running until logout; the next login activates both new versions together. Restarting only one side during this window is unsupported.

## Daemon lifecycle

Startup resolves config/assets, acquires the bus name, announces the page selection, synchronously seeds bounded local `/proc` and `/sys` inventory, initializes the scheduler from that real inventory, and immediately dispatches panel-demand jobs. Command and D-Bus inventory discovery proceeds progressively after first paint only for demanded hardware families. First panel publication occurs when required startup jobs finish or the scheduler's 200 ms deadline is observed; real panel blockers are never replaced by synthetic completions. The normal loop then:

1. converts config, inventory, file, applet request, time, and lifecycle changes into typed scheduler events;
2. executes emitted start actions one at a time and feeds typed capture, baseline, absence, or failure completions back;
3. evaluates notifications only for accepted notification-eligible captures after first panel publication, independently of an aggregate counter's completion classification;
4. assembles retained samples and renders only when the scheduler emits a publication action;
5. publishes changed panel and tooltip bytes independently as bus properties;
6. sleeps until the next scheduler deadline, applet request, inotify event, I/O completion, or lifecycle signal.

SIGINT and SIGTERM are received by the Tokio shell. UPower changes coalesce into demanded battery and inventory refresh triggers. logind `PrepareForSleep(true)` sends scheduler `Suspend`; the matching false event sends `Resume`, which resets counter baselines and reconciles volatile inventory before dispatch resumes. Shutdown releases the bus name and gives I/O services at most 500 ms to cancel commands, kill process groups, and reject pending work. It joins only a finished I/O shell; an over-budget shell is abandoned for process exit and reported as a critical shutdown timeout. The service remains a normal user unit with restart-on-failure.

## Dependencies and verification

Production dependencies are reviewed in `DEPENDENCIES.md`. The crate denies unsafe production code, `unwrap`, `expect`, `todo`, and `unimplemented`. Optional NVML support is feature-gated and falls back non-fatally to `nvidia-smi`.

Rust tests cover domain rules, config, rendering, sensors, adapter traces, the applet bus service on a private bus, daemon lifecycle, CLI processes, packaging, and applet integration. Fixed compatibility corpora live with those tests. Full commands live in [DEVELOPMENT.md](DEVELOPMENT.md). Deferred work lives in [`.scratch/`](../.scratch/).
