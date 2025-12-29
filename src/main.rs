mod language;

fn main() {
    let pyc = std::fs::read("example.pyc").unwrap();
    let region = cpybc::unmarshal::Unmarshaller::loads(&pyc[16..]).unwrap();
    let region =
        cpybc::abstract_interpretation::eval::eval314(region.construct().unwrap()).unwrap();
    let (root, graph) = language::parse::parse_from_region(&region);
    graph.dot().to_dot("example.dot").unwrap();
}
