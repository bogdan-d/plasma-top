use super::*;

#[test]
fn page_reorder_keeps_the_selected_page_and_removal_clamps() {
    let (root, paths) = test_paths("reload-page-follow");
    let pages =
        |order: &[&str]| build_pages(&order.iter().copied().map(String::from).collect::<Vec<_>>());
    let mut state = test_state(
        &paths,
        Config::default(),
        HardwareInventory::default(),
        pages(&["graphs", "processes"]),
    );
    state.page_index = 1;

    state.replace_pages(pages(&["graphs", "main", "processes"]));
    assert_eq!(state.selected_page(), (0, PageId::Graphs));
    state.replace_pages(pages(&["processes", "main", "graphs"]));
    assert_eq!(state.selected_page(), (2, PageId::Graphs));
    state.replace_pages(pages(&["processes"]));
    assert_eq!(state.selected_page(), (1, PageId::Processes));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn removing_the_presented_page_reconciles_graph_demand_and_publication() {
    let (root, paths) = test_paths("reload-page-removal");
    fs::create_dir_all(&root).expect("test root");
    let config_path = root.join("config.toml");
    fs::write(&config_path, "[pages]\norder = [\"graphs\"]\n").expect("replacement config");

    let mut cfg = Config::default();
    cfg.pages.order = vec![String::from("graphs"), String::from("processes")];
    let active = build_pages(&cfg.pages.order);
    let mut state = test_state(&paths, cfg, HardwareInventory::default(), active);
    state.page_index = 2;
    state.configure_profiling(Arc::new(ProfileSession::default()));
    assert_eq!(state.selected_page(), (2, PageId::Processes));

    let mut scheduler = Scheduler::new();
    let _ = scheduler.handle(SchedulerEvent::Startup {
        at: SchedulerTime::ZERO,
        config: SchedulerConfig {
            generation: ConfigGeneration(1),
            display_interval: Duration::from_secs(1),
            jobs: Vec::new(),
            demand: DemandPlan::default(),
        },
        inventory_generation: InventoryGeneration(1),
    });
    let _ = scheduler.handle(SchedulerEvent::SelectedPageChanged {
        at: SchedulerTime::ZERO,
        page: PageId::Processes,
    });
    let _ = scheduler.handle(SchedulerEvent::TooltipPresented {
        at: SchedulerTime::ZERO,
        presented: true,
    });

    let roots = FilesystemRoots {
        proc_root: root.join("proc"),
        sys_root: root.join("sys"),
        ..FilesystemRoots::default()
    };
    let clock = ProductionClock::default();
    let mut actions = VecDeque::new();
    let mut owner_messages = VecDeque::new();
    reload::apply_config_change(
        Some(&config_path),
        &roots,
        &paths,
        1,
        &mut scheduler,
        &mut state,
        &clock,
        &mut actions,
        &mut owner_messages,
    )
    .expect("reload config");

    assert_eq!(state.selected_page(), (1, PageId::Graphs));
    assert!(actions.iter().any(|action| {
        matches!(action, SchedulerAction::StartJob { ticket } if ticket.job.kind == JobKind::PageRender)
    }));
    // The graph render's completion, or the activation timeout, publishes the new page rather than the page change itself.
    assert!(!actions.iter().any(|action| {
        matches!(
            action,
            SchedulerAction::PublishDisplay {
                reason: PublishReason::PageChanged,
                ..
            }
        )
    }));
    let _ = fs::remove_dir_all(root);
}
