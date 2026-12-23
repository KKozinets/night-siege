//! Каждый текст из lang/ru где-то показывают: забытый ключ пришлось бы зря переводить.
use std::path::Path;

/// Эти группы берут по имени предмета, звука или сложности из data/*.ron.
const DATA: [&str; 7] = ["item", "item.take", "about", "noise", "stray", "mode", "grate"];

fn sources(dir: &Path, out: &mut String) {
    for f in std::fs::read_dir(dir).expect("папка с кодом").flatten().map(|f| f.path()) {
        if f.is_dir() {
            sources(&f, out);
        } else if f.extension().is_some_and(|e| e == "rs") {
            out.push_str(&std::fs::read_to_string(&f).expect("код в UTF-8"));
        }
    }
}

#[test]
fn every_text_is_used() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut code = String::new();
    sources(&root.join("src"), &mut code);
    for c in std::fs::read_dir(root.join("crates")).expect("папка crates").flatten() {
        sources(&c.path().join("src"), &mut code);
    }
    let lists: Vec<&str> = code.split("list!(\"").skip(1).filter_map(|p| p.split('"').next()).chain(DATA).collect();
    let used: std::collections::HashSet<&str> = code.split('"').collect();
    let idle: Vec<&&str> = lang::keys().iter().filter(|k| !used.contains(**k) && !lists.iter().any(|g| k.strip_prefix(g).is_some_and(|k| k.starts_with('.')))).collect();
    assert!(idle.is_empty(), "эти ключи нигде не нужны: {idle:?}");
}
