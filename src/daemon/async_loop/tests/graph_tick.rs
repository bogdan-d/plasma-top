use super::graph_render_tests::{completion_with_readings, graph_fixture};
use super::*;

#[test]
fn display_tick_renders_the_graph_once_after_its_history_lands() {
    let (root, paths, mut state, _, _) = graph_fixture("graph-tick-history");
    let graph = JobId::singleton(OwnerId::Page, JobKind::PageRender);
    let history = JobId::singleton(OwnerId::GpuHistory, JobKind::GpuHistory);
    let mut scheduler = Scheduler::new();
    let _ = scheduler.handle(SchedulerEvent::Startup {
        at: SchedulerTime::ZERO,
        config: SchedulerConfig {
            generation: ConfigGeneration(1),
            display_interval: Duration::from_secs(1),
            jobs: vec![
                JobSpec::triggered(graph.clone(), Duration::from_secs(1)),
                JobSpec::source_history(history.clone(), Duration::from_secs(1)),
            ],
            demand: DemandPlan {
                hidden: [graph, history].into_iter().collect(),
                ..DemandPlan::default()
            },
        },
        inventory_generation: InventoryGeneration(1),
    });
    let _ = scheduler.handle(SchedulerEvent::TooltipPresented {
        at: SchedulerTime::ZERO,
        presented: true,
    });
    let first_render = scheduler
        .in_flight_ticket(JobKind::PageRender)
        .expect("startup render");
    let _ = scheduler.handle(SchedulerEvent::JobFinished {
        at: SchedulerTime::ZERO,
        ticket: first_render,
        completion: CompletionKind::Captured,
        notification_ready: false,
    });
    state.rendered_graph = Some((PageId::Graphs, 1, String::from("previous tick")));

    let roots = FilesystemRoots::default();
    let clock = ProductionClock::started_ago(Duration::from_secs(1));
    let validity = DispatchValidity::default();
    let (notification_sender, _notification_receiver) = mpsc::channel(1);
    let mut actions = VecDeque::new();
    let mut owner_messages = VecDeque::new();
    let tick = SchedulerTime::from_duration(Duration::from_secs(1));
    enqueue(
        &mut actions,
        scheduler.handle(SchedulerEvent::TimeAdvanced { at: tick }),
    );
    let drain = |actions: &mut VecDeque<_>,
                 owner_messages: &mut VecDeque<_>,
                 scheduler: &mut Scheduler,
                 state: &mut RuntimeState| {
        drain_actions(
            actions,
            owner_messages,
            scheduler,
            state,
            &roots,
            &clock,
            ClockSnapshot::default(),
            &notification_sender,
            &validity,
        )
        .expect("drain tick");
        owner_messages
            .drain(..)
            .filter_map(|(_, message)| match message {
                OwnerMessage::Run(input) => Some(input),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let started = drain(
        &mut actions,
        &mut owner_messages,
        &mut scheduler,
        &mut state,
    );
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].ticket.job.kind, JobKind::GpuHistory);

    let (decision, _result) = oneshot::channel();
    handle_completion(
        completion_with_readings(
            started[0].ticket.clone(),
            DisplaySnapshot {
                gpu_usage_history: vec![10, 20],
                ..DisplaySnapshot::default()
            },
            None,
            1,
            decision,
        ),
        &mut scheduler,
        &mut state,
        &roots,
        &paths,
        &clock,
        ClockSnapshot::default(),
        now(&clock),
        &mut actions,
        &mut owner_messages,
        &validity,
    );
    let started = drain(
        &mut actions,
        &mut owner_messages,
        &mut scheduler,
        &mut state,
    );
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].ticket.job.kind, JobKind::PageRender);
    assert_eq!(started[0].readings.gpu_usage_history, vec![10, 20]);
    let _ = fs::remove_dir_all(root);
}
