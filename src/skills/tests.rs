//! Tests for reading skill folders and their frontmatter.

use std::path::Path;

use super::scan::{
    Group, HOME_GROUPS, PROJECT_GROUPS, Skill, collect, field, frontmatter, search, skill,
};
use crate::skills::grouped;

fn found(name: &str, group: Group) -> Skill {
    Skill {
        name: name.to_string(),
        summary: "A skill".to_string(),
        folder: Path::new("/tmp").join(name),
        group,
    }
}

#[test]
fn a_frontmatter_gives_its_keys_in_order() {
    let header = frontmatter("---\nname: refactor\ndescription: clean the code\n---\n# Body\n");
    assert_eq!(header.len(), 2);
    assert_eq!(header[0], ("name".into(), "refactor".into()));
    assert_eq!(header[1].1, "clean the code");
}

#[test]
fn a_file_without_a_frontmatter_gives_no_keys() {
    assert!(frontmatter("# Just a skill\n\nno header\n").is_empty());
    assert!(frontmatter("").is_empty());
    assert!(frontmatter("---\nname: unterminated\n").len() == 1);
}

#[test]
fn a_continuation_line_joins_the_key_above_it() {
    let header = frontmatter("---\ndescription: first line\n  second line\nname: x\n---\n");
    assert_eq!(field(&header, "description", ""), "first line second line");
    assert_eq!(field(&header, "name", ""), "x");
}

#[test]
fn quotes_and_block_scalars_leave_the_value() {
    let header = frontmatter("---\nname: \"quoted\"\nsummary: 'single'\nbody: >\n---\n");
    assert_eq!(field(&header, "name", ""), "quoted");
    assert_eq!(field(&header, "summary", ""), "single");
    assert_eq!(field(&header, "body", "fallback"), "fallback");
}

#[test]
fn an_empty_name_takes_the_folder_name() {
    let text = "---\nname:\ndescription: does things\n---\n";
    let made = skill(Path::new("/tmp/skills/refactor"), text, Group::Shared).unwrap();
    assert_eq!(made.name, "refactor");
    assert_eq!(made.summary, "does things");
    assert_eq!(made.file(), Path::new("/tmp/skills/refactor/SKILL.md"));
}

#[test]
fn the_same_folder_joins_once_and_groups_sort() {
    let mut skills = Vec::new();
    let mut one = found("zeta", Group::Shared);
    collect(&mut skills, one.clone());
    one.name = "changed".into();
    collect(&mut skills, one);
    assert_eq!(skills.len(), 1);
    collect(&mut skills, found("alpha", Group::Project));
    collect(&mut skills, found("beta", Group::Claude));
    let names: Vec<_> = skills.iter().map(|skill| skill.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["alpha", "zeta", "beta"],
        "project, shared, claude"
    );
}

#[test]
fn search_matches_name_or_summary_without_case() {
    let mut skills = vec![
        found("Refactor", Group::Shared),
        found("test", Group::Codex),
    ];
    skills[1].summary = "Writes TESTS".into();
    assert_eq!(search(&skills, "REF").len(), 1);
    assert_eq!(search(&skills, "tests").len(), 1);
    assert_eq!(search(&skills, "  ").len(), 2);
    assert!(search(&skills, "absent").is_empty());
}

#[test]
fn the_folder_tables_name_the_agents() {
    assert_eq!(HOME_GROUPS.len(), 5);
    assert_eq!(PROJECT_GROUPS.len(), 5);
    assert!(
        HOME_GROUPS
            .iter()
            .all(|(folder, _)| folder.starts_with('.'))
    );
    assert!(
        PROJECT_GROUPS
            .iter()
            .all(|(_, group)| *group == Group::Project)
    );
    assert_eq!(Group::Shared.title(), "Shared skills");
    assert!(Group::Project.rank() < Group::Hermes.rank());
}

#[test]
fn grouped_keeps_each_skill_once_under_its_group_in_rank_order() {
    let skills = vec![
        found("z", Group::Hermes),
        found("a", Group::Project),
        found("b", Group::Shared),
        found("c", Group::Project),
    ];
    let groups = grouped(&skills);
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].0, Group::Project);
    assert_eq!(groups[0].1.len(), 2);
    assert_eq!(groups[1].0, Group::Shared);
    assert_eq!(groups[2].0, Group::Hermes);
    assert!(grouped(&[]).is_empty());
}
