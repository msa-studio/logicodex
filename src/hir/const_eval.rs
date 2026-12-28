//! The one constant evaluator: declaration order, cycles, integer arithmetic, type agreement and range. Returns typed errors; semantic_gate reports them.
use super::{BinaryOpAst, HirConst, HirExpr, HirExprKind, LiteralAst, SymbolId, UnaryOpAst};
use crate::span::Span;
use crate::types::{PrimitiveType, TypeId, TypeKind, TypeRegistry};
use std::collections::HashMap;

type Declarations<'a> = HashMap<SymbolId, (&'a HirConst, Span)>;
/// `None` while a constant waits on its dependencies; `Some(None)` once it has failed.
type Values = HashMap<SymbolId, Option<Option<LiteralAst>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConstErrorKind {
    Cycle,
    DivisionByZero,
    Overflow,
    LiteralOutOfRange { value: i128, ty: TypeId },
    ArrayLengthOutOfRange { value: i128 },
    ArrayLengthNotInteger,
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConstError {
    pub(crate) kind: ConstErrorKind,
    pub(crate) span: Span,
}

/// Convert an evaluated integer constant to the fixed-array length representation.
pub(crate) fn array_length(value: &LiteralAst) -> Result<usize, ConstErrorKind> {
    let value = match value {
        LiteralAst::Integer(value) => i128::from(*value),
        LiteralAst::TypedInteger { value, .. } => *value,
        _ => return Err(ConstErrorKind::ArrayLengthNotInteger),
    };
    if !(0..=i128::from(u32::MAX)).contains(&value) {
        return Err(ConstErrorKind::ArrayLengthOutOfRange { value });
    }
    Ok(value as usize)
}

/// Folds `ordered` (source order). Errors come back in evaluation order.
pub(crate) fn evaluate_constants(
    types: &TypeRegistry,
    ordered: &[(&HirConst, Span)],
    known: &HashMap<SymbolId, LiteralAst>,
) -> (HashMap<SymbolId, LiteralAst>, Vec<ConstError>) {
    let mut evaluator = Evaluator {
        types,
        declarations: ordered
            .iter()
            .map(|&(decl, span)| (decl.symbol, (decl, span)))
            .collect(),
        values: Values::new(),
        errors: Vec::new(),
        known,
    };
    let mut literals = HashMap::new();
    for (decl, _) in ordered {
        evaluator.evaluate_constant(decl.symbol);
        let value = evaluator
            .values
            .get(&decl.symbol)
            .cloned()
            .flatten()
            .flatten();
        if let Some(value) = value {
            literals.insert(decl.symbol, value);
        }
    }
    (literals, evaluator.errors)
}

/// Inclusive value range of an integer type.
fn integer_range(types: &TypeRegistry, id: TypeId) -> Option<(i128, i128)> {
    let TypeKind::Primitive(prim) = types.resolve(id) else {
        return None;
    };
    let bits = prim.int_bits()?;
    Some(if prim.is_unsigned_int() {
        (0, (1i128 << bits) - 1)
    } else {
        (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
    })
}

/// Whether `value` fits type `id`; a non-integer type has no range to miss.
pub(crate) fn integer_fits(types: &TypeRegistry, value: i128, id: TypeId) -> bool {
    integer_range(types, id).map_or(true, |(low, high)| (low..=high).contains(&value))
}

struct Evaluator<'a> {
    types: &'a TypeRegistry,
    declarations: Declarations<'a>,
    values: Values,
    errors: Vec<ConstError>,
    known: &'a HashMap<SymbolId, LiteralAst>,
}

impl Evaluator<'_> {
    fn push(&mut self, kind: ConstErrorKind, span: Span) {
        self.errors.push(ConstError { kind, span });
    }

    /// Depth-first over an explicit stack, so chain length is not bounded by the call stack.
    fn evaluate_constant(&mut self, root: SymbolId) {
        let mut pending = vec![(root, false)];
        while let Some((symbol, ready)) = pending.pop() {
            let Some(&(decl, span)) = self.declarations.get(&symbol) else {
                continue;
            };
            if ready {
                let value = self.const_value(decl, span);
                self.values.insert(symbol, Some(value));
                continue;
            }
            match self.values.get(&symbol) {
                Some(Some(_)) => {}
                // Still waiting, so it is an ancestor of itself.
                Some(None) => self.push(ConstErrorKind::Cycle, span),
                None => {
                    self.values.insert(symbol, None);
                    pending.push((symbol, true));
                    let is_integer = matches!(
                        self.types.resolve(decl.ty.id),
                        TypeKind::Primitive(ty) if ty.int_bits().is_some()
                    );
                    if is_integer {
                        push_dependencies(&decl.value, &self.declarations, &mut pending);
                    }
                }
            }
        }
    }

    fn const_value(&mut self, decl: &HirConst, span: Span) -> Option<LiteralAst> {
        let reported = self.errors.len();
        let value = self.const_expression(&decl.value, decl.ty.id);
        let value = value.map(|literal| match literal {
            LiteralAst::Integer(value) => match self.types.resolve(decl.ty.id) {
                TypeKind::Primitive(ty) => LiteralAst::TypedInteger {
                    value: i128::from(value),
                    ty: *ty,
                },
                _ => LiteralAst::Integer(value),
            },
            other => other,
        });
        if let Some(literal) = &value {
            let integer = match literal {
                LiteralAst::Integer(value) => Some(i128::from(*value)),
                LiteralAst::TypedInteger { value, .. } => Some(*value),
                _ => None,
            };
            if let Some(integer) = integer {
                if !integer_fits(self.types, integer, decl.ty.id) {
                    self.push(
                        ConstErrorKind::LiteralOutOfRange {
                            value: integer,
                            ty: decl.ty.id,
                        },
                        span,
                    );
                    return None;
                }
            }
        }
        // One cause, one diagnostic: not when this value or a dependency already failed.
        if value.is_none() && self.errors.len() == reported {
            let mut needed = Vec::new();
            push_dependencies(&decl.value, &self.declarations, &mut needed);
            let failed = |symbol| matches!(self.values.get(symbol), Some(None | Some(None)));
            if !needed.iter().any(|(symbol, _)| failed(symbol)) {
                self.push(ConstErrorKind::Invalid, span);
            }
        }
        value
    }

    fn const_expression(&mut self, expr: &HirExpr, target: TypeId) -> Option<LiteralAst> {
        let value = match &expr.kind {
            // An enum tag is a constant of its own enum only.
            HirExprKind::Literal(literal)
                if self.literal_matches_type(literal, target)
                    && (expr.ty.id == target || !self.involves_enum(expr.ty.id, target)) =>
            {
                Some(literal.clone())
            }
            HirExprKind::Global(symbol) if self.declarations.contains_key(symbol) => {
                let (decl, _) = self.declarations.get(symbol)?;
                if decl.ty.id == target {
                    self.values.get(symbol).cloned().flatten().flatten()
                } else {
                    self.push(ConstErrorKind::Invalid, expr.span);
                    None
                }
            }
            HirExprKind::Global(symbol) => self
                .known
                .get(symbol)
                .filter(|literal| self.literal_matches_type(literal, target))
                .cloned(),
            HirExprKind::Unary {
                op: UnaryOpAst::Negate,
                expr,
            } => {
                let inner = self.const_expression(expr, target)?;
                match inner {
                    LiteralAst::Integer(value) => value.checked_neg().map(LiteralAst::Integer),
                    LiteralAst::TypedInteger { value, ty } => value
                        .checked_neg()
                        .map(|value| LiteralAst::TypedInteger { value, ty }),
                    _ => None,
                }
            }
            HirExprKind::Binary { left, op, right } => {
                let apply: fn(i128, i128) -> Option<i128> = match op {
                    BinaryOpAst::Add => i128::checked_add,
                    BinaryOpAst::Sub => i128::checked_sub,
                    BinaryOpAst::Mul => i128::checked_mul,
                    BinaryOpAst::Div => i128::checked_div,
                    BinaryOpAst::Mod => i128::checked_rem,
                    _ => return None,
                };
                let left = self.const_expression(left, target)?;
                let right = self.const_expression(right, target)?;
                let (left, right, ty) = match (left, right) {
                    (LiteralAst::Integer(left), LiteralAst::Integer(right)) => {
                        (i128::from(left), i128::from(right), None)
                    }
                    (
                        LiteralAst::TypedInteger { value: left, ty },
                        LiteralAst::TypedInteger { value: right, .. },
                    ) => (left, right, Some(ty)),
                    (LiteralAst::Integer(left), LiteralAst::TypedInteger { value: right, ty }) => {
                        (i128::from(left), right, Some(ty))
                    }
                    (LiteralAst::TypedInteger { value: left, ty }, LiteralAst::Integer(right)) => {
                        (left, i128::from(right), Some(ty))
                    }
                    _ => return None,
                };
                if right == 0 && matches!(op, BinaryOpAst::Div | BinaryOpAst::Mod) {
                    self.push(ConstErrorKind::DivisionByZero, expr.span);
                    return None;
                }
                let result = apply(left, right)?;
                if !integer_fits(self.types, result, target) {
                    self.push(ConstErrorKind::Overflow, expr.span);
                    return None;
                }
                if let Some(ty) = ty {
                    Some(LiteralAst::TypedInteger { value: result, ty })
                } else {
                    Some(LiteralAst::Integer(i64::try_from(result).ok()?))
                }
            }
            _ => None,
        }?;
        Some(value)
    }

    fn involves_enum(&self, left: TypeId, right: TypeId) -> bool {
        [left, right]
            .iter()
            .any(|id| matches!(self.types.resolve(*id), TypeKind::Enum(_)))
    }

    fn literal_matches_type(&self, literal: &LiteralAst, target: TypeId) -> bool {
        match (self.types.resolve(target), literal) {
            (TypeKind::Primitive(ty), LiteralAst::Integer(_)) => ty.int_bits().is_some(),
            (TypeKind::Enum(_), LiteralAst::Integer(_)) => true,
            (TypeKind::Primitive(ty), LiteralAst::TypedInteger { ty: lit_ty, .. }) => ty == lit_ty,
            (TypeKind::Primitive(PrimitiveType::Bool), LiteralAst::Boolean(_)) => true,
            (TypeKind::Primitive(PrimitiveType::F64), LiteralAst::Float { ty, .. }) => {
                *ty == PrimitiveType::F64
            }
            (TypeKind::Primitive(PrimitiveType::String), LiteralAst::String(_)) => true,
            (TypeKind::OwnedText { .. }, LiteralAst::String(_)) => true,
            _ => false,
        }
    }
}

/// Pushes the constants `expr` needs, last first, so they are evaluated left to right.
fn push_dependencies(
    expr: &HirExpr,
    declarations: &Declarations,
    pending: &mut Vec<(SymbolId, bool)>,
) {
    let mut exprs = vec![expr];
    while let Some(expr) = exprs.pop() {
        match &expr.kind {
            HirExprKind::Global(symbol) if declarations.contains_key(symbol) => {
                pending.push((*symbol, false))
            }
            HirExprKind::Unary {
                op: UnaryOpAst::Negate,
                expr,
            } => exprs.push(expr),
            HirExprKind::Binary {
                left,
                op:
                    BinaryOpAst::Add
                    | BinaryOpAst::Sub
                    | BinaryOpAst::Mul
                    | BinaryOpAst::Div
                    | BinaryOpAst::Mod,
                right,
            } => exprs.extend([&**left, &**right]),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hir::{HirExpr, TypeRef};

    fn at(line: u32) -> Span {
        Span {
            start_line: line,
            ..Span::unknown()
        }
    }

    fn expr(kind: HirExprKind, ty: TypeId) -> HirExpr {
        HirExpr {
            kind,
            ty: TypeRef { id: ty },
            span: at(9),
        }
    }

    fn int(value: i64, ty: TypeId) -> HirExpr {
        expr(HirExprKind::Literal(LiteralAst::Integer(value)), ty)
    }

    fn name(symbol: u32, ty: TypeId) -> HirExpr {
        expr(HirExprKind::Global(SymbolId(symbol)), ty)
    }

    fn binary(left: HirExpr, op: BinaryOpAst, right: HirExpr) -> HirExpr {
        let ty = left.ty.id;
        let kind = HirExprKind::Binary {
            left: Box::new(left),
            op,
            right: Box::new(right),
        };
        expr(kind, ty)
    }

    fn constant(symbol: u32, ty: TypeId, value: HirExpr) -> HirConst {
        HirConst {
            symbol: SymbolId(symbol),
            name: format!("K{symbol}"),
            ty: TypeRef { id: ty },
            value,
            is_public: false,
        }
    }

    fn evaluate(
        types: &TypeRegistry,
        constants: &[HirConst],
    ) -> (HashMap<SymbolId, LiteralAst>, Vec<ConstError>) {
        let ordered: Vec<_> = constants.iter().zip(1..).map(|(c, l)| (c, at(l))).collect();
        evaluate_constants(types, &ordered, &HashMap::new())
    }

    #[test]
    fn forward_reference_folds_to_a_typed_value() {
        let types = TypeRegistry::new();
        let ty = types.primitive_ids().i64_;
        let sum = binary(name(2, ty), BinaryOpAst::Add, int(1, ty));
        let (values, errors) = evaluate(
            &types,
            &[constant(1, ty, sum), constant(2, ty, int(41, ty))],
        );
        assert_eq!(errors, []);
        assert_eq!(
            values.get(&SymbolId(1)),
            Some(&LiteralAst::TypedInteger {
                value: 42,
                ty: PrimitiveType::I64
            })
        );
    }

    #[test]
    fn errors_are_typed_and_carry_spans() {
        let types = TypeRegistry::new();
        let ty = types.primitive_ids().i64_;
        let small = types.primitive(PrimitiveType::I8);
        for (value, ty, kind, line) in [
            (name(1, ty), ty, ConstErrorKind::Cycle, 1),
            (
                binary(int(1, ty), BinaryOpAst::Div, int(0, ty)),
                ty,
                ConstErrorKind::DivisionByZero,
                9,
            ),
            (
                binary(int(i64::MAX, ty), BinaryOpAst::Add, int(1, ty)),
                ty,
                ConstErrorKind::Overflow,
                9,
            ),
            (
                int(128, small),
                small,
                ConstErrorKind::LiteralOutOfRange {
                    value: 128,
                    ty: small,
                },
                1,
            ),
            (
                expr(HirExprKind::OptionNone, ty),
                ty,
                ConstErrorKind::Invalid,
                1,
            ),
        ] {
            let (values, errors) = evaluate(&types, &[constant(1, ty, value)]);
            assert!(values.is_empty(), "{kind:?}");
            assert_eq!(
                errors,
                [ConstError {
                    kind,
                    span: at(line)
                }]
            );
        }
    }
}
