use std::fs;

use engineering_agents_marketplace::{
    catalog::{Catalog, Kind},
    install::{Action, Compatibility, Target, apply, preview},
};

#[test]
#[ignore = "downloads one definition from its pinned public revision"]
fn agency_frontend_developer_installs_in_both_targets() {
    let catalog = Catalog::bundled().unwrap();
    let entry = catalog
        .search("frontend developer", Some(Kind::Agent), Some("agency"))
        .find(|entry| entry.id == "agency:engineering/engineering-frontend-developer.md")
        .unwrap();
    for (target, path, compatibility) in [
        (
            Target::ClaudeCode,
            ".claude/agents/engineering-frontend-developer.md",
            Compatibility::Native,
        ),
        (
            Target::Codex,
            ".codex/agents/engineering-frontend-developer.toml",
            Compatibility::Converted,
        ),
    ] {
        let project = tempfile::tempdir().unwrap();
        let plan = preview(&catalog, entry, project.path(), target).unwrap();
        assert_eq!(plan.compatibility(), compatibility, "{:?}", plan.notes());
        let [change] = plan.files() else {
            panic!("expected a single definition");
        };
        assert_eq!(change.path(), std::path::Path::new(path));
        assert_eq!(change.action(), Action::Add);
        let expected = change.after();
        if target == Target::Codex {
            let definition: toml::Table = std::str::from_utf8(expected).unwrap().parse().unwrap();
            assert!(
                definition["developer_instructions"]
                    .as_str()
                    .unwrap()
                    .contains("Agent Personality")
            );
        }
        let destination = project.path().join(path);
        assert!(!destination.exists());
        assert_eq!(apply(&plan).unwrap(), 1);
        assert_eq!(fs::read(destination).unwrap(), expected);

        let repeat = preview(&catalog, entry, project.path(), target).unwrap();
        assert_eq!(repeat.files()[0].action(), Action::Unchanged);
        assert!(!repeat.is_installable());
        assert_eq!(apply(&repeat).unwrap(), 0);
    }
}

#[test]
#[ignore = "downloads a pinned upstream archive"]
fn templates_large_skill_previews_all_bundled_files() {
    let catalog = Catalog::bundled().unwrap();
    let entry = catalog
        .search(
            "loki-mode",
            Some(Kind::Skill),
            Some("claude-code-templates"),
        )
        .find(|entry| entry.id.ends_with("/ai-research/loki-mode/SKILL.md"))
        .unwrap();
    let project = tempfile::tempdir().unwrap();
    let plan = preview(&catalog, entry, project.path(), Target::ClaudeCode).unwrap();
    assert!(plan.is_installable(), "{:?}", plan.notes());
    assert!(plan.files().len() >= entry.variants[0].files.len());
    let expected = plan
        .files()
        .iter()
        .find(|change| change.path().ends_with("loki-mode/SKILL.md"))
        .unwrap();
    assert_eq!(apply(&plan).unwrap(), plan.files().len());
    assert_eq!(
        fs::read(project.path().join(expected.path())).unwrap(),
        expected.after()
    );
}

#[test]
#[ignore = "downloads a pinned upstream hook without executing it"]
fn templates_native_hook_preserves_existing_project_settings() {
    let catalog = Catalog::bundled().unwrap();
    let entry = catalog
        .search(
            "agents-md-loader",
            Some(Kind::Hook),
            Some("claude-code-templates"),
        )
        .next()
        .unwrap();
    let project = tempfile::tempdir().unwrap();
    let settings = project.path().join(".claude/settings.json");
    fs::create_dir(settings.parent().unwrap()).unwrap();
    let before = b"{\"env\":{\"KEEP\":\"value\"},\"hooks\":{\"Stop\":[]}}";
    fs::write(&settings, before).unwrap();
    let plan = preview(&catalog, entry, project.path(), Target::ClaudeCode).unwrap();
    let [change] = plan.files() else {
        panic!("expected a settings change: {:?}", plan.notes());
    };
    assert_eq!(change.action(), Action::Modify);
    assert_eq!(change.before(), Some(before.as_slice()));
    assert_eq!(fs::read(&settings).unwrap(), before);
    assert_eq!(apply(&plan).unwrap(), 1);
    let after: serde_json::Value = serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    assert_eq!(after["env"]["KEEP"], "value");
    assert_eq!(after["hooks"]["Stop"], serde_json::json!([]));
    assert!(after["hooks"]["SessionStart"].is_array());
    let repeat = preview(&catalog, entry, project.path(), Target::ClaudeCode).unwrap();
    assert_eq!(repeat.files()[0].action(), Action::Unchanged);
}
