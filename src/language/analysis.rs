use std::{collections::HashSet, ops::BitOr};

use egg::{Analysis, EGraph, Id, Language, Symbol};
use ordered_float::NotNan;

use crate::language::{
    FloatInner, Place, Python, StringInner, get_assume_builtins_not_overriden,
    get_assume_no_dunder_effects,
};

#[derive(Debug)]
pub(crate) struct PythonAnalysis {
    // TODO: make this only represent valid consts
    pub as_const: Option<Python>,
    pub effect_tag: EffectTag,
}

#[derive(Debug, Clone)]
pub(crate) enum EffectTag {
    Effectless,
    EffectlessUpToDunderAll,
    EffectfulAll,
    Effects(HashSet<Effect>),
    SingleEffect(Effect),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Effect {
    IO,
    // Probably worth tracking reads and writes at some point, but this is
    // sufficient for the rewrites that I use
    TouchesVar(Id),
    ControlFlow,
}

impl BitOr for EffectTag {
    type Output = EffectTag;

    fn bitor(self, rhs: Self) -> Self::Output {
        match (self, rhs) {
            (EffectTag::Effectless, other) | (other, EffectTag::Effectless) => other,
            (EffectTag::EffectlessUpToDunderAll, other)
            | (other, EffectTag::EffectlessUpToDunderAll)
                if get_assume_no_dunder_effects() =>
            {
                other
            }
            (EffectTag::EffectlessUpToDunderAll, _) | (_, EffectTag::EffectlessUpToDunderAll) => {
                EffectTag::EffectlessUpToDunderAll
            }
            (EffectTag::EffectfulAll, _) | (_, EffectTag::EffectfulAll) => EffectTag::EffectfulAll,
            (EffectTag::Effects(lhs), EffectTag::Effects(rhs)) => {
                EffectTag::Effects(lhs.into_iter().chain(rhs.into_iter()).collect())
            }
            (EffectTag::Effects(many), EffectTag::SingleEffect(single))
            | (EffectTag::SingleEffect(single), EffectTag::Effects(many)) => {
                EffectTag::Effects(many.into_iter().chain(Some(single)).collect())
            }
            (EffectTag::SingleEffect(lhs), EffectTag::SingleEffect(rhs)) => {
                let mut set = HashSet::new();
                set.insert(lhs);
                set.insert(rhs);
                EffectTag::Effects(set)
            }
        }
    }
}

impl EffectTag {
    pub(crate) fn equiv(&self, other: &Self) -> bool {
        match (self, other) {
            (EffectTag::Effectless, EffectTag::Effectless) => true,
            (EffectTag::EffectlessUpToDunderAll, EffectTag::Effectless)
            | (EffectTag::Effectless, EffectTag::EffectlessUpToDunderAll) => {
                get_assume_no_dunder_effects()
            }
            (EffectTag::EffectlessUpToDunderAll, EffectTag::EffectfulAll)
            | (EffectTag::EffectfulAll, EffectTag::EffectlessUpToDunderAll) => {
                !get_assume_no_dunder_effects()
            }
            (EffectTag::EffectlessUpToDunderAll, EffectTag::EffectlessUpToDunderAll) => true,
            (EffectTag::EffectfulAll, EffectTag::EffectfulAll) => true,
            (EffectTag::Effects(lhs), EffectTag::Effects(rhs)) => {
                if lhs.len() != rhs.len() {
                    return false;
                }
                for item in lhs {
                    if !rhs.contains(item) {
                        return false;
                    }
                }
                return true;
            }
            (EffectTag::SingleEffect(lhs), EffectTag::SingleEffect(rhs)) => lhs == rhs,
            _ => false,
        }
    }

    pub(crate) fn intersects(&self, other: &Self) -> bool {
        match (self, other) {
            (EffectTag::Effectless, _) | (_, EffectTag::Effectless) => false,
            (EffectTag::EffectfulAll, _) | (_, EffectTag::EffectfulAll) => true,
            (EffectTag::SingleEffect(lhs), EffectTag::SingleEffect(rhs)) => lhs == rhs,
            (EffectTag::EffectlessUpToDunderAll, _) | (_, EffectTag::EffectlessUpToDunderAll) => {
                !get_assume_no_dunder_effects()
            }
            (EffectTag::SingleEffect(single), EffectTag::Effects(many))
            | (EffectTag::Effects(many), EffectTag::SingleEffect(single)) => many.contains(single),
            (EffectTag::Effects(lhs), EffectTag::Effects(rhs)) => {
                for item in lhs {
                    if rhs.contains(item) {
                        return true;
                    }
                }
                return false;
            }
        }
    }

    pub(crate) fn contains_control_flow(&self) -> bool {
        match self {
            EffectTag::SingleEffect(Effect::ControlFlow) => true,
            EffectTag::Effects(effects) => effects.contains(&Effect::ControlFlow),
            EffectTag::EffectfulAll => true,
            EffectTag::EffectlessUpToDunderAll => !get_assume_no_dunder_effects(),
            _ => false,
        }
    }

    pub(crate) fn contains_visible_effect(&self) -> bool {
        match self {
            EffectTag::SingleEffect(Effect::IO | Effect::ControlFlow) => true,
            EffectTag::Effects(effects) => {
                effects.contains(&Effect::ControlFlow) | effects.contains(&Effect::IO)
            }
            EffectTag::EffectfulAll => true,
            EffectTag::EffectlessUpToDunderAll => !get_assume_no_dunder_effects(),
            _ => false,
        }
    }
}

#[derive(Default)]
pub(crate) struct PythonAnalysisRoot;
impl Analysis<Python> for PythonAnalysisRoot {
    type Data = PythonAnalysis;

    fn make(egraph: &mut egg::EGraph<Python, Self>, enode: &Python, id: egg::Id) -> Self::Data {
        let as_const = match enode {
            Python::Null => Some(Python::Null),
            Python::None => Some(Python::None),
            Python::True => Some(Python::True),
            Python::False => Some(Python::False),
            Python::StopIter => Some(Python::StopIter),
            Python::Ellipsis => Some(Python::Ellipsis),
            Python::SmallInt(n) => Some(Python::SmallInt(*n)),
            Python::Float(f) => Some(Python::Float(f.clone())),
            Python::Complex(c) => Some(Python::Complex(c.clone())),
            Python::Bytes(b) => Some(Python::Bytes(b.clone())),
            Python::Str(s) => Some(Python::Str(s.clone())),
            Python::Tuple(t) => Some(Python::Tuple(t.clone())),
            Python::List(l) => Some(Python::List(l.clone())),
            Python::Dict(d) => Some(Python::Dict(d.clone())),
            Python::Set(s) => Some(Python::Set(s.clone())),
            Python::FrozenSet(s) => Some(Python::FrozenSet(s.clone())),
            Python::Load(_) => None,
            Python::Negative(_) => None,
            Python::LogicalNot(_) => None,
            Python::Invert(_) => None,
            Python::Add(ids) => handle_add(ids, egraph),
            Python::Sub(ids) => handle_sub(ids, egraph),
            Python::Mul(ids) => handle_mul(ids, egraph),
            Python::Power(ids) => handle_pow(ids, egraph),
            Python::Div(ids) => handle_div(ids, egraph),
            Python::FloorDiv(ids) => handle_floor_div(ids, egraph),
            Python::Remainder(ids) => handle_rem(ids, egraph),
            Python::Matmul(_) => None,
            Python::And(_) => None,
            Python::Or(_) => None,
            Python::Xor(_) => None,
            Python::LShift(_) => None,
            Python::RShift(_) => None,
            Python::InplaceAdd(_) => None,
            Python::InplaceSub(_) => None,
            Python::InplaceMul(_) => None,
            Python::InplacePower(_) => None,
            Python::InplaceDiv(_) => None,
            Python::InplaceFloorDiv(_) => None,
            Python::InplaceRemainder(_) => None,
            Python::InplaceMatmul(_) => None,
            Python::InplaceAnd(_) => None,
            Python::InplaceOr(_) => None,
            Python::InplaceXor(_) => None,
            Python::InplaceLShift(_) => None,
            Python::InplaceRShift(_) => None,
            Python::Subscript(_) => None,
            Python::Eq(_) => None,
            Python::Ne(_) => None,
            Python::Gt(_) => None,
            Python::Lt(_) => None,
            Python::GtEq(_) => None,
            Python::LtEq(_) => None,
            Python::Is(_) => None,
            Python::ToBool(_) => None,
            Python::ToIter(_) => None,
            Python::ToAwaitable(_) => None,
            Python::ToAsyncIter(_) => None,
            Python::MakeFunction(_) => None,
            Python::Call(_) => None,
            Python::Store(_) => None,
            Python::Return(_) => None,
            Python::If(_) => None,
            Python::Jump(_) => None,
            Python::Block(_) => None,
            Python::Place(_) => None,
        };
        let effect_tag = effect_from_enode(egraph, enode);
        PythonAnalysis {
            as_const,
            effect_tag,
        }
    }

    fn merge(&mut self, a: &mut Self::Data, b: Self::Data) -> egg::DidMerge {
        let mut merge_left = false;
        let mut merge_right = false;
        match (&mut a.as_const, b.as_const) {
            (None, None) => {}
            (None, Some(v)) => {
                a.as_const = Some(v);
                merge_left = true;
            }
            (Some(_), None) => {
                merge_right = true;
            }
            (Some(a_const), Some(b_const)) => {
                if a_const != &b_const {
                    panic!("Tried to merge nodes that equal different consts")
                }
            }
        }

        // if !a.effect_tag.equiv(&b.effect_tag) {
        //     panic!(
        //         "Tried to merge two equivalence classes with different tagged effects, which is definitely a bug: a={a:#?}, b={b:#?}",
        //     )
        // }

        egg::DidMerge(merge_left, merge_right)
    }

    fn modify(egraph: &mut EGraph<Python, Self>, id: Id) {
        if do_const_prop(egraph, id) {
            return;
        }
        do_block_reordering(egraph, id)
    }
}

fn do_const_prop(egraph: &mut EGraph<Python, PythonAnalysisRoot>, id: Id) -> bool {
    let PythonAnalysis {
        as_const: Some(as_const),
        effect_tag: _,
    } = &egraph[id].data
    else {
        return false;
    };
    let as_const = egraph.add(as_const.clone());
    egraph.union(id, as_const);
    egraph[id].nodes.retain(|n| n.is_leaf());
    return true;
}

fn do_block_reordering(egraph: &mut EGraph<Python, PythonAnalysisRoot>, id: Id) {
    fn reorder(
        egraph: &EGraph<Python, PythonAnalysisRoot>,
        block: &[Id],
        equivalents: &mut Vec<Python>,
    ) {
        for first_idx in 0..block.len() - 1 {
            let first_tag = &egraph[block[first_idx]].data.effect_tag;
            let second_tag = &egraph[block[first_idx + 1]].data.effect_tag;
            if !first_tag.contains_control_flow()
                && !second_tag.contains_control_flow()
                && !first_tag.intersects(second_tag)
            {
                let mut equivalent: Vec<Id> = block.into();
                let [r, l] = equivalent
                    .get_disjoint_mut([first_idx, first_idx + 1])
                    .expect("Equivalents should have first_idx and first_idx + 1 in it");
                std::mem::swap(r, l);
                equivalents.push(Python::Block(equivalent))
            }
        }
    }
    let mut v = Vec::new();
    for node in egraph[id].nodes.iter() {
        match node {
            Python::Block(block) => reorder(egraph, &block, &mut v),
            _ => return,
        }
    }
    for node in v {
        let new = egraph.add(node);
        egraph.union_trusted(new, id, "Rearranged mutually pure statements");
    }
}

fn effect_from_enode(egraph: &mut EGraph<Python, PythonAnalysisRoot>, enode: &Python) -> EffectTag {
    match enode {
        Python::Null => EffectTag::Effectless,
        Python::None => EffectTag::Effectless,
        Python::True => EffectTag::Effectless,
        Python::False => EffectTag::Effectless,
        Python::StopIter => EffectTag::Effectless,
        Python::Ellipsis => EffectTag::Effectless,
        Python::SmallInt(_) => EffectTag::Effectless,
        Python::Float(_) => EffectTag::Effectless,
        Python::Complex(_) => EffectTag::Effectless,
        Python::Bytes(_) => EffectTag::Effectless,
        Python::Str(_) => EffectTag::Effectless,
        Python::Tuple(_) => EffectTag::Effectless,
        Python::List(_) => EffectTag::Effectless,
        Python::Dict(_) => EffectTag::Effectless,
        Python::Set(_) => EffectTag::Effectless,
        Python::FrozenSet(_) => EffectTag::Effectless,
        Python::Load(place) => match egraph[*place].leaves().next() {
            Some(Python::Place(_)) => EffectTag::SingleEffect(Effect::TouchesVar(*place)),
            _ => EffectTag::EffectlessUpToDunderAll,
        },
        Python::Negative(_) => EffectTag::EffectlessUpToDunderAll,
        Python::LogicalNot(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Invert(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Add(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Sub(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Mul(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Power(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Div(_) => EffectTag::EffectlessUpToDunderAll,
        Python::FloorDiv(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Remainder(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Matmul(_) => EffectTag::EffectlessUpToDunderAll,
        Python::And(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Or(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Xor(_) => EffectTag::EffectlessUpToDunderAll,
        Python::LShift(_) => EffectTag::EffectlessUpToDunderAll,
        Python::RShift(_) => EffectTag::EffectlessUpToDunderAll,
        Python::InplaceAdd([v, _]) => effect_for(*v, egraph),
        Python::InplaceSub([v, _]) => effect_for(*v, egraph),
        Python::InplaceMul([v, _]) => effect_for(*v, egraph),
        Python::InplacePower([v, _]) => effect_for(*v, egraph),
        Python::InplaceDiv([v, _]) => effect_for(*v, egraph),
        Python::InplaceFloorDiv([v, _]) => effect_for(*v, egraph),
        Python::InplaceRemainder([v, _]) => effect_for(*v, egraph),
        Python::InplaceMatmul([v, _]) => effect_for(*v, egraph),
        Python::InplaceAnd([v, _]) => effect_for(*v, egraph),
        Python::InplaceOr([v, _]) => effect_for(*v, egraph),
        Python::InplaceXor([v, _]) => effect_for(*v, egraph),
        Python::InplaceLShift([v, _]) => effect_for(*v, egraph),
        Python::InplaceRShift([v, _]) => effect_for(*v, egraph),
        Python::Subscript(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Eq(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Ne(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Gt(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Lt(_) => EffectTag::EffectlessUpToDunderAll,
        Python::GtEq(_) => EffectTag::EffectlessUpToDunderAll,
        Python::LtEq(_) => EffectTag::EffectlessUpToDunderAll,
        Python::Is(_) => EffectTag::Effectless,
        Python::ToBool(_) => EffectTag::EffectlessUpToDunderAll,
        Python::ToIter(_) => EffectTag::EffectlessUpToDunderAll,
        Python::ToAwaitable(_) => EffectTag::EffectlessUpToDunderAll,
        Python::ToAsyncIter(_) => EffectTag::EffectlessUpToDunderAll,
        Python::MakeFunction(_) => EffectTag::Effectless,
        Python::Call(ids) => effects_for_call(ids.as_slice(), egraph),
        Python::Store([expr, place]) => {
            egraph[*expr].data.effect_tag.clone()
                | match egraph[*place].leaves().next() {
                    Some(Python::Place(_)) => EffectTag::SingleEffect(Effect::TouchesVar(*place)),
                    _ => EffectTag::EffectlessUpToDunderAll,
                }
        }
        Python::Return(_) => EffectTag::SingleEffect(Effect::ControlFlow),
        Python::If(_) => EffectTag::SingleEffect(Effect::ControlFlow),
        Python::Jump(block) => egraph[*block].data.effect_tag.clone(),
        Python::Block(ids) => ids.iter().fold(EffectTag::Effectless, |tag, id| {
            tag | egraph[*id].data.effect_tag.clone()
        }),
        Python::Place(_) => EffectTag::Effectless,
    }
}

fn effect_for(id: Id, graph: &EGraph<Python, PythonAnalysisRoot>) -> EffectTag {
    match graph[id].leaves().next() {
        Some(_) => EffectTag::SingleEffect(Effect::TouchesVar(id)),
        // I think this is impossible but good to be safe
        None => EffectTag::EffectfulAll,
    }
}

fn effects_for_call(ids: &[Id], egraph: &EGraph<Python, PythonAnalysisRoot>) -> EffectTag {
    match ids {
        [func, receiver, args @ ..] => {
            let func = effects_for_func(*func, egraph);
            let receiver = egraph[*receiver].data.effect_tag.clone();
            args.iter().fold(func | receiver, |tag, id| {
                tag | egraph[*id].data.effect_tag.clone()
            })
        }
        _ => {
            unreachable!()
        }
    }
}

fn effects_for_func(id: Id, egraph: &EGraph<Python, PythonAnalysisRoot>) -> EffectTag {
    if !get_assume_builtins_not_overriden() {
        // If any builtins are overwritten then we can't do any useful analysis
        return EffectTag::EffectfulAll;
    }
    for option in egraph[id].nodes.iter() {
        let Python::Load(option) = option else {
            continue;
        };
        let base = &egraph[id].data.effect_tag;
        for option in egraph[*option].leaves() {
            match option {
                Python::Place(Place::Global(s))
                    if s.as_str() == "print" || s.as_str() == "input" =>
                {
                    return EffectTag::SingleEffect(Effect::IO) | base.clone();
                }
                _ => continue,
            }
        }
    }
    // If we can't tell any greater detail we have to pessimistically assume it effects everything
    return EffectTag::EffectfulAll;
}

fn handle_add(
    [lhs, rhs]: &[Id; 2],
    egraph: &mut EGraph<Python, PythonAnalysisRoot>,
) -> Option<Python> {
    let lhs = (&egraph[*lhs].data.as_const).as_ref()?;
    let rhs = (&egraph[*rhs].data.as_const).as_ref()?;
    let folded = match (lhs, rhs) {
        (Python::SmallInt(lhs), Python::SmallInt(rhs)) => Python::SmallInt(lhs + rhs),
        (Python::Float(FloatInner(lhs)), Python::Float(FloatInner(rhs))) => {
            Python::Float(FloatInner(lhs + rhs))
        }
        (Python::SmallInt(lhs), Python::Float(FloatInner(rhs))) => {
            Python::Float(FloatInner(NotNan::new(*lhs as f64).ok()? + rhs))
        }
        (Python::Float(FloatInner(lhs)), Python::SmallInt(rhs)) => {
            Python::Float(FloatInner(lhs + NotNan::new(*rhs as f64).ok()?))
        }
        // TODO: bother with the ones for complex numbers
        (Python::Str(lhs), Python::Str(rhs)) => {
            let lhs = lhs.0.as_str();
            let rhs = rhs.0.as_str();
            Python::Str(StringInner(Symbol::new(format!("{lhs}{rhs}"))))
        }
        _ => return None,
    };
    Some(folded)
}

fn handle_sub(
    [lhs, rhs]: &[Id; 2],
    egraph: &mut EGraph<Python, PythonAnalysisRoot>,
) -> Option<Python> {
    let lhs = (&egraph[*lhs].data.as_const).as_ref()?;
    let rhs = (&egraph[*rhs].data.as_const).as_ref()?;
    let folded = match (lhs, rhs) {
        (Python::SmallInt(lhs), Python::SmallInt(rhs)) => Python::SmallInt(lhs - rhs),
        (Python::Float(FloatInner(lhs)), Python::Float(FloatInner(rhs))) => {
            Python::Float(FloatInner(lhs - rhs))
        }
        (Python::SmallInt(lhs), Python::Float(FloatInner(rhs))) => {
            Python::Float(FloatInner(NotNan::new(*lhs as f64).ok()? - rhs))
        }
        (Python::Float(FloatInner(lhs)), Python::SmallInt(rhs)) => {
            Python::Float(FloatInner(lhs - NotNan::new(*rhs as f64).ok()?))
        }
        // TODO: bother with the ones for complex numbers
        _ => return None,
    };
    Some(folded)
}

fn handle_mul(
    [lhs, rhs]: &[Id; 2],
    egraph: &mut EGraph<Python, PythonAnalysisRoot>,
) -> Option<Python> {
    let lhs = (&egraph[*lhs].data.as_const).as_ref()?;
    let rhs = (&egraph[*rhs].data.as_const).as_ref()?;
    let folded = match (lhs, rhs) {
        (Python::SmallInt(lhs), Python::SmallInt(rhs)) => Python::SmallInt(lhs + rhs),
        (Python::Float(FloatInner(lhs)), Python::Float(FloatInner(rhs))) => {
            Python::Float(FloatInner(lhs + rhs))
        }
        (Python::SmallInt(lhs), Python::Float(FloatInner(rhs))) => {
            Python::Float(FloatInner(NotNan::new(*lhs as f64).ok()? + rhs))
        }
        (Python::Float(FloatInner(lhs)), Python::SmallInt(rhs)) => {
            Python::Float(FloatInner(lhs + NotNan::new(*rhs as f64).ok()?))
        }
        (Python::Str(s), Python::SmallInt(n)) => {
            let s = s.0.as_str();
            let mut buf = String::with_capacity(s.len());
            for _ in 0..*n {
                buf.push_str(s);
            }
            Python::Str(StringInner(Symbol::new(buf.as_str())))
        }
        // TODO: bother with the ones for complex numbers
        _ => return None,
    };
    Some(folded)
}

fn handle_pow(
    [lhs, rhs]: &[Id; 2],
    egraph: &mut EGraph<Python, PythonAnalysisRoot>,
) -> Option<Python> {
    let lhs = (&egraph[*lhs].data.as_const).as_ref()?;
    let rhs = (&egraph[*rhs].data.as_const).as_ref()?;
    let folded = match (lhs, rhs) {
        (Python::SmallInt(lhs), Python::SmallInt(rhs))
            if *rhs >= 0 && *rhs <= (u32::MAX as i64) =>
        {
            Python::SmallInt(lhs.pow(*rhs as u32))
        }
        (Python::Float(FloatInner(lhs)), Python::Float(FloatInner(rhs))) => {
            Python::Float(FloatInner(NotNan::new(lhs.powf(rhs.into_inner())).ok()?))
        }
        (Python::SmallInt(lhs), Python::Float(FloatInner(rhs))) => Python::Float(FloatInner(
            NotNan::new((*lhs as f64).powf(rhs.into_inner())).ok()?,
        )),
        (Python::Float(FloatInner(lhs)), Python::SmallInt(rhs)) if *rhs <= i32::MAX as i64 => {
            Python::Float(FloatInner(NotNan::new(lhs.powi(*rhs as i32)).ok()?))
        }
        // TODO: bother with the ones for complex numbers
        _ => return None,
    };
    Some(folded)
}

fn handle_div(
    [lhs, rhs]: &[Id; 2],
    egraph: &mut EGraph<Python, PythonAnalysisRoot>,
) -> Option<Python> {
    let lhs = (&egraph[*lhs].data.as_const).as_ref()?;
    let rhs = (&egraph[*rhs].data.as_const).as_ref()?;
    let folded = match (lhs, rhs) {
        (Python::SmallInt(lhs), Python::SmallInt(rhs)) => {
            if lhs % rhs == 0 {
                Python::SmallInt(lhs / rhs)
            } else {
                Python::Float(FloatInner(NotNan::new(*lhs as f64 / *rhs as f64).ok()?))
            }
        }
        (Python::Float(FloatInner(lhs)), Python::Float(FloatInner(rhs))) => {
            Python::Float(FloatInner(lhs / rhs))
        }
        (Python::SmallInt(lhs), Python::Float(FloatInner(rhs))) => {
            Python::Float(FloatInner(NotNan::new(*lhs as f64).ok()? / rhs))
        }
        (Python::Float(FloatInner(lhs)), Python::SmallInt(rhs)) => {
            Python::Float(FloatInner(lhs / NotNan::new(*rhs as f64).ok()?))
        }
        // TODO: bother with the ones for complex numbers
        _ => return None,
    };
    Some(folded)
}

fn handle_floor_div(
    [lhs, rhs]: &[Id; 2],
    egraph: &mut EGraph<Python, PythonAnalysisRoot>,
) -> Option<Python> {
    let lhs = (&egraph[*lhs].data.as_const).as_ref()?;
    let rhs = (&egraph[*rhs].data.as_const).as_ref()?;
    let folded = match (lhs, rhs) {
        (Python::SmallInt(lhs), Python::SmallInt(rhs)) => Python::SmallInt(lhs / rhs),
        (Python::Float(FloatInner(lhs)), Python::Float(FloatInner(rhs))) => {
            Python::SmallInt((lhs / rhs).into_inner() as i64)
        }
        (Python::SmallInt(lhs), Python::Float(FloatInner(rhs))) => {
            Python::SmallInt((*lhs as f64 / rhs.into_inner()) as i64)
        }
        (Python::Float(FloatInner(lhs)), Python::SmallInt(rhs)) => {
            Python::SmallInt((lhs.into_inner() / *rhs as f64) as i64)
        }
        // TODO: bother with the ones for complex numbers
        _ => return None,
    };
    Some(folded)
}

fn handle_rem(
    [lhs, rhs]: &[Id; 2],
    egraph: &mut EGraph<Python, PythonAnalysisRoot>,
) -> Option<Python> {
    let lhs = (&egraph[*lhs].data.as_const).as_ref()?;
    let rhs = (&egraph[*rhs].data.as_const).as_ref()?;
    let folded = match (lhs, rhs) {
        (Python::SmallInt(lhs), Python::SmallInt(rhs)) => Python::SmallInt(lhs % rhs),
        (Python::Float(FloatInner(lhs)), Python::Float(FloatInner(rhs))) => {
            Python::SmallInt((lhs % rhs).into_inner() as i64)
        }
        (Python::SmallInt(lhs), Python::Float(FloatInner(rhs))) => {
            Python::SmallInt((*lhs as f64 % rhs.into_inner()) as i64)
        }
        (Python::Float(FloatInner(lhs)), Python::SmallInt(rhs)) => {
            Python::SmallInt((lhs.into_inner() % *rhs as f64) as i64)
        }
        // TODO: bother with the ones for complex numbers
        _ => return None,
    };
    Some(folded)
}
