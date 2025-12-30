use egg::{EGraph, Id, Rewrite, Subst, rewrite};

use crate::language::{
    Python, analysis::PythonAnalysisRoot, get_assume_builtins_not_overriden,
    get_assume_no_dunder_effects, get_assume_op_axioms,
};

pub fn rewrites() -> Vec<Rewrite<Python, PythonAnalysisRoot>> {
    vec![
        // Arithmetic rules
        rewrite!("add-comm"; "(+ ?a ?b)" => "(+ ?b ?a)" if can_commute_num("?a", "?b")),
        rewrite!("add-assoc-l"; "(+ (+ ?a ?b) ?c))" => "(+ ?a (+ ?b ?c))" if can_add_assoc("?a", "?b", "?c")),
        rewrite!("add-assoc-r"; "(+ ?a (+ ?b ?c))" => "(+ (+ ?a ?b) ?c))" if can_add_assoc("?a", "?b", "?c")),
        rewrite!("mul-comm"; "(* ?a ?b)" => "(* ?b ?a)" if can_commute_num("?a", "?b")),
        rewrite!("mul-assoc-l"; "(* (* ?a ?b) ?c))" => "(* ?a (* ?b ?c))" if can_mul_assoc("?a", "?b", "?c")),
        rewrite!("mul-assoc-r"; "(* ?a (* ?b ?c))" => "(* (* ?a ?b) ?c))" if can_mul_assoc("?a", "?b", "?c")),
        // TODO: write rules for other arithmetic operations and axioms
        rewrite!("bool-call-eq-coerce"; "(bool ?a)" => "(call global@bool null ?a)" if can_assume_no_builtin_overrides()),
        rewrite!("if-to-equal-blocks"; "(if ?a ?b ?b)" => "(block ?a ?b)"),
        rewrite!("if-to-equal-blocks-no-visible-effect-cond"; "(if ?a ?b ?b)" => "?b" if no_visible_effects("?a")),
        rewrite!("block-empty"; "(block ?a)" => "?a"),
    ]
}

/// Not sure why this needs to indirect through this?
fn can_assume_no_builtin_overrides()
-> impl Fn(&mut EGraph<Python, PythonAnalysisRoot>, Id, &Subst) -> bool {
    |_, _, _| get_assume_builtins_not_overriden()
}

/// This checks if `a op b` == `b op a`, assuming that op commutes for integers
/// Effectively this is just checking that a and b are both numbers, since for
/// all operations that
fn can_commute_num(
    lhs: &'static str,
    rhs: &'static str,
) -> impl Fn(&mut EGraph<Python, PythonAnalysisRoot>, Id, &Subst) -> bool {
    use Python as P;
    |graph, _, subst| {
        if get_assume_op_axioms() {
            return true;
        }
        let lhs = subst[lhs.parse().unwrap()];
        let Some(lhs) = &graph[lhs].data.as_const else {
            return false;
        };
        let rhs = subst[rhs.parse().unwrap()];
        let Some(rhs) = &graph[rhs].data.as_const else {
            return false;
        };
        match (lhs, rhs) {
            (
                P::SmallInt(_) | P::Float(_) | P::Complex(_),
                P::SmallInt(_) | P::Float(_) | P::Complex(_),
            ) => true,
            _ => false,
        }
    }
}

fn can_add_assoc(
    a: &'static str,
    b: &'static str,
    c: &'static str,
) -> impl Fn(&mut EGraph<Python, PythonAnalysisRoot>, Id, &Subst) -> bool {
    use Python as P;
    |graph, _, subst| {
        if get_assume_op_axioms() {
            return true;
        }
        let a = subst[a.parse().unwrap()];
        let Some(a) = &graph[a].data.as_const else {
            return false;
        };
        let b = subst[b.parse().unwrap()];
        let Some(b) = &graph[b].data.as_const else {
            return false;
        };
        let c = subst[c.parse().unwrap()];
        let Some(c) = &graph[c].data.as_const else {
            return false;
        };
        match (a, b, c) {
            (
                P::SmallInt(_) | P::Float(_) | P::Complex(_),
                P::SmallInt(_) | P::Float(_) | P::Complex(_),
                P::SmallInt(_) | P::Float(_) | P::Complex(_),
            ) => true,
            (P::Str(_), P::Str(_), P::Str(_)) => true,
            _ => false,
        }
    }
}

fn can_mul_assoc(
    a: &'static str,
    b: &'static str,
    c: &'static str,
) -> impl Fn(&mut EGraph<Python, PythonAnalysisRoot>, Id, &Subst) -> bool {
    use Python as P;
    |graph, _, subst| {
        if get_assume_op_axioms() {
            return true;
        }
        let a = subst[a.parse().unwrap()];
        let Some(a) = &graph[a].data.as_const else {
            return false;
        };
        let b = subst[b.parse().unwrap()];
        let Some(b) = &graph[b].data.as_const else {
            return false;
        };
        let c = subst[c.parse().unwrap()];
        let Some(c) = &graph[c].data.as_const else {
            return false;
        };
        match (a, b, c) {
            (
                P::SmallInt(_) | P::Float(_) | P::Complex(_),
                P::SmallInt(_) | P::Float(_) | P::Complex(_),
                P::SmallInt(_) | P::Float(_) | P::Complex(_),
            ) => true,
            (P::Str(_), P::SmallInt(_), P::SmallInt(_)) => true,
            _ => false,
        }
    }
}

fn can_commute(
    lhs: &'static str,
    rhs: &'static str,
) -> impl Fn(&mut EGraph<Python, PythonAnalysisRoot>, Id, &Subst) -> bool {
    use Python as P;
    |graph, _, subst| {
        if get_assume_op_axioms() {
            return true;
        }
        let lhs = subst[lhs.parse().unwrap()];
        let Some(lhs) = &graph[lhs].data.as_const else {
            return false;
        };
        let rhs = subst[rhs.parse().unwrap()];
        let Some(rhs) = &graph[rhs].data.as_const else {
            return false;
        };
        match (lhs, rhs) {
            (
                P::SmallInt(_) | P::Float(_) | P::Complex(_),
                P::SmallInt(_) | P::Float(_) | P::Complex(_),
            ) => true,
            _ => false,
        }
    }
}

fn no_visible_effects(
    lhs: &'static str,
) -> impl Fn(&mut EGraph<Python, PythonAnalysisRoot>, Id, &Subst) -> bool {
    let lhs = lhs.parse().unwrap();
    move |egraph, _, subst| !egraph[subst[lhs]].data.effect_tag.contains_visible_effect()
}
