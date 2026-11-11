//! Tests for the `ollama` table parser.

use super::parse::{Model, rows, shown};

fn model(name: &str, size: &str, rest: &str) -> Model {
    Model {
        name: name.to_string(),
        size: size.to_string(),
        rest: rest.to_string(),
    }
}

#[test]
fn list_rows_give_name_size_and_modified() {
    let list = "NAME\tID\tSIZE\tMODIFIED\nllama3.2:3b\t123\t2.0 GB\t2 days ago\nqwen2.5:7b\t456\t4.7 GB\t3 weeks ago\n";
    let models = rows(list);
    assert_eq!(models.len(), 2);
    assert_eq!(models[0], model("llama3.2:3b", "2.0 GB", "2 days ago"));
    assert_eq!(models[1], model("qwen2.5:7b", "4.7 GB", "3 weeks ago"));
}

#[test]
fn ps_rows_take_their_columns_from_the_header() {
    let ps = "NAME\tMODEL\tID\tSIZE\tPROCESSOR\tUNTIL\nllama3.2:3b\tllama3.2:3b\t123\t2.0 GB\t100% CPU\t4m\n";
    let models = rows(ps);
    assert_eq!(models.len(), 1);
    assert_eq!(models[0], model("llama3.2:3b", "2.0 GB", "100% CPU 4m"));
}

#[test]
fn blank_and_header_lines_pass_by() {
    assert!(rows("\nNAME\tID\tSIZE\tMODIFIED\n\n").is_empty());
    let models = rows("name\tid\tsize\tmodified\nqwen\tx\t1 GB\t2\n");
    assert_eq!(models.len(), 1);
    assert_eq!(models[0], model("qwen", "1 GB", "2"));
}

#[test]
fn loaded_models_leave_the_installed_list_once() {
    let loaded = vec![model("llama3.2:3b", "2.0 GB", "100% CPU 4m")];
    let installed = vec![
        model("llama3.2:3b", "2.0 GB", "2 days ago"),
        model("qwen2.5:7b", "4.7 GB", "3 weeks ago"),
    ];
    let rest = shown(&loaded, &installed);
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].name, "qwen2.5:7b");
}

#[test]
fn an_empty_loaded_table_leaves_every_installed_model() {
    let rest = shown(&[], &[model("a", "1 GB", "")]);
    assert_eq!(rest.len(), 1);
}

#[test]
fn a_line_without_a_header_still_reads_its_name() {
    let models = rows("gemma2:2b\t1.6 GB\t5 days ago\n");
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].name, "gemma2:2b");
}
