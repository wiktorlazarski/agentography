use agentography::catalog::{Catalog, Kind, SearchIndex};

#[test]
fn full_catalog_indexes_hook_and_setting_topics() {
    let catalog = Catalog::bundled().unwrap();
    let search = SearchIndex::new(&catalog);
    for (name, kind, category, topic, upstream) in [
        (
            "git-flow-status",
            Kind::Setting,
            "Agent tools & workflows",
            "Terminal appearance",
            "statusline",
        ),
        (
            "run-tests-after-changes",
            Kind::Hook,
            "Testing & review",
            "Test automation",
            "post-tool",
        ),
    ] {
        let matches = search.search_in_discovery(
            name,
            Some(kind),
            Some("claude-code-templates"),
            Some((category, Some(topic))),
        );
        let first = matches.first().expect("expected an upstream catalog entry");
        let entry = &catalog.entries[*first];
        assert_eq!(entry.name, name);
        assert_eq!(entry.category, upstream);
    }
}
