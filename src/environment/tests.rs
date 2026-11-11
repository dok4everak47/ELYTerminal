//! Tests for the environment probe's parsing; no tool is run.

use std::path::Path;

use super::probe::{
    Tool, VERSION_FILES, Variable, add_tool, exported, mise_tools, requested, tool_versions,
};

#[test]
fn a_version_file_takes_its_first_real_line() {
    assert_eq!(requested("v20.11.0\n"), "20.11.0");
    assert_eq!(requested("# a comment\n\n3.12.1\n"), "3.12.1");
    assert_eq!(requested("\n# only a comment\n"), "");
}

#[test]
fn tool_versions_reads_one_tool_per_line() {
    let tools = tool_versions(
        "# tools\nnodejs 20.11.0\npython 3.12.1\npython 3.11\nruby\n",
        Path::new("/tmp/x/.tool-versions"),
    );
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[0].name, "nodejs");
    assert_eq!(tools[0].requested, "20.11.0");
    assert_eq!(tools[1].name, "python");
    assert_eq!(tools[1].requested, "3.12.1", "the first names it");
}

#[test]
fn a_mise_table_reads_names_and_values_only_inside_tools() {
    let text = "[settings]\nverbose = true\n[tools]\nnode = \"20\"\npython = '3.12'\n# a comment\nbroken\n";
    let tools = mise_tools(text, Path::new("/tmp/x/mise.toml"));
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[0].name, "node");
    assert_eq!(tools[0].requested, "20");
    assert_eq!(tools[1].name, "python");
    assert_eq!(tools[1].requested, "3.12");
}

#[test]
fn exported_names_come_from_export_lines_only() {
    let text = "export FOO=bar\nexport\tBAR = baz\n# export HIDDEN=x\nPATH=/bin\nexport 9BAD=x\nexport GOOD_2='v'\n";
    let names = exported(text, Path::new("/tmp/x/.envrc"));
    assert_eq!(
        names.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(),
        vec!["FOO", "BAR", "GOOD_2"]
    );
}

#[test]
fn the_first_file_to_name_a_tool_wins() {
    let mut tools = Vec::new();
    let one = |name: &str| Tool {
        name: name.to_string(),
        requested: "1".to_string(),
        source: Path::new("/tmp/one").to_path_buf(),
    };
    assert!(add_tool(&mut tools, one("node")));
    assert!(!add_tool(&mut tools, one("node")));
    assert!(add_tool(&mut tools, one("python")));
    assert_eq!(tools.len(), 2);
}

#[test]
fn every_version_file_names_some_tool() {
    assert_eq!(VERSION_FILES.len(), 8);
    for &(file, tool) in VERSION_FILES {
        assert!(file.starts_with('.') && !tool.is_empty(), "{file}");
    }
}

#[test]
fn a_variable_keeps_its_source() {
    let variables = exported("export A=1\n", Path::new("/tmp/x/.envrc"));
    assert_eq!(variables[0].source, Path::new("/tmp/x/.envrc"));
    assert_eq!(
        Variable {
            name: "A".to_string(),
            source: Path::new("/tmp/x/.envrc").to_path_buf(),
        },
        variables[0]
    );
}
