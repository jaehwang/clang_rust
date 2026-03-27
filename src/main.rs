use clang::{Clang, Index};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;

type CallGraph = HashMap<String, Vec<(String, String)>>;

#[derive(Deserialize)]
struct CompileCommand {
    command: String,
    file: String,
}

fn parse_compile_commands(path: &str) -> Vec<CompileCommand> {
    let file = File::open(path).expect("Failed to open compile_commands.json");
    let reader = BufReader::new(file);
    serde_json::from_reader(reader).expect("Failed to parse compile_commands.json")
}

fn filter_arguments(command: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut iter = command.split_whitespace().peekable();

    while let Some(arg) = iter.next() {
        if arg.starts_with("-I") || arg.starts_with("-D") || arg.starts_with("-isysroot") || arg.starts_with("-isystem") {
            if arg.len() > 2 && !arg.starts_with("-isysroot") && !arg.starts_with("-isystem") {
                args.push(arg.to_string());
            } else {
                args.push(arg.to_string());
                if let Some(path) = iter.peek() {
                    args.push(path.to_string());
                    iter.next();
                }
            }
        }
    }

    args
}

fn get_callee_name(entity: &clang::Entity) -> Option<(String, String)> {
    let function = entity.get_reference()?;
    let name = function.get_name()?;
    let location = function.get_location()?.get_file_location();
    let filepath = location.file?.get_path().to_str()?.to_string();
    Some((name, filepath))
}

fn traverse_entity(entity: &clang::Entity, call_graph: &mut CallGraph, current_function: Option<&str>) {
    if entity.get_kind() == clang::EntityKind::FunctionDecl {
        if let Some(name) = entity.get_name() {
            let filepath = entity.get_location().unwrap().get_file_location().file;
            let filepath_str = filepath.map_or("".to_string(), |f| f.get_path().to_str().unwrap().to_string());
            let lineno = entity.get_location().unwrap().get_file_location().line;

            let name_str = name.to_string() + " (" + &filepath_str + ":" + &lineno.to_string() + ")";

            call_graph.entry(name_str.clone()).or_default();
            for child in entity.get_children() {
                traverse_entity(&child, call_graph, Some(&name_str));
            }
        }
    } else if entity.get_kind() == clang::EntityKind::CallExpr {
        if let Some((callee_name, callee_file)) = get_callee_name(entity) {
            if let Some(caller_name) = current_function {
                call_graph.entry(caller_name.to_string()).or_default().push((callee_name.to_string(), callee_file));
            }
        }
    } else {
        for child in entity.get_children() {
            traverse_entity(&child, call_graph, current_function);
        }
    }
}

fn print_call_graph(call_graph: &CallGraph) {
    for (caller, callees) in call_graph {
        for (callee, file) in callees {
            println!("{} -> {} ({})", caller, callee, file);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: {} <compile_commands.json>", args[0]);
        std::process::exit(1);
    }
    let compile_commands_json = &args[1];

    let compile_commands = parse_compile_commands(compile_commands_json);

    let clang = Clang::new().unwrap();
    let index = Index::new(&clang, false, false);

    let mut call_graph: CallGraph = HashMap::new();

    for command in compile_commands {
        let arguments = filter_arguments(&command.command);
        let tu = index.parser(&command.file)
            .arguments(&arguments)
            .parse()
            .expect("Failed to parse file");

        traverse_entity(&tu.get_entity(), &mut call_graph, None);
    }

    print_call_graph(&call_graph);
}
