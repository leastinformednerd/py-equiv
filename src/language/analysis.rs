use egg::Analysis;

use crate::language::Python;

pub(crate) struct PythonAnalysis;
impl Analysis<Python> for PythonAnalysis {
    type Data = ();

    fn make(egraph: &mut egg::EGraph<Python, Self>, enode: &Python, id: egg::Id) -> Self::Data {
        todo!()
    }

    fn merge(&mut self, a: &mut Self::Data, b: Self::Data) -> egg::DidMerge {
        todo!()
    }
}
