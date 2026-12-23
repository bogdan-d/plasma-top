use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use std::time::SystemTime;

use crate::config::{
    Config, PanelGeometry, apply_canonical_width, default_config_path, load_config_with_geometry,
    machine_source_paths, resolve_style,
};
use crate::domain::applet::PublicationSink;
use crate::domain::boundary::{ClockSnapshot, FilesystemRoots};
use crate::domain::readings::{
    DisplaySnapshot, HardwareInventory, InventoryFamily, RetainedMetricSample,
};
use crate::domain::state::NotificationState;
use crate::error::Result;
use crate::page_commands::{Page, PageCommandCache, build_pages, pager_html, title_html};
use crate::profiling::ProfileSession;
use crate::render::{PageFormatter, PanelFormatter};
use crate::scheduler::{
    ConfigGeneration, InventoryGeneration, OwnerId, PageId, PublicationId, PublishReason, RunId,
    Scheduler, SchedulerAction, SchedulerEvent, SchedulerTime, Transition,
};
use crate::sensors::scheduler_config;

use super::super::{DaemonPaths, clock_unix, log_boot_ready, mtime, read_css, render_page_cached};
use super::applet::Leases;
#[path = "state/merge.rs"]
mod merge;
pub(super) use merge::updates_inventory;
use merge::{apply_inventory_completion, apply_owner_readings};

use super::worker::{GpuHistoryPoint, GpuHistoryValue, JobCompletion};

pub(super) struct RuntimeState {
    pub(super) cfg: Arc<Config>,
    pub(super) hw: HardwareInventory,
    pub(super) active: Vec<Page>,
    pub(super) page_index: usize,
    pub(super) announced_selection: Option<(u32, u32)>,
    pub(super) leases: Leases,
    pub(super) geometry: Option<PanelGeometry>,
    pub(super) sink: Box<dyn PublicationSink>,
    pub(super) service_error: Option<String>,
    pub(super) readings: DisplaySnapshot,
    pub(super) notifications: NotificationState,
    pub(super) notification_samples: BTreeMap<RunId, DisplaySnapshot>,
    pub(super) command_cache: PageCommandCache,
    pub(super) config_generation: ConfigGeneration,
    pub(super) inventory_generation: InventoryGeneration,
    pub(super) css: String,
    pub(super) style_generation: u64,
    pub(super) render_generation: u64,
    pub(super) css_path: PathBuf,
    pub(super) overlay_path: Option<PathBuf>,
    pub(super) kde_stamp: Option<SystemTime>,
    pub(super) css_stamp: Option<SystemTime>,
    pub(super) overlay_stamp: Option<SystemTime>,
    pub(super) theme_reconciliation_pending: bool,
    pub(super) panel_html: Option<String>,
    pub(super) tooltip_html: Option<String>,
    pub(super) rendered_graph: Option<(PageId, u64, String)>,
    pub(super) graph_render_requested: Option<(RunId, u64)>,
    /// A published tick owes the graphs page one render, released once that tick's history points are in.
    pub(super) graph_refresh_due: bool,
    pub(super) first_paint_published: bool,
    pub(super) resolved_mounts: Vec<String>,
    pub(super) boot_pending: BTreeSet<&'static str>,
    pub(super) last_committed: BTreeMap<OwnerId, RunId>,
    pub(super) nvidia_decoder_outcome: Option<(
        crate::scheduler::SourceIdentity,
        crate::sensors::gpu_history::DecoderOutcome,
    )>,
    pub(super) intel_decoder_outcome: Option<(
        crate::scheduler::SourceIdentity,
        crate::sensors::gpu_history::DecoderOutcome,
    )>,
    pub(super) gpu_history_samples:
        BTreeMap<crate::scheduler::SourceIdentity, RetainedMetricSample<GpuHistoryValue>>,
    pub(super) terminate: bool,
    pub(super) critical_component: Option<&'static str>,
    pub(super) deferred_first_paint: Option<SchedulerAction>,
    pub(super) deferred_first_paint_jobs: BTreeSet<crate::scheduler::JobId>,
    pub(super) completed_jobs: BTreeSet<crate::scheduler::JobId>,
    pub(super) profile: Option<Arc<ProfileSession>>,
}

impl RuntimeState {
    pub(super) fn new(
        paths: &DaemonPaths,
        cfg: Config,
        hw: HardwareInventory,
        active: Vec<Page>,
        geometry: Option<PanelGeometry>,
        sink: Box<dyn PublicationSink>,
    ) -> Self {
        let light = super::super::kdeglobals_background(&paths.kdeglobals)
            .is_some_and(super::super::is_light_rgb);
        let css_path = resolve_style(if light {
            "style-light.css"
        } else {
            "style-dark.css"
        });
        let overlay_path = cfg
            .display
            .overlay
            .then(|| resolve_style("style-overlay.css"));
        let css = read_css(&css_path, overlay_path.as_deref());
        Self {
            kde_stamp: mtime(&paths.kdeglobals),
            css_stamp: mtime(&css_path),
            overlay_stamp: overlay_path.as_deref().and_then(mtime),
            theme_reconciliation_pending: true,
            page_index: 0,
            announced_selection: None,
            leases: Leases::default(),
            geometry,
            sink,
            service_error: None,
            cfg: Arc::new(cfg),
            hw,
            active,
            readings: DisplaySnapshot::default(),
            notifications: NotificationState::default(),
            notification_samples: BTreeMap::new(),
            command_cache: PageCommandCache::new(),
            config_generation: ConfigGeneration(1),
            inventory_generation: InventoryGeneration(1),
            css,
            style_generation: 1,
            render_generation: 1,
            css_path,
            overlay_path,
            panel_html: None,
            tooltip_html: None,
            rendered_graph: None,
            graph_render_requested: None,
            graph_refresh_due: false,
            first_paint_published: false,
            resolved_mounts: vec![String::from("/")],
            boot_pending: BTreeSet::from([
                "battery_sys",
                "battery_mouse",
                "battery_kbd",
                "hd_temps",
                "fan_speeds",
                "gpu_nvidia",
                "gpu_intel",
                "system_updates",
                "server_check",
                "top_process",
            ]),
            last_committed: BTreeMap::new(),
            nvidia_decoder_outcome: None,
            intel_decoder_outcome: None,
            gpu_history_samples: BTreeMap::new(),
            terminate: false,
            critical_component: None,
            deferred_first_paint: None,
            deferred_first_paint_jobs: BTreeSet::new(),
            completed_jobs: BTreeSet::new(),
            profile: None,
        }
    }

    pub(super) fn configure_profiling(&mut self, profile: Arc<ProfileSession>) {
        self.profile = Some(profile);
        self.theme_reconciliation_pending = false;
    }

    pub(super) fn scheduler_config(&self) -> crate::scheduler::SchedulerConfig {
        scheduler_config(
            &self.cfg,
            &self.hw,
            &self.resolved_mounts,
            self.config_generation,
        )
    }

    pub(super) fn selected_page(&self) -> (usize, PageId) {
        let index = self.page_index.min(self.active.len().saturating_sub(1));
        (index, PageId::from_id(self.active[index].id))
    }

    pub(super) fn selected_graph_needs_render(&self) -> bool {
        let (_, selected) = self.selected_page();
        selected == PageId::Graphs
            && self
                .graph_render_requested
                .is_none_or(|(_, generation)| generation != self.render_generation)
            && self
                .rendered_graph
                .as_ref()
                .is_none_or(|(page, generation, _)| {
                    *page != selected || *generation != self.render_generation
                })
    }

    pub(super) fn mark_graph_render_requested(&mut self, ticket: &crate::scheduler::JobTicket) {
        if ticket.job.kind == crate::scheduler::JobKind::PageRender {
            self.graph_render_requested = Some((ticket.run_id, self.render_generation));
        }
    }

    pub(super) fn clear_graph_render_requested(&mut self, ticket: &crate::scheduler::JobTicket) {
        if self
            .graph_render_requested
            .is_some_and(|(run_id, _)| run_id == ticket.run_id)
        {
            self.graph_render_requested = None;
        }
    }

    pub(super) fn can_commit(&self, scheduler: &Scheduler, completion: &JobCompletion) -> bool {
        scheduler.is_current_ticket(&completion.ticket)
            && self.render_input_current(completion)
            && self
                .last_committed
                .get(&completion.ticket.job.owner)
                .is_none_or(|run| *run < completion.ticket.run_id)
    }

    pub(super) fn render_input_current(&self, completion: &JobCompletion) -> bool {
        completion.ticket.job.kind != crate::scheduler::JobKind::PageRender
            || (completion.style_generation == self.style_generation
                && completion.render_generation == self.render_generation)
    }

    pub(super) fn decoder_outcome_for(
        &self,
        job: &crate::scheduler::JobId,
    ) -> crate::sensors::gpu_history::DecoderOutcome {
        let retained = match &job.source {
            crate::scheduler::SourceIdentity::Device(source) if source == "nvidia" => {
                self.nvidia_decoder_outcome.as_ref()
            }
            crate::scheduler::SourceIdentity::Device(source) if source.starts_with("intel:") => {
                self.intel_decoder_outcome.as_ref()
            }
            _ => None,
        };
        retained.filter(|(source, _)| source == &job.source).map_or(
            crate::sensors::gpu_history::DecoderOutcome::Unmeasured,
            |(_, outcome)| *outcome,
        )
    }

    pub(super) fn invalidate_decoder(
        &mut self,
        job: &crate::scheduler::JobId,
        metrics: Option<&BTreeSet<crate::domain::Metric>>,
    ) {
        if let Some(metrics) = metrics {
            use crate::domain::Metric;
            if let Some(samples) = self.gpu_history_samples.get_mut(&job.source) {
                samples.update_values(|point| {
                    if metrics.contains(&Metric::GpuAmdUsage) {
                        point.0 = None;
                    }
                    if metrics.contains(&Metric::GpuAmdCodecUsage) {
                        point.1 = None;
                        point.2 = crate::sensors::gpu_history::DecoderOutcome::Unmeasured;
                    }
                });
            }
            return;
        }
        if job.kind == crate::scheduler::JobKind::AmdSlow {
            return;
        }
        match job.owner {
            OwnerId::Nvidia => self.nvidia_decoder_outcome = None,
            OwnerId::IntelGpu => self.intel_decoder_outcome = None,
            OwnerId::GpuHistory => match &job.source {
                crate::scheduler::SourceIdentity::Device(source) if source == "nvidia" => {
                    self.nvidia_decoder_outcome = None;
                }
                crate::scheduler::SourceIdentity::Device(source)
                    if source.starts_with("intel:") =>
                {
                    self.intel_decoder_outcome = None;
                }
                _ => {}
            },
            _ => {}
        }
        match &job.source {
            crate::scheduler::SourceIdentity::Device(source) if source == "nvidia" => {
                self.gpu_history_samples
                    .remove(&crate::scheduler::SourceIdentity::Device(String::from(
                        "nvidia",
                    )));
            }
            crate::scheduler::SourceIdentity::Device(source)
                if source.starts_with("intel:") || source.starts_with("amd:") =>
            {
                self.gpu_history_samples.remove(&job.source);
            }
            _ => {}
        }
    }

    pub(super) fn refresh_deferred_first_paint_jobs(&mut self) {
        if self.deferred_first_paint.is_none() {
            return;
        }
        self.deferred_first_paint_jobs = self
            .scheduler_config()
            .jobs
            .into_iter()
            .filter(|spec| spec.startup_panel && !self.completed_jobs.contains(&spec.id))
            .map(|spec| spec.id)
            .collect();
    }

    pub(super) fn suppress_panel_publication_before_first_paint(
        &mut self,
        reason: PublishReason,
        skipped_display_deadlines: u64,
    ) -> bool {
        let Some(SchedulerAction::PublishDisplay {
            skipped_display_deadlines: deferred_skipped,
            ..
        }) = self.deferred_first_paint.as_mut()
        else {
            return false;
        };
        if reason == PublishReason::DisplayDeadline {
            *deferred_skipped = deferred_skipped
                .saturating_add(1)
                .saturating_add(skipped_display_deadlines);
        }
        true
    }

    pub(super) fn gpu_history_point_for(
        &self,
        job: &crate::scheduler::JobTicket,
    ) -> Option<GpuHistoryPoint> {
        let samples = self.gpu_history_samples.get(&job.job.source)?;
        job.history_deadline.map_or_else(
            || samples.latest.clone(),
            |deadline| {
                samples
                    .sample_at_or_before(deadline.at().duration())
                    .cloned()
            },
        )
    }

    pub(super) fn commit(&mut self, completion: &JobCompletion) -> bool {
        let owner = completion.ticket.job.owner;
        let graph_input_changed = self.graph_input_changed(completion);
        apply_owner_readings(owner, &completion.readings, &mut self.readings);
        if let Some(outcome) = completion.decoder_outcome {
            let source = match owner {
                OwnerId::Nvidia => crate::scheduler::SourceIdentity::Device(String::from("nvidia")),
                OwnerId::IntelGpu => match &completion.ticket.job.source {
                    crate::scheduler::SourceIdentity::Device(pci) => {
                        crate::scheduler::SourceIdentity::Device(format!("intel:{pci}"))
                    }
                    source => source.clone(),
                },
                _ => completion.ticket.job.source.clone(),
            };
            let retained = (source, outcome);
            match owner {
                OwnerId::Nvidia => self.nvidia_decoder_outcome = Some(retained),
                OwnerId::IntelGpu => self.intel_decoder_outcome = Some(retained),
                _ => {}
            }
        }
        if let Some((source, sample)) = &completion.gpu_history_point {
            let retained = self.gpu_history_samples.entry(source.clone()).or_default();
            if retained
                .latest
                .as_ref()
                .is_none_or(|latest| latest.captured_at < sample.captured_at)
            {
                retained.record_value(sample.value, sample.captured_at);
            }
        }
        if let Some(cache) = &completion.command_cache {
            self.command_cache.clone_from(cache);
        }
        if let Some(html) = &completion.rendered_page {
            let page = match &completion.ticket.job.source {
                crate::scheduler::SourceIdentity::Page(page) => page.clone(),
                _ => PageId::Graphs,
            };
            self.rendered_graph = Some((page, completion.render_generation, html.clone()));
        }
        let before_hw = self.hw.clone();
        let before_mounts = self.resolved_mounts.clone();
        apply_inventory_completion(completion, &mut self.hw, &mut self.resolved_mounts);
        let inventory_changed = self.hw != before_hw || self.resolved_mounts != before_mounts;
        self.last_committed.insert(owner, completion.ticket.run_id);
        if graph_input_changed {
            self.render_generation = self.render_generation.wrapping_add(1);
        }
        inventory_changed
    }

    pub(super) fn invalidate_job_readings(
        &mut self,
        job: &crate::scheduler::JobId,
        metrics: Option<&BTreeSet<crate::domain::Metric>>,
    ) {
        use crate::scheduler::JobKind as Kind;

        let graph_input_changed = match job.kind {
            Kind::Cpu => self.readings.cpu_usage.is_some() || self.readings.cpu_temp.is_some(),
            Kind::CpuHistory => {
                !self.readings.cpu_history.is_empty()
                    || !self.readings.cpu_temp_history.is_empty()
                    || !self.readings.gpu_temp_history.is_empty()
            }
            Kind::Memory => self.readings.mem_usage.is_some(),
            Kind::MemoryHistory => !self.readings.mem_history.is_empty(),
            Kind::NetworkRate => {
                self.readings.net_up_bps.is_some() || self.readings.net_down_bps.is_some()
            }
            Kind::NetworkHistory => {
                !self.readings.net_up_history.is_empty()
                    || !self.readings.net_down_history.is_empty()
            }
            Kind::DiskIo => {
                self.readings.disk_read_bps.is_some() || self.readings.disk_write_bps.is_some()
            }
            Kind::DiskIoHistory => {
                !self.readings.disk_read_history.is_empty()
                    || !self.readings.disk_write_history.is_empty()
            }
            Kind::NvidiaNvml | Kind::NvidiaFallback => {
                self.readings.gpu_usage.is_some()
                    || self.readings.gpu_dec.is_some()
                    || self.readings.gpu_temp.is_some()
            }
            Kind::AmdFast => {
                (self.readings.gpu_amd_usage.is_some()
                    && metrics.is_none_or(|metrics| {
                        metrics.contains(&crate::domain::Metric::GpuAmdUsage)
                    }))
                    || (self.readings.gpu_amd_codec_usage.is_some()
                        && metrics.is_none_or(|metrics| {
                            metrics.contains(&crate::domain::Metric::GpuAmdCodecUsage)
                        }))
            }
            Kind::AmdSlow => {
                self.readings.gpu_amd_temp.is_some()
                    && metrics
                        .is_none_or(|metrics| metrics.contains(&crate::domain::Metric::GpuAmdTemp))
            }
            Kind::IntelUsage => {
                self.readings.gpu_intel_usage.is_some()
                    || self.readings.gpu_intel_dec_usage.is_some()
            }
            Kind::GpuHistory => {
                !self.readings.gpu_usage_history.is_empty()
                    || !self.readings.gpu_dec_history.is_empty()
            }
            Kind::AmdNpu => self.readings.npu_amd_usage.is_some(),
            Kind::AmdNpuHistory => !self.readings.npu_amd_usage_history.is_empty(),
            _ => false,
        };
        super::worker::invalidate_readings(job, &mut self.readings, metrics);
        if graph_input_changed {
            self.render_generation = self.render_generation.wrapping_add(1);
        }
    }

    fn graph_input_changed(&self, completion: &JobCompletion) -> bool {
        let readings = &completion.readings;
        match completion.ticket.job.owner {
            OwnerId::Cpu => {
                self.readings.cpu_usage != readings.cpu_usage
                    || self.readings.cpu_temp != readings.cpu_temp
                    || self.readings.cpu_history != readings.cpu_history
                    || self.readings.cpu_temp_history != readings.cpu_temp_history
                    || self.readings.gpu_temp_history != readings.gpu_temp_history
            }
            OwnerId::Memory => {
                self.readings.mem_usage != readings.mem_usage
                    || self.readings.mem_used_gib != readings.mem_used_gib
                    || self.readings.mem_total_gib != readings.mem_total_gib
                    || self.readings.mem_history != readings.mem_history
            }
            OwnerId::Network => {
                self.readings.net_up_bps != readings.net_up_bps
                    || self.readings.net_down_bps != readings.net_down_bps
                    || self.readings.net_up_history != readings.net_up_history
                    || self.readings.net_down_history != readings.net_down_history
                    || (completion.ticket.job.kind == crate::scheduler::JobKind::NetworkIdentity
                        && self.hw.net_device != completion.hw.net_device)
            }
            OwnerId::Nvidia => {
                self.readings.gpu_usage != readings.gpu_usage
                    || self.readings.gpu_dec != readings.gpu_dec
                    || self.readings.gpu_temp != readings.gpu_temp
            }
            OwnerId::AmdGpu => {
                self.readings.gpu_amd_usage != readings.gpu_amd_usage
                    || self.readings.gpu_amd_codec_usage != readings.gpu_amd_codec_usage
                    || self.readings.gpu_amd_temp != readings.gpu_amd_temp
            }
            OwnerId::IntelGpu => {
                self.readings.gpu_intel_usage != readings.gpu_intel_usage
                    || self.readings.gpu_intel_dec_usage != readings.gpu_intel_dec_usage
            }
            OwnerId::GpuHistory => {
                self.readings.gpu_usage_history != readings.gpu_usage_history
                    || self.readings.gpu_dec_history != readings.gpu_dec_history
            }
            OwnerId::AmdNpu => {
                self.readings.npu_amd_usage != readings.npu_amd_usage
                    || self.readings.npu_amd_usage_history != readings.npu_amd_usage_history
            }
            OwnerId::Discovery => match completion.ticket.job.source {
                crate::scheduler::SourceIdentity::Inventory(InventoryFamily::Cpu) => {
                    self.hw.cpu_temp_path != completion.hw.cpu_temp_path
                }
                crate::scheduler::SourceIdentity::Inventory(InventoryFamily::Nvidia) => {
                    self.hw.has_nvidia != completion.hw.has_nvidia
                }
                crate::scheduler::SourceIdentity::Inventory(InventoryFamily::Amd) => {
                    self.hw.amd_gpu != completion.hw.amd_gpu
                }
                crate::scheduler::SourceIdentity::Inventory(InventoryFamily::Intel) => {
                    self.hw.intel_gpu_pci != completion.hw.intel_gpu_pci
                }
                crate::scheduler::SourceIdentity::Inventory(InventoryFamily::Network) => {
                    self.hw.net_device != completion.hw.net_device
                }
                crate::scheduler::SourceIdentity::Inventory(InventoryFamily::DiskIo) => {
                    self.hw.disk_io_device != completion.hw.disk_io_device
                }
                crate::scheduler::SourceIdentity::Inventory(InventoryFamily::AmdNpu) => {
                    self.hw.amd_npu != completion.hw.amd_npu
                }
                _ => false,
            },
            OwnerId::Disk => {
                self.readings.disk_read_bps != readings.disk_read_bps
                    || self.readings.disk_write_bps != readings.disk_write_bps
                    || self.readings.disk_read_history != readings.disk_read_history
                    || self.readings.disk_write_history != readings.disk_write_history
            }
            OwnerId::Process | OwnerId::Power | OwnerId::External | OwnerId::Page => false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn publish(
        &mut self,
        publication: PublicationId,
        reason: PublishReason,
        display_deadline: Option<SchedulerTime>,
        skipped_display_deadlines: u64,
        panel: bool,
        tooltip: bool,
        scheduler: &mut Scheduler,
        roots: &FilesystemRoots,
        snapshot: ClockSnapshot,
        boot: ClockSnapshot,
    ) -> Option<Transition> {
        let render_started = self.profile.as_ref().map(|_| Instant::now());
        self.readings.assembled_at = snapshot;
        if matches!(
            reason,
            PublishReason::FirstPaintReady | PublishReason::FirstPaintTimeout
        ) {
            self.first_paint_published = true;
        }
        let mut acknowledgement = None;
        if panel {
            let width = PanelFormatter::new(&self.cfg, &self.hw).canonical_width(&self.readings);
            let previous_width = self.cfg.display.tooltip_width;
            apply_canonical_width(
                Arc::make_mut(&mut self.cfg),
                i32::try_from(width).unwrap_or(i32::MAX),
                self.geometry.and_then(|geometry| geometry.tooltip_adv),
            );
            if self.cfg.display.tooltip_width != previous_width {
                self.rendered_graph = None;
                self.render_generation = self.render_generation.wrapping_add(1);
            }
            let html = PanelFormatter::with_now_unix(&self.cfg, &self.hw, clock_unix(snapshot))
                .format_panel(&self.readings, &self.css);
            if self.panel_html.as_ref() != Some(&html) {
                self.sink.panel(&html);
                self.panel_html = Some(html);
            }
            if self.profile.is_none() {
                log_boot_ready(
                    &self.readings,
                    &mut self.boot_pending,
                    boot.monotonic,
                    snapshot.monotonic,
                );
            }
            acknowledgement = Some(scheduler.handle(SchedulerEvent::PanelPublished {
                at: SchedulerTime::from_duration(snapshot.monotonic),
                publication,
            }));
        }
        if tooltip {
            self.publish_tooltip(reason, roots);
        }
        if let (Some(profile), Some(started)) = (&self.profile, render_started) {
            let render = started.elapsed();
            let finished_at = snapshot.monotonic.saturating_add(render);
            profile.record_publication(
                publication,
                reason,
                tooltip,
                boot.monotonic,
                finished_at,
                render,
                display_deadline.map(SchedulerTime::duration),
                skipped_display_deadlines,
            );
        }
        acknowledgement
    }

    fn publish_tooltip(&mut self, reason: PublishReason, roots: &FilesystemRoots) {
        let (index, selected) = self.selected_page();
        let html = if selected == PageId::Graphs {
            let graph = self
                .rendered_graph
                .as_ref()
                .filter(|(page, _, _)| *page == selected);
            match graph {
                // New readings can arrive just before the display deadline. Keep the visible graph until its replacement is ready.
                Some((_, _, html)) if self.tooltip_html.as_ref() == Some(html) => return,
                Some((_, generation, html))
                    if *generation == self.render_generation
                        || reason == PublishReason::TooltipActivated =>
                {
                    html.clone()
                }
                // These reasons do not turn the page, and the render they request publishes itself, so an empty page here would only flash.
                _ if matches!(
                    reason,
                    PublishReason::DisplayDeadline | PublishReason::ConfigChanged
                ) =>
                {
                    return;
                }
                _ => self.pending_page(index),
            }
        } else {
            render_page_cached(
                &self.cfg,
                &self.hw,
                &self.readings,
                &self.css,
                &self.active,
                index,
                &self.command_cache,
                &roots.proc_root,
            )
        };
        if self.tooltip_html.as_ref() != Some(&html) {
            self.sink.tooltip(&html);
            self.tooltip_html = Some(html);
        }
    }

    fn pending_page(&self, index: usize) -> String {
        let page = self.active[index];
        let header = title_html(&page);
        let footer = pager_html(
            index,
            self.cfg.display.tooltip_width.max(0) as usize,
            self.active.len(),
        );
        PageFormatter::new(&self.cfg, &self.hw).format_page(
            "<div class=\"page\"></div>",
            &self.css,
            &header,
            &footer,
        )
    }

    pub(super) fn update_style(&mut self, paths: &DaemonPaths, force: bool) -> bool {
        let kde_stamp = mtime(&paths.kdeglobals);
        let mut changed = force;
        if force || kde_stamp != self.kde_stamp {
            self.kde_stamp = kde_stamp;
            self.theme_reconciliation_pending = true;
            let light = super::super::kdeglobals_background(&paths.kdeglobals)
                .is_some_and(super::super::is_light_rgb);
            let path = resolve_style(if light {
                "style-light.css"
            } else {
                "style-dark.css"
            });
            if path != self.css_path {
                self.css_path = path;
                changed = true;
            }
        }
        if let Some(name) = self.css_path.file_name() {
            let path = resolve_style(&name.to_string_lossy());
            if path != self.css_path {
                self.css_path = path;
                changed = true;
            }
        }
        let overlay = self
            .cfg
            .display
            .overlay
            .then(|| resolve_style("style-overlay.css"));
        changed |= overlay != self.overlay_path;
        self.overlay_path = overlay;
        self.reload_style_files(changed)
    }

    pub(super) fn reload_style_files(&mut self, force: bool) -> bool {
        let css_stamp = mtime(&self.css_path);
        let overlay_stamp = self.overlay_path.as_deref().and_then(mtime);
        let changed = force || css_stamp != self.css_stamp || overlay_stamp != self.overlay_stamp;
        if changed {
            self.css_stamp = css_stamp;
            self.overlay_stamp = overlay_stamp;
            self.css = read_css(&self.css_path, self.overlay_path.as_deref());
            self.rendered_graph = None;
            self.style_generation = self.style_generation.wrapping_add(1);
            self.render_generation = self.render_generation.wrapping_add(1);
        }
        changed
    }

    pub(super) fn apply_theme(&mut self, light: bool) -> bool {
        let path = resolve_style(if light {
            "style-light.css"
        } else {
            "style-dark.css"
        });
        if path == self.css_path {
            return false;
        }
        self.css_path = path;
        self.css_stamp = mtime(&self.css_path);
        self.css = read_css(&self.css_path, self.overlay_path.as_deref());
        self.rendered_graph = None;
        self.style_generation = self.style_generation.wrapping_add(1);
        self.render_generation = self.render_generation.wrapping_add(1);
        true
    }
}

pub(super) fn config_watch_paths(config_path: Option<&Path>) -> (PathBuf, Vec<PathBuf>) {
    (
        config_path.map_or_else(default_config_path, Path::to_path_buf),
        machine_source_paths(config_path),
    )
}

pub(super) fn load_replacement(
    config_path: Option<&Path>,
    geometry: Option<PanelGeometry>,
) -> Result<Config> {
    load_config_with_geometry(config_path, None, geometry).map_err(Into::into)
}

pub(super) fn build_replacement_pages(cfg: &Config) -> Vec<Page> {
    build_pages(&cfg.pages.order)
}
