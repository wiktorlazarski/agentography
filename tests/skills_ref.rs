use std::process::Command;

use engineering_agents_marketplace::{
    catalog::Catalog,
    install::{Target, apply, preview},
};

#[test]
#[ignore = "downloads the pinned Apollo skill and requires skills-ref on PATH"]
fn installed_portable_skill_passes_reference_validation() {
    let catalog = Catalog::bundled().unwrap();
    let entry = catalog
        .entries
        .iter()
        .find(|entry| entry.id == "apollo:skills/rust-best-practices/SKILL.md")
        .expect("catalog should include Apollo's Rust best practices skill");

    for (target, skill) in [
        (Target::Codex, ".agents/skills/rust-best-practices"),
        (Target::ClaudeCode, ".claude/skills/rust-best-practices"),
    ] {
        let project = tempfile::tempdir().unwrap();
        let plan = preview(&catalog, entry, project.path(), target).unwrap();
        assert!(plan.is_installable(), "{:?}", plan.notes());
        apply(&plan).unwrap();
        let status = Command::new("skills-ref")
            .arg("validate")
            .arg(project.path().join(skill))
            .status()
            .expect("skills-ref must be installed for this test");
        assert!(status.success(), "skills-ref rejected {skill}");
    }
}
