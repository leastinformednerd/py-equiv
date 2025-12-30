use std::time::Duration;

use egg::Runner;

use crate::language::{init_assumptions, rewrites::rewrites};

mod language;

fn main() {
    env_logger::init();
    init_assumptions(true, false, false);
    let pyc = std::fs::read("example1.pyc").unwrap();
    let region = cpybc::unmarshal::Unmarshaller::loads(&pyc[16..]).unwrap();
    let region =
        cpybc::abstract_interpretation::eval::eval314(region.construct().unwrap()).unwrap();
    let (root1, mut graph) = language::parse::parse_from_region(&region);
    let root1 = graph.id_to_expr(root1);
    let pyc = std::fs::read("example2.pyc").unwrap();
    let region = cpybc::unmarshal::Unmarshaller::loads(&pyc[16..]).unwrap();
    let region =
        cpybc::abstract_interpretation::eval::eval314(region.construct().unwrap()).unwrap();
    let root2 = language::parse::parse_into_graph(&region, &mut graph);
    let root2 = graph.id_to_expr(root2);
    let mut runner = Runner::default()
        .with_expr(&root1)
        .with_expr(&root2)
        .with_egraph(graph)
        .with_time_limit(Duration::from_secs(1000)) // so debugger doesn't change behaviour
        .run(rewrites().as_slice());

    let explanation = runner.explain_equivalence(&root1, &root2);
    println!("{}", explanation.get_string_with_let());
    runner.egraph.dot().to_dot("example.dot").unwrap();
}
