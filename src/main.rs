use egg::Runner;

use crate::language::{init_assumptions, rewrites::rewrites};

mod language;

fn main() {
    env_logger::init();
    init_assumptions(true, true, true);
    let pyc = std::fs::read("equiv1.pyc").unwrap();
    let region = cpybc::unmarshal::Unmarshaller::loads(&pyc[16..]).unwrap();
    let region =
        cpybc::abstract_interpretation::eval::eval314(region.construct().unwrap()).unwrap();
    let (root1, mut graph) = language::parse::parse_from_region(&region);
    let root1 = graph.id_to_expr(root1);
    let pyc = std::fs::read("equiv2.pyc").unwrap();
    let region = cpybc::unmarshal::Unmarshaller::loads(&pyc[16..]).unwrap();
    let region =
        cpybc::abstract_interpretation::eval::eval314(region.construct().unwrap()).unwrap();
    let root2 = language::parse::parse_into_graph(&region, &mut graph);
    let root2 = graph.id_to_expr(root2);
    let pyc = std::fs::read("not_equiv.pyc").unwrap();
    let region = cpybc::unmarshal::Unmarshaller::loads(&pyc[16..]).unwrap();
    let region =
        cpybc::abstract_interpretation::eval::eval314(region.construct().unwrap()).unwrap();
    let root3 = language::parse::parse_into_graph(&region, &mut graph);
    let root3 = graph.id_to_expr(root3);
    let mut runner = Runner::default()
        .with_expr(&root1)
        .with_expr(&root2)
        .with_expr(&root3)
        .with_egraph(graph)
        .run(rewrites().as_slice());

    runner.egraph.dot().to_dot("example.dot").unwrap();
    println!("{:#?}", runner.egraph);
    assert_eq!(
        runner
            .egraph
            .find(runner.egraph.lookup_expr(&root1).unwrap()),
        runner
            .egraph
            .find(runner.egraph.lookup_expr(&root2).unwrap())
    );
    assert_ne!(
        runner
            .egraph
            .find(runner.egraph.lookup_expr(&root1).unwrap()),
        runner
            .egraph
            .find(runner.egraph.lookup_expr(&root3).unwrap())
    );

    let explanation = runner.explain_equivalence(&root1, &root2);
    println!("{}", explanation.get_string_with_let());
}
