use codelore::ui::docking::{ModuleId, default_log_layout, default_main_layout};

#[test]
fn default_main_layout_contains_six_distinct_modules_and_round_trips() {
    let layout = default_main_layout();
    let tabs = layout
        .iter_all_tabs()
        .map(|(_, tab)| *tab)
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(tabs.len(), 6);
    assert!(tabs.contains(&ModuleId::Repositories));
    assert!(tabs.contains(&ModuleId::Files));
    assert!(tabs.contains(&ModuleId::Changes));
    assert!(tabs.contains(&ModuleId::Journal));
    assert!(tabs.contains(&ModuleId::Commit));
    assert!(tabs.contains(&ModuleId::Output));
    let prefs = codelore::persistence::model::PreferencesDocument {
        main_layout: Some(layout),
        ..Default::default()
    };
    let json = serde_json::to_string(&prefs).unwrap();
    let prefs: codelore::persistence::model::PreferencesDocument =
        serde_json::from_str(&json).unwrap();
    let restored = prefs.main_layout.unwrap();
    assert_eq!(restored.iter_all_tabs().count(), 6);
}

#[test]
fn default_log_has_graph_info_files_changes() {
    let layout = default_log_layout();
    let tabs = layout
        .iter_all_tabs()
        .map(|(_, module)| *module)
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(
        tabs,
        std::collections::HashSet::from([
            ModuleId::Graph,
            ModuleId::CommitInfo,
            ModuleId::Files,
            ModuleId::Changes
        ])
    );
}

#[test]
fn toolbar_round_trip_keeps_order_and_separators_and_ignores_unknown_items() {
    use codelore::{
        app::actions::ActionId,
        persistence::model::{PreferencesDocument, ToolbarItem},
    };
    let mut value = serde_json::to_value(PreferencesDocument::default()).unwrap();
    value["toolbar_layout"] = serde_json::json!([
        {"Action":"Reset"}, {"Separator":3}, {"Action":"UnknownFutureAction"}, {"Action":"Merge"}, {"Separator":3}, {"Action":"Reset"}
    ]);
    let mut prefs: PreferencesDocument = serde_json::from_value(value).unwrap();
    for _ in 0..20 {
        let items = &prefs.toolbar_layout;
        assert!(matches!(
            items.as_slice(),
            [
                ToolbarItem::Action(ActionId::Reset),
                ToolbarItem::Separator(3),
                ToolbarItem::Action(ActionId::Merge)
            ]
        ));
        prefs = serde_json::from_value(serde_json::to_value(prefs).unwrap()).unwrap();
    }
    assert_eq!(
        ActionId::ALL
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        ActionId::ALL.len()
    );
}
