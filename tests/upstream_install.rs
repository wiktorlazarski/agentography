use std::{fs, path::Path};

use engineering_agents_marketplace::{
    catalog::{Catalog, Format, Kind},
    install::{Action, Compatibility, Target, apply, preview},
};
use sha2::{Digest, Sha256};

#[test]
#[ignore = "downloads the six curated components from their pinned revisions"]
fn curated_components_install_with_their_support_files_in_both_targets() {
    let catalog = Catalog::bundled().unwrap();
    for (source, name, kind) in [
        ("voltagent", "prompt-regression-tester", Kind::Agent),
        ("proflead", "figma_to_html", Kind::Agent),
        ("playwright", "playwright-test-planner", Kind::Agent),
        ("apollo", "rust-best-practices", Kind::Skill),
        ("trailofbits", "property-based-testing", Kind::Skill),
        ("sentry", "skill-scanner", Kind::Skill),
    ] {
        let entry = catalog
            .entries
            .iter()
            .find(|entry| entry.source == source && entry.name == name && entry.kind == kind)
            .unwrap_or_else(|| panic!("missing catalog entry {source}/{name}"));
        let variant = &entry.variants[0];
        let upstream_dir = Path::new(&variant.path).parent().unwrap();
        assert!(variant.files.iter().any(|asset| asset.path == "LICENSE"));
        for target in Target::ALL {
            let project = tempfile::tempdir().unwrap();
            let plan = preview(&catalog, entry, project.path(), target).unwrap();
            assert!(
                plan.is_installable(),
                "{name} on {target}: {:?}",
                plan.notes()
            );
            assert_eq!(apply(&plan).unwrap(), plan.files().len());
            let (agents, licenses, skills, extension, native) = match target {
                Target::Codex => (
                    ".codex/agents",
                    ".codex/licenses",
                    ".agents/skills",
                    "toml",
                    Format::Codex,
                ),
                Target::ClaudeCode => (
                    ".claude/agents",
                    ".claude/licenses",
                    ".claude/skills",
                    "md",
                    Format::ClaudeCode,
                ),
            };
            if variant.format == native {
                assert_eq!(
                    plan.compatibility(),
                    Compatibility::Native,
                    "{name} on {target}"
                );
            }
            for asset in &variant.files {
                let primary = asset.path == variant.path;
                let dest = if kind == Kind::Agent && primary {
                    Path::new(agents).join(name).with_extension(extension)
                } else {
                    let relative = asset
                        .relative_path
                        .as_deref()
                        .map(Path::new)
                        .unwrap_or_else(|| {
                            Path::new(&asset.path).strip_prefix(upstream_dir).unwrap()
                        });
                    Path::new(if kind == Kind::Agent {
                        licenses
                    } else {
                        skills
                    })
                    .join(name)
                    .join(relative)
                };
                let bytes = fs::read(project.path().join(&dest))
                    .unwrap_or_else(|e| panic!("{dest:?}: {e}"));
                let change = plan.files().iter().find(|f| f.path() == dest).unwrap();
                assert_eq!(bytes.as_slice(), change.after());
                if !primary || plan.compatibility() == Compatibility::Native {
                    assert_eq!(
                        format!("{:x}", Sha256::digest(bytes)),
                        asset.sha256,
                        "{dest:?}"
                    );
                }
            }
        }
    }
}

#[test]
#[ignore = "downloads one definition from its pinned public revision"]
fn agency_frontend_developer_installs_in_both_targets() {
    let catalog = Catalog::bundled().unwrap();
    let entry = catalog
        .search("frontend developer", Some(Kind::Agent), Some("agency"))
        .find(|entry| entry.id == "agency:engineering/engineering-frontend-developer.md")
        .unwrap();
    let document = catalog.document(entry).unwrap().unwrap();
    let source = catalog.source(&entry.source).unwrap();
    let claude = entry
        .variants
        .iter()
        .find(|variant| variant.format == Format::ClaudeCode)
        .unwrap();
    assert_eq!(document.path, claude.path);
    assert!(document.url.contains(&source.revision));
    for (target, path, format) in [
        (
            Target::ClaudeCode,
            ".claude/agents/engineering-frontend-developer.md",
            Format::ClaudeCode,
        ),
        (
            Target::Codex,
            ".codex/agents/engineering-frontend-developer.toml",
            Format::Codex,
        ),
    ] {
        let project = tempfile::tempdir().unwrap();
        let plan = preview(&catalog, entry, project.path(), target).unwrap();
        let change = plan
            .files()
            .iter()
            .find(|change| change.path() == Path::new(path))
            .unwrap();
        assert_eq!(change.action(), Action::Add);
        let expected = change.after();
        let native = entry
            .variants
            .iter()
            .filter(|variant| variant.format == format)
            .find_map(|variant| {
                variant
                    .files
                    .iter()
                    .find(|asset| asset.path == variant.path)
            });
        if let Some(asset) = native {
            assert_eq!(
                plan.compatibility(),
                Compatibility::Native,
                "{:?}",
                plan.notes()
            );
            assert_eq!(format!("{:x}", Sha256::digest(expected)), asset.sha256);
            if target == Target::ClaudeCode {
                assert_eq!(expected, document.markdown.as_bytes());
            }
        } else {
            assert_eq!(target, Target::Codex);
            assert!(
                matches!(
                    plan.compatibility(),
                    Compatibility::Converted | Compatibility::Manual
                ),
                "{:?}",
                plan.notes()
            );
            if plan.compatibility() == Compatibility::Manual {
                assert!(!plan.notes().is_empty());
            }
            let body: String = document
                .markdown
                .split_inclusive('\n')
                .skip(1)
                .skip_while(|line| line.trim_end_matches(['\r', '\n']) != "---")
                .skip(1)
                .collect();
            let definition: toml::Table = std::str::from_utf8(expected).unwrap().parse().unwrap();
            assert_eq!(
                definition["developer_instructions"].as_str(),
                Some(body.as_str())
            );
        }
        let destination = project.path().join(path);
        assert!(!destination.exists());
        assert_eq!(apply(&plan).unwrap(), plan.files().len());
        assert_eq!(fs::read(destination).unwrap(), expected);

        let repeat = preview(&catalog, entry, project.path(), target).unwrap();
        assert!(
            repeat
                .files()
                .iter()
                .all(|change| change.action() == Action::Unchanged)
        );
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
        .find(|entry| entry.id.ends_with("/loki-mode/SKILL.md"))
        .unwrap();
    let doc = catalog.document(entry).unwrap().unwrap();
    assert_eq!(doc.path, entry.variants[0].path);
    let project = tempfile::tempdir().unwrap();
    let plan = preview(&catalog, entry, project.path(), Target::ClaudeCode).unwrap();
    assert!(plan.is_installable(), "{:?}", plan.notes());
    assert!(plan.files().len() >= entry.variants[0].files.len());
    let expected = plan
        .files()
        .iter()
        .find(|change| change.path().ends_with("loki-mode/SKILL.md"))
        .unwrap();
    assert_eq!(doc.markdown.as_bytes(), expected.after());
    assert_eq!(apply(&plan).unwrap(), plan.files().len());
    for change in plan.files() {
        assert_eq!(
            fs::read(project.path().join(change.path())).unwrap(),
            change.after()
        );
    }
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
        .find(|entry| entry.id.ends_with("/agents-md-loader.json"))
        .unwrap();
    let project = tempfile::tempdir().unwrap();
    let settings = project.path().join(".claude/settings.json");
    fs::create_dir(settings.parent().unwrap()).unwrap();
    let before = b"{\"env\":{\"KEEP\":\"value\"},\"hooks\":{\"Stop\":[]}}";
    fs::write(&settings, before).unwrap();
    let plan = preview(&catalog, entry, project.path(), Target::ClaudeCode).unwrap();
    let change = plan
        .files()
        .iter()
        .find(|change| change.path() == Path::new(".claude/settings.json"))
        .unwrap();
    assert_eq!(change.action(), Action::Modify);
    assert_eq!(change.before(), Some(before.as_slice()));
    assert_eq!(fs::read(&settings).unwrap(), before);
    assert_eq!(apply(&plan).unwrap(), plan.files().len());
    assert_eq!(fs::read(&settings).unwrap(), change.after());
    let after: serde_json::Value = serde_json::from_slice(change.after()).unwrap();
    assert_eq!(after["env"]["KEEP"], "value");
    assert!(after["hooks"]["Stop"].is_array());
    assert!(after["hooks"].as_object().unwrap().values().any(|event| {
        event.as_array().unwrap().iter().any(|group| {
            group["hooks"]
                .as_array()
                .is_some_and(|handlers| !handlers.is_empty())
        })
    }));
    let repeat = preview(&catalog, entry, project.path(), Target::ClaudeCode).unwrap();
    assert!(
        repeat
            .files()
            .iter()
            .all(|change| change.action() == Action::Unchanged)
    );
}
