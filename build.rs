fn main() {
    let parser = "grammar/src/parser.c";
    let header = "grammar/src/tree_sitter/parser.h";
    println!("cargo:rerun-if-changed={parser}");
    println!("cargo:rerun-if-changed={header}");

    cc::Build::new()
        .include("grammar/src")
        .file(parser)
        .compile("tree-sitter-maki");
}
