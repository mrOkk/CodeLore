use codelore::persistence::{model::PreferencesDocument, store::PreferencesStore};

#[test]
fn preserves_last_valid_preferences() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("prefs.json");
    let store = PreferencesStore::new(path.clone());
    let mut prefs = PreferencesDocument {
        dark_theme: false,
        ..Default::default()
    };
    store.save(&prefs).unwrap();
    prefs.dark_theme = true;
    store.save(&prefs).unwrap();
    std::fs::write(path, "broken json").unwrap();
    let (doc, error) = store.load();
    assert!(error.is_some());
    assert!(!doc.dark_theme);
}

#[test]
fn partial_preferences_recover_independent_defaults() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("настройки.json");
    std::fs::write(
        &path,
        r#"{"schema_version":1,"dark_theme":false,"main_layout":"invalid layout"}"#,
    )
    .unwrap();
    let (doc, error) = PreferencesStore::new(path).load();
    assert!(error.is_none());
    assert!(!doc.dark_theme);
    assert!(doc.main_layout.is_none());
    assert!(!doc.main_table.columns.is_empty());
}
