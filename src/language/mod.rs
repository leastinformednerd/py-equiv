use std::{fmt::Display, str::FromStr, sync::OnceLock};

use egg::{Id, Symbol, define_language};
use ordered_float::NotNan;

pub mod analysis;
pub mod parse;
pub mod rewrites;

static ASSUME_OP_AXIOMS: OnceLock<bool> = OnceLock::new();
static ASSUME_BUILTINS_NOT_OVERRIDDEN: OnceLock<bool> = OnceLock::new();
static ASSUME_NO_DUNDER_EFFECTS: OnceLock<bool> = OnceLock::new();

pub fn init_assumptions(op_axioms: bool, builtins_not_overridden: bool, no_dunder_effects: bool) {
    ASSUME_OP_AXIOMS.get_or_init(|| op_axioms);
    ASSUME_BUILTINS_NOT_OVERRIDDEN.get_or_init(|| builtins_not_overridden);
    ASSUME_NO_DUNDER_EFFECTS.get_or_init(|| no_dunder_effects);
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone)]
pub struct FloatInner(pub NotNan<f64>);
impl Display for FloatInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl FromStr for FloatInner {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Ok(f) = s.parse() else {
            return Err(());
        };
        let Ok(f) = NotNan::new(f) else {
            return Err(());
        };
        Ok(FloatInner(f))
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone)]
pub struct BytesObj(pub &'static [u8]);
impl Display for BytesObj {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("bytes")?;
        write!(f, "{:?}", self.0)
    }
}
impl FromStr for BytesObj {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let [b'b', b'y', b't', b'e', b's', b'[', s @ .., b']'] = s.as_bytes() else {
            return Err(());
        };
        match unsafe { str::from_utf8_unchecked(s) }
            .trim()
            .split(',')
            .map(|n| n.parse())
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(v) => Ok(BytesObj(v.leak())),
            Err(_) => Err(()),
        }
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone)]
pub struct ComplexInner(pub NotNan<f64>, pub NotNan<f64>);
impl Display for ComplexInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "complex[{}, {}]", self.0, self.1)
    }
}
impl FromStr for ComplexInner {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().as_bytes() {
            [
                b'c',
                b'o',
                b'm',
                b'p',
                b'l',
                b'e',
                b'x',
                b'[',
                inner @ ..,
                b']',
            ] => {
                let mut split = inner.split(|c| *c == b',');
                match (split.next(), split.next()) {
                    (Some(real), Some(imaginary)) => {
                        match unsafe {
                            (
                                str::from_utf8_unchecked(real).parse(),
                                str::from_utf8_unchecked(imaginary).parse(),
                            )
                        } {
                            (Ok(real), Ok(imaginary)) => Ok(ComplexInner(real, imaginary)),
                            _ => Err(()),
                        }
                    }
                    _ => Err(()),
                }
            }
            _ => Err(()),
        }
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Clone)]
struct StringInner(Symbol);
impl FromStr for StringInner {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().as_bytes() {
            [b's', b't', b'r', b'[', inner @ .., b']'] => unsafe {
                Ok(StringInner(Symbol::new(str::from_utf8_unchecked(inner))))
            },
            _ => Err(()),
        }
    }
}
impl Display for StringInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

define_language! {
    pub enum Python {
        // Constants / Primitives
        "null" = Null,
        "None" = None,
        "True" = True,
        "False" = False,
        "StopIter" = StopIter,
        "Ellipsis" = Ellipsis,
        SmallInt(i64),
        // LargeInt(BytesObj),
        Float(FloatInner),
        Complex(ComplexInner),
        Bytes(BytesObj),
        Str(StringInner),
        "tuple" = Tuple(Vec<Id>),
        "list" = List(Vec<Id>),
        "dict" = Dict(Vec<Id>),
        "set" = Set(Vec<Id>),
        "frozen_set" = FrozenSet(Vec<Id>),

        "load" = Load(Id),

        "-" = Negative(Id),
        "!" = LogicalNot(Id),
        "~" = Invert(Id),

        "+" = Add([Id; 2]),
        "-" = Sub([Id; 2]),
        "*" = Mul([Id; 2]),
        "**" = Power([Id; 2]),
        "/" = Div([Id; 2]),
        "//" = FloorDiv([Id; 2]),
        "%" = Remainder([Id; 2]),
        "@" = Matmul([Id; 2]),

        "&" = And([Id;2]),
        "|" = Or([Id; 2]),
        "^" = Xor([Id; 2]),
        "<<" = LShift([Id; 2]),
        ">>" = RShift([Id; 2]),

        "+=" = InplaceAdd([Id; 2]),
        "-=" = InplaceSub([Id; 2]),
        "*=" = InplaceMul([Id; 2]),
        "**=" = InplacePower([Id; 2]),
        "/=" = InplaceDiv([Id; 2]),
        "//=" = InplaceFloorDiv([Id; 2]),
        "%=" = InplaceRemainder([Id; 2]),
        "@=" = InplaceMatmul([Id; 2]),

        "&=" = InplaceAnd([Id;2]),
        "|=" = InplaceOr([Id; 2]),
        "^=" = InplaceXor([Id; 2]),
        "<<=" = InplaceLShift([Id; 2]),
        ">>=" = InplaceRShift([Id; 2]),

        "[]" = Subscript([Id; 2]),

        "==" = Eq([Id; 2]),
        "!=" = Ne([Id; 2]),
        ">" = Gt([Id; 2]),
        "<" = Lt([Id; 2]),
        ">=" = GtEq([Id; 2]),
        "<=" = LtEq([Id; 2]),
        "is" = Is([Id; 2]),

        "bool" = ToBool(Id),
        "iter" = ToIter(Id),
        "to_awaitable" = ToAwaitable(Id),
        "to_async_iter" = ToAsyncIter(Id),

        "fn" = MakeFunction(Id),

        "call" = Call(Vec<Id>),

        // Statements
        "store" = Store([Id;2]),
        "return" = Return(Id),
        "if" = If([Id; 3]),
        "jump" = Jump(Id),

        // Block
        "block" = Block(Vec<Id>),

        // Places (very hacky)
        Place(Place),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    Global(Symbol),
    Local((u32, u32)),
    Cell((u32, u32)),
}

impl FromStr for Place {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some((tag, loc)) = s.trim().split_once('@') else {
            return Err(());
        };
        if tag == "global" {
            return Ok(Self::Global(Symbol::new(loc)));
        }
        let Ok(loc) = loc.parse() else {
            return Err(());
        };
        Ok(match tag {
            "local" => Self::Local((loc, u32::MAX)),
            "cell" => Self::Cell((loc, u32::MAX)),
            _ => return Err(()),
        })
    }
}

impl Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Place::Global(n) => write!(f, "(global {n})"),
            Place::Local(n) => write!(f, "(local {n:?})"),
            Place::Cell(n) => write!(f, "(cell {n:?})"),
        }
    }
}

fn get_assume_op_axioms() -> bool {
    *ASSUME_OP_AXIOMS.get_or_init(|| false)
}

fn get_assume_builtins_not_overriden() -> bool {
    *ASSUME_BUILTINS_NOT_OVERRIDDEN.get_or_init(|| false)
}

fn get_assume_no_dunder_effects() -> bool {
    *ASSUME_NO_DUNDER_EFFECTS.get_or_init(|| false)
}

// TODO: write expected failure tests
// I'm also not actually sure how useful these tests actually are
#[cfg(test)]
mod tests {
    use egg::RecExpr;

    use super::*;

    #[test]
    fn rec_expr_null() {
        let expr: RecExpr<_> = "null".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(items.next().map(|(_id, l)| l), Some(&Python::Null));
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_none() {
        let expr: RecExpr<_> = "None".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(items.next().map(|(_id, l)| l), Some(&Python::None));
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_true() {
        let expr: RecExpr<_> = "True".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(items.next().map(|(_id, l)| l), Some(&Python::True));
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_false() {
        let expr: RecExpr<_> = "False".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(items.next().map(|(_id, l)| l), Some(&Python::False));
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_stop_iter() {
        let expr: RecExpr<_> = "StopIter".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(items.next().map(|(_id, l)| l), Some(&Python::StopIter));
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_ellipsis() {
        let expr: RecExpr<_> = "Ellipsis".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(items.next().map(|(_id, l)| l), Some(&Python::Ellipsis));
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_small_int() {
        let expr: RecExpr<_> = "5".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(items.next().map(|(_id, l)| l), Some(&Python::SmallInt(5)));
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_float() {
        let expr: RecExpr<_> = "5.12".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(
            items.next().map(|(_id, l)| l),
            Some(&Python::Float(FloatInner(NotNan::new(5.12).unwrap())))
        );
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_complex() {
        let expr: RecExpr<_> = "complex[5.12,-5.12]".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(
            items.next().map(|(_id, l)| l),
            Some(&Python::Complex(ComplexInner(
                NotNan::new(5.12).unwrap(),
                NotNan::new(-5.12).unwrap()
            )))
        );
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_bytes() {
        let expr: RecExpr<_> = "bytes[10,5,10]".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(
            items.next().map(|(_id, l)| l),
            Some(&Python::Bytes(BytesObj(&[10, 5, 10])))
        );
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_tuple_empty() {
        let expr: RecExpr<_> = "(tuple)".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(
            items.next().map(|(_id, l)| l),
            Some(&Python::Tuple(Vec::new()))
        );
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_tuple_with_items() {
        let expr: RecExpr<_> = "(tuple True False)".parse().unwrap();
        let root = expr.root();
        let Python::Tuple(v) = &expr[root] else {
            panic!(
                "Expected the root of (tuple True False).parse() to be a tuple, found {:#?}",
                expr[expr.root()]
            );
        };
        let [t, f] = v.as_slice() else {
            panic!(
                "Expected the root of (tuple True False).parse() to be a tuple, found {:#?}",
                expr[expr.root()]
            );
        };
        assert_eq!(&expr[*t], &Python::True);
        assert_eq!(&expr[*f], &Python::False);
    }

    #[test]
    fn rec_expr_list_empty() {
        let expr: RecExpr<_> = "(list)".parse().unwrap();
        let mut items = expr.items();
        assert_eq!(
            items.next().map(|(_id, l)| l),
            Some(&Python::List(Vec::new()))
        );
        assert_eq!(items.next(), None);
    }

    #[test]
    fn rec_expr_list_with_items() {
        let expr: RecExpr<_> = "(list True False)".parse().unwrap();
        let root = expr.root();
        let Python::List(v) = &expr[root] else {
            panic!(
                "Expected the root of (list True False).parse() to be a list, found {:#?}",
                expr[expr.root()]
            );
        };
        let [t, f] = v.as_slice() else {
            panic!(
                "Expected the root of (list True False).parse() to be a list, found {:#?}",
                expr[expr.root()]
            );
        };
        assert_eq!(&expr[*t], &Python::True);
        assert_eq!(&expr[*f], &Python::False);
    }

    #[test]
    fn rec_expr_load() {
        let expr: RecExpr<_> = "(load local@0)".parse().unwrap();
        let root = expr.root();
        let Python::Load(place) = &expr[root] else {
            panic!(
                "Expected the root of (load local@0) to be a load, found {:#?}",
                &expr[root]
            )
        };
        assert_eq!(&expr[*place], &Python::Place(Place::Local((0, u32::MAX))));
    }

    #[test]
    fn rec_expr_unary_negate() {
        let expr: RecExpr<_> = "(- 5)".parse().unwrap();
        let root = expr.root();
        let Python::Negative(operand) = &expr[root] else {
            panic!(
                "Expected the root of (- 5) to be a negation, found {:#?}",
                &expr[root]
            );
        };
        assert_eq!(&expr[*operand], &Python::SmallInt(5));
    }
    // I'm assuming this covers all unary ops, chosen to make sure there's no conflict with sub

    #[test]
    fn rec_expr_binary_op_sub() {
        let expr: RecExpr<_> = "(- 5 10)".parse().unwrap();
        let root = expr.root();
        let Python::Sub([lhs, rhs]) = &expr[root] else {
            panic!(
                "Expected the root of (- 5 10) to be a subtraction, found {:#?}",
                &expr
            );
        };
        assert_eq!(&expr[*lhs], &Python::SmallInt(5));
        assert_eq!(&expr[*rhs], &Python::SmallInt(10));
    }
    // I'm assuming this covers all binary ops, chosen to ensure no conflict with unary negative

    #[test]
    fn rec_expr_mk_function() {
        let s = "(fn (load local@0))";
        let expr: RecExpr<_> = s.parse().unwrap();
        let root = expr.root();
        let Python::MakeFunction(fn_id) = &expr[root] else {
            panic!(
                "Expected the root of {s} to be a 'make function', found {:#?}",
                &expr
            )
        };
        let Python::Load(place) = &expr[*fn_id] else {
            panic!(
                "Expected the fn in {s} to be a 'make function', found {:#?}",
                &expr[*fn_id]
            );
        };
        assert_eq!(&expr[*place], &Python::Place(Place::Local((0, u32::MAX))));
    }

    #[test]
    fn rec_expr_call() {
        let s = "(call (load local@0) null)";
        let expr: RecExpr<_> = s.parse().unwrap();
        let root = expr.root();
        let Python::Call(v) = &expr[root] else {
            panic!("Expected the root of {s} to be a call, found {:#?}", &expr);
        };
        let [f, r] = v.as_slice() else {
            panic!("Expected there to be 2 children in {s}, found {v:#?}");
        };
        let Python::Load(place) = &expr[*f] else {
            panic!(
                "Expected the function in {s} to be a load, found {:#?}",
                &expr[*f]
            );
        };
        assert_eq!(&expr[*place], &Python::Place(Place::Local((0, u32::MAX))));
        if &expr[*r] != &Python::Null {
            panic!(
                "Expected the receiver in {s} to be a null, found {:#?}",
                &expr[*r]
            );
        }
    }

    #[test]
    fn rec_expr_store() {
        let s = "(store None local@0)";
        let expr: RecExpr<_> = s.parse().unwrap();
        let root = expr.root();
        let Python::Store(v) = &expr[root] else {
            panic!("Expected the root of {s} to be a store, found {:#?}", &expr);
        };
        let [exp, place] = v.as_slice() else {
            panic!("Expected there to be 2 children in {s}, found {v:#?}");
        };
        assert_eq!(&expr[*place], &Python::Place(Place::Local((0, u32::MAX))));
        if &expr[*exp] != &Python::None {
            panic!(
                "Expected the receiver in {s} to be a null, found {:#?}",
                &expr[*exp]
            );
        }
    }
}
