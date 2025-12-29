use egg::Analysis;

use crate::language::Python;

#[derive(Default)]
pub(crate) struct PythonAnalysis;
impl Analysis<Python> for PythonAnalysis {
    type Data = ();

    fn make(egraph: &mut egg::EGraph<Python, Self>, enode: &Python, id: egg::Id) -> Self::Data {
        ()
    }

    fn merge(&mut self, a: &mut Self::Data, b: Self::Data) -> egg::DidMerge {
        egg::DidMerge(false, false)
    }
}
