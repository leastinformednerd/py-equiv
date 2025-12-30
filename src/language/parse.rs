use std::collections::HashMap;

use cpybc::{
    abstract_interpretation::{
        Block, ControlFlow, Expr, Place as CPyPlace, Statement,
        eval::{EvalledCodeObject, EvalledRegion},
    },
    objects::{CodeObject, PyObject, PyObjectIndex, PyObjectRegion},
    stack_ir::{BinOp, Coercion, Constant, UnaryOp},
};
use egg::{EGraph, Id, Symbol};
use ordered_float::NotNan;

use crate::language::{Place, Python, StringInner, analysis::PythonAnalysisRoot};

pub fn parse_from_region(region: &EvalledRegion) -> (Id, EGraph<Python, PythonAnalysisRoot>) {
    let mut graph = EGraph::default().with_explanations_enabled();
    let id = parse_into_graph(region, &mut graph);
    (id, graph)
}

pub fn parse_into_graph(
    region: &EvalledRegion,
    graph: &mut EGraph<Python, PythonAnalysisRoot>,
) -> Id {
    let mut found = HashMap::new();
    let Some(PyObject::Code(first)) = region.first() else {
        panic!(
            "Expected the root of a region to be a code object, found {:?}",
            region.first()
        );
    };
    parse_const(region, first, graph, &mut found, PyObjectIndex(0))
}

fn parse_const(
    region: &EvalledRegion,
    code_object: &EvalledCodeObject,
    graph: &mut EGraph<Python, PythonAnalysisRoot>,
    found: &mut HashMap<u32, Id>,
    expr: PyObjectIndex,
) -> Id {
    match &region[expr] {
        PyObject::Null => graph.add(Python::Null),
        PyObject::None => graph.add(Python::None),
        PyObject::Bool(b) => graph.add(if *b { Python::True } else { Python::False }),
        PyObject::StopIter => graph.add(Python::StopIter),
        PyObject::Ellipsis => graph.add(Python::Ellipsis),
        PyObject::SmallInt(n) => graph.add(Python::SmallInt(*n)),
        PyObject::LargeInt(items) => todo!(),
        PyObject::Float(f) => graph.add(Python::Float(crate::language::FloatInner(
            NotNan::new(*f).expect("Expected constant floats to be non-nan"),
        ))),
        PyObject::Complex(i, r) => graph.add(Python::Complex(crate::language::ComplexInner(
            NotNan::new(*i).expect("Expected constant floats to be non-nan"),
            NotNan::new(*r).expect("Expected constant floats to be non-nan"),
        ))),
        PyObject::Bytes(items) => graph.add(Python::Bytes(crate::language::BytesObj(Box::leak(
            items.clone(),
        )))),
        PyObject::String(s) => graph.add(Python::Str(StringInner(Symbol::new(s)))),
        PyObject::Tuple(items) => {
            let mut v = Vec::new();
            for item in items.iter().map(|id| *id) {
                let parse = parse_const(region, code_object, graph, found, item);
                v.push(parse);
            }
            let expr = Python::Tuple(v);
            graph.add(expr)
        }
        PyObject::List(items) => {
            let mut v = Vec::new();
            for item in items.iter().map(|id| *id) {
                let parse = parse_const(region, code_object, graph, found, item);
                v.push(parse);
            }
            let expr = Python::List(v);
            graph.add(expr)
        }
        PyObject::Dict(items) => {
            // SAFETY: casting an array of (T,T) to an array of T is fine from
            // the perspective of alignment, so the only thing is to make sure
            // that the total number of bytes in the slice is <= before the
            // cast, which is true.
            let items = unsafe {
                core::slice::from_raw_parts(items.as_ptr() as *const PyObjectIndex, items.len() * 2)
            };
            let mut v = Vec::new();
            for item in items.iter().map(|id| *id) {
                let parse = parse_const(region, code_object, graph, found, item);
                v.push(parse);
            }
            let expr = Python::Tuple(v);
            graph.add(expr)
        }
        PyObject::Set(items) => {
            let mut v = Vec::new();
            for item in items.iter().map(|id| *id) {
                let parse = parse_const(region, code_object, graph, found, item);
                v.push(parse);
            }
            let expr = Python::List(v);
            graph.add(expr)
        }
        PyObject::FrozenSet(items) => {
            let mut v = Vec::new();
            for item in items.iter().map(|id| *id) {
                let parse = parse_const(region, code_object, graph, found, item);
                v.push(parse);
            }
            let expr = Python::List(v);
            graph.add(expr)
        }
        PyObject::Code(code_object) => parse_block(region, code_object, graph, found, 0),
    }
}

fn parse_expr(
    region: &EvalledRegion,
    code_object: &EvalledCodeObject,
    graph: &mut EGraph<Python, PythonAnalysisRoot>,
    found: &mut HashMap<u32, Id>,
    expr: &Expr,
) -> Id {
    match expr {
        Expr::Constant(Constant::ByIndex(idx)) => {
            let idx = code_object.code_object.nth_const(region, *idx as usize);
            parse_const(region, code_object, graph, found, idx)
        }
        Expr::Constant(Constant::SmallInt(n)) => graph.add(Python::SmallInt(*n as i64)),
        Expr::Constant(Constant::None) => graph.add(Python::None),
        Expr::Constant(Constant::Null) => graph.add(Python::Null),
        Expr::Load { from } => {
            let from = parse_place(region, code_object, graph, from);
            graph.add(Python::Load(from))
        }
        Expr::UnaryOp(unary_op, expr) => {
            let cons = match unary_op {
                UnaryOp::Negative => Python::Negative,
                UnaryOp::LogicalNot => Python::LogicalNot,
                UnaryOp::Invert => Python::Invert,
            };
            let expr = parse_expr(region, code_object, graph, found, expr);
            graph.add(cons(expr))
        }
        Expr::BinaryOp { op, lhs, rhs } => {
            let cons = match op {
                BinOp::Add => Python::Add,
                BinOp::Sub => Python::Sub,
                BinOp::Mul => Python::Mul,
                BinOp::Power => Python::Power,
                BinOp::Div => Python::Div,
                BinOp::FloorDiv => Python::FloorDiv,
                BinOp::Remainder => Python::Remainder,
                BinOp::And => Python::And,
                BinOp::Or => Python::Or,
                BinOp::Xor => Python::Xor,
                BinOp::LShift => Python::LShift,
                BinOp::RShift => Python::RShift,
                BinOp::MatMul => Python::Matmul,
                BinOp::InplaceAdd => Python::InplaceAdd,
                BinOp::InplaceSub => Python::InplaceSub,
                BinOp::InplaceMul => Python::InplaceMul,
                BinOp::InplacePower => Python::InplacePower,
                BinOp::InplaceDiv => Python::InplaceDiv,
                BinOp::InplaceFloorDiv => Python::InplaceFloorDiv,
                BinOp::InplaceRemainder => Python::InplaceRemainder,
                BinOp::InplaceAnd => Python::InplaceAnd,
                BinOp::InplaceOr => Python::InplaceOr,
                BinOp::InplaceXor => Python::InplaceXor,
                BinOp::InplaceLShift => Python::InplaceLShift,
                BinOp::InplaceRShift => Python::InplaceRShift,
                BinOp::InplaceMatMul => Python::InplaceMatmul,
                BinOp::Subscript => Python::Subscript,
                BinOp::Eq => Python::Eq,
                BinOp::Ne => Python::Ne,
                BinOp::Gt => Python::Gt,
                BinOp::Lt => Python::Lt,
                BinOp::GtEq => Python::GtEq,
                BinOp::LtEq => Python::LtEq,
                BinOp::Is => Python::Is,
            };

            let lhs = parse_expr(region, code_object, graph, found, lhs);
            let rhs = parse_expr(region, code_object, graph, found, rhs);

            graph.add(cons([lhs, rhs]))
        }
        Expr::Coercion(coercion, expr) => {
            let cons = match coercion {
                Coercion::Bool => Python::ToBool,
                Coercion::Iter => Python::ToIter,
                Coercion::Awaitable => Python::ToAwaitable,
                Coercion::AsyncIter => Python::ToAsyncIter,
            };

            let expr = parse_expr(region, code_object, graph, found, expr);

            graph.add(cons(expr))
        }
        Expr::MakeFunction(expr) => {
            let expr = parse_expr(region, code_object, graph, found, expr);

            graph.add(Python::MakeFunction(expr))
        }
        Expr::Call {
            func,
            receiver,
            args,
        } => {
            let func = parse_expr(region, code_object, graph, found, func);
            let receiver = parse_expr(region, code_object, graph, found, receiver);

            let mut v = Vec::with_capacity(2 + args.len());
            v.push(func);
            v.push(receiver);
            for arg in args {
                let arg = parse_expr(region, code_object, graph, found, arg);
                v.push(arg);
            }

            graph.add(Python::Call(v))
        }
    }
}

fn parse_place(
    region: &EvalledRegion,
    code_object: &EvalledCodeObject,
    graph: &mut EGraph<Python, PythonAnalysisRoot>,
    place: &CPyPlace,
) -> Id {
    let place = match place {
        CPyPlace::Local(loc) => Place::Local(*loc),
        CPyPlace::Global(loc) => Place::Global(Symbol::new(
            code_object.code_object.nth_global(region, *loc as usize),
        )),
        CPyPlace::Cell(loc) => Place::Cell(*loc),
    };

    graph.add(Python::Place(place))
}

fn parse_statement(
    region: &EvalledRegion,
    code_object: &EvalledCodeObject,
    graph: &mut EGraph<Python, PythonAnalysisRoot>,
    found: &mut HashMap<u32, Id>,
    statement: &Statement,
) -> Id {
    match statement {
        Statement::Trivial(expr) => parse_expr(region, code_object, graph, found, expr),
        Statement::Store { expr, into } => {
            let expr = parse_expr(region, code_object, graph, found, &expr);
            let into = parse_place(region, code_object, graph, into);

            graph.add(Python::Store([expr, into]))
        }
        Statement::Return(expr) => {
            let expr = parse_expr(region, code_object, graph, found, expr);
            graph.add(Python::Return(expr))
        }
        Statement::If { .. } => {
            unreachable!(
                "It should not be possible to reach this since the block formation pass should remove it"
            )
        }
        Statement::Jump { .. } => unreachable!(
            "It should not be possible to reach this since the block formation pass should remove it"
        ),
    }
}

fn parse_block(
    region: &EvalledRegion,
    code_object: &EvalledCodeObject,
    graph: &mut EGraph<Python, PythonAnalysisRoot>,
    found: &mut HashMap<u32, Id>,
    block: u32,
) -> Id {
    let Block { body, control_flow } = &code_object.out_blocks[&block];
    let control_flow = match control_flow {
        ControlFlow::Unconditional(target) => Some(Python::Jump(parse_block(
            region,
            code_object,
            graph,
            found,
            *target,
        ))),
        ControlFlow::CondtionalJump {
            if_true,
            if_false,
            expr,
        } => {
            let if_true = parse_block(region, code_object, graph, found, *if_true);
            let if_false = parse_block(region, code_object, graph, found, *if_false);
            let expr = parse_expr(region, code_object, graph, found, expr);
            Some(Python::If([expr, if_true, if_false]))
        }
        ControlFlow::Terminates => None,
    };
    let control_flow = control_flow.map(|control_flow| graph.add(control_flow));
    let mut v = Vec::with_capacity(control_flow.is_some() as usize + body.len());
    for statement in body {
        let statement = parse_statement(region, code_object, graph, found, statement);
        v.push(statement);
    }
    if let Some(control_flow) = control_flow {
        v.push(control_flow);
    }

    let id = graph.add(Python::Block(v));
    found.insert(block, id);
    return id;
}
