use super::*;

const WRITER: &str =
    "claude-code-templates:cli-tool/components/agents/documentation/technical-writer.md";
const ACCESSIBILITY: &str =
    "claude-code-templates:cli-tool/components/skills/development/accessibility/SKILL.md";

fn entry<'a>(catalog: &'a Catalog, id: &str) -> &'a Entry {
    catalog.entries.iter().find(|entry| entry.id == id).unwrap()
}

fn fixture(_: &Source, variant: &Variant) -> Result<Vec<LoadedFile>, InstallError> {
    Ok(variant.files.iter().map(|asset| LoadedFile {
        path: asset.path.clone(),
        data: if asset.path == variant.path {
            b"---\nname: writer\ndescription: Write clear documentation.\n---\nUse short sentences.\n".to_vec()
        } else {
            b"Reference text.".to_vec()
        },
        executable: asset.executable,
        relative_path: asset.relative_path.clone(),
    }).collect())
}

#[test]
fn global_roots_respect_each_targets_user_directories() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let codex = home.join("custom codex");
    let claude = home.join("custom claude");
    for (target, kind, expected, custom) in [
        (
            Target::Codex,
            Kind::Agent,
            home.join(".codex"),
            codex.clone(),
        ),
        (
            Target::Codex,
            Kind::Skill,
            home.join(".agents"),
            home.join(".agents"),
        ),
        (
            Target::Codex,
            Kind::Command,
            home.join(".agents"),
            home.join(".agents"),
        ),
        (
            Target::ClaudeCode,
            Kind::Agent,
            home.join(".claude"),
            claude.clone(),
        ),
        (
            Target::ClaudeCode,
            Kind::Skill,
            home.join(".claude"),
            claude.clone(),
        ),
    ] {
        assert_eq!(
            resolve_root(target, kind, Some(home.into()), |_| None).unwrap(),
            expected
        );
        assert_eq!(
            resolve_root(target, kind, Some(home.into()), |key| match key {
                "CODEX_HOME" => Some(codex.clone().into()),
                "CLAUDE_CONFIG_DIR" => Some(claude.clone().into()),
                _ => None,
            })
            .unwrap(),
            custom
        );
    }
    assert!(
        resolve_root(Target::Codex, Kind::Agent, Some(home.into()), |_| Some(
            "relative".into()
        ))
        .is_err()
    );
    assert!(resolve_root(Target::Codex, Kind::Agent, None, |_| None).is_err());
}

#[test]
fn global_plan_writes_only_reviewed_files_and_repeats_cleanly() {
    let catalog = Catalog::bundled().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    for target in Target::ALL {
        for (id, kind, subdir) in [
            (WRITER, Kind::Agent, "agents"),
            (ACCESSIBILITY, Kind::Skill, "skills"),
        ] {
            let component = entry(&catalog, id);
            let root = home
                .join(target.to_string())
                .join(project_prefix(target, kind));
            let preview = || preview_at(&catalog, component, target, &root, fixture).unwrap();
            let plan = preview();
            assert!(plan.is_global() && plan.is_installable());
            assert_eq!(plan.destination_root(), root);
            assert_eq!(plan.files().len(), component.variants[0].files.len());
            for change in plan.files() {
                assert!(change.path().starts_with(subdir));
                assert!(!root.join(change.path()).exists());
            }
            assert_eq!(apply(&plan).unwrap(), plan.files().len());
            for change in plan.files() {
                assert_eq!(fs::read(root.join(change.path())).unwrap(), change.after());
            }
            assert!(!preview().is_installable());
            assert!(apply(&plan).is_err());
        }
    }
    let project = home.join("sample-project");
    fs::create_dir(&project).unwrap();
    let plan = preview_with(
        &catalog,
        entry(&catalog, WRITER),
        &project,
        Target::Codex,
        fixture,
    )
    .unwrap();
    assert!(!plan.is_global());
    assert_eq!(plan.destination_root(), project);
    assert_eq!(
        plan.files()[0].path(),
        Path::new(".codex/agents/technical-writer.toml")
    );
}

#[test]
fn changed_companion_and_unsupported_types_stop_before_download() {
    let mut catalog = Catalog::bundled().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap().join(".claude");
    let skill = catalog
        .entries
        .iter_mut()
        .find(|e| e.id == ACCESSIBILITY)
        .unwrap();
    skill.variants[0].files[1].sha256 = "f".repeat(64);
    let writer = catalog.entries.iter().position(|e| e.id == WRITER).unwrap();
    let setting = Entry {
        kind: Kind::Setting,
        ..catalog.entries.swap_remove(writer)
    };
    for (component, reason) in [
        (entry(&catalog, ACCESSIBILITY), "has not been reviewed"),
        (&setting, "component type has no global installation"),
    ] {
        let plan = preview_at(&catalog, component, Target::ClaudeCode, &root, |_, _| {
            panic!("unreviewed download")
        })
        .unwrap();
        assert_eq!(plan.compatibility(), Compatibility::Unsupported);
        assert!(plan.files().is_empty());
        assert!(plan.notes().iter().any(|note| note.contains(reason)));
        assert!(apply(&plan).is_err());
    }
    assert!(!root.exists());
}

#[test]
fn global_targets_and_project_home_share_a_lock_for_the_same_files() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let catalog = Catalog::bundled().unwrap();
    let root = home.join(".agents");
    for target in [Target::ClaudeCode, Target::Codex] {
        let plan = preview_at(
            &catalog,
            entry(&catalog, ACCESSIBILITY),
            target,
            &root,
            fixture,
        )
        .unwrap();
        let guard = lock_project(&home).unwrap();
        assert!(
            apply(&plan)
                .unwrap_err()
                .to_string()
                .contains("already running")
        );
        drop(guard);
        apply(&plan).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn global_scope_rejects_redirects_at_preview_and_apply_and_moved_roots() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let root = home.join(".claude");
    let catalog = Catalog::bundled().unwrap();
    let preview = || {
        preview_at(
            &catalog,
            entry(&catalog, WRITER),
            Target::ClaudeCode,
            &root,
            fixture,
        )
    };
    let absent_plan = preview().unwrap();
    std::os::unix::fs::symlink(outside.path(), &root).unwrap();
    assert!(preview().is_err());
    assert!(apply(&absent_plan).is_err());
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    fs::remove_file(&root).unwrap();

    fs::create_dir(&root).unwrap();
    let existing_plan = preview().unwrap();
    fs::rename(&root, home.join("old-config")).unwrap();
    fs::create_dir(&root).unwrap();
    assert!(
        apply(&existing_plan)
            .unwrap_err()
            .to_string()
            .contains("moved")
    );
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
}

#[test]
fn global_apply_accepts_a_new_configuration_directory_with_unrelated_files() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let root = home.join("new").join(".claude");
    let catalog = Catalog::bundled().unwrap();
    let plan = preview_at(
        &catalog,
        entry(&catalog, WRITER),
        Target::ClaudeCode,
        &root,
        fixture,
    )
    .unwrap();
    assert!(!root.exists());
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("notes.txt"), b"keep").unwrap();
    assert_eq!(apply(&plan).unwrap(), 1);
    assert_eq!(fs::read(root.join("notes.txt")).unwrap(), b"keep");
    assert_eq!(
        fs::read(root.join(plan.files()[0].path())).unwrap(),
        plan.files()[0].after()
    );
}

#[cfg(unix)]
#[test]
fn moving_a_new_configuration_directory_rolls_back_inside_the_pinned_directory() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let root = home.join(".claude");
    let moved = home.join("moved");
    let catalog = Catalog::bundled().unwrap();
    let plan = preview_at(
        &catalog,
        entry(&catalog, ACCESSIBILITY),
        Target::ClaudeCode,
        &root,
        fixture,
    )
    .unwrap();
    assert!(!root.exists());
    let prefix = &plan.global.as_ref().unwrap().prefix;
    let mut created = Vec::new();
    let directory = open_destination(&plan.directory, &plan.project, prefix, &mut created).unwrap();
    let identity = Handle::from_file(directory.try_clone().unwrap().into_std_file()).unwrap();

    let first = &plan.files()[0];
    let result = apply_files(&plan, &directory, || {
        if !moved.exists() && root.join(first.path()).is_file() {
            fs::rename(&root, &moved)?;
            fs::create_dir(&root)?;
        }
        check_directory_identity(&root, &identity)
    });
    assert!(result.unwrap_err().to_string().contains("moved"));
    remove_created_directories(created);
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    assert_eq!(fs::read_dir(&moved).unwrap().count(), 0);
}

#[test]
#[ignore = "read-only report for maintainers reviewing a catalog refresh"]
fn report_global_reviews() {
    let catalog = Catalog::bundled().unwrap();
    let mut stale = 0;
    for line in REVIEWED_VARIANTS.lines() {
        let (recorded, id) = line.split_once(' ').expect("digest and component ID");
        let Some(entry) = catalog.entries.iter().find(|entry| entry.id == id) else {
            println!("Removed: {id}");
            stale += 1;
            continue;
        };
        let source = catalog.source(&entry.source).unwrap();
        let candidates: Vec<_> = entry
            .variants
            .iter()
            .filter_map(|variant| fingerprint(entry, source, variant))
            .collect();
        if !candidates.iter().any(|digest| digest == recorded) {
            println!("Changed: {id}");
            for digest in candidates {
                println!("{digest} {id}");
            }
            stale += 1;
        }
    }
    assert_eq!(stale, 0, "Review the changed or removed variants above.");
}
