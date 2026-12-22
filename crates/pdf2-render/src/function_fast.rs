//! A compiled evaluator for calculator programs without procedures.
//!
//! Most calculator functions are straight arithmetic over a handful of
//! operators. Compiling the token program into slot-addressed instructions
//! removes the tagged `Value` stack and the per-operation stack-length checks
//! of the general interpreter; the arithmetic itself is unchanged. Programs
//! with procedures or dynamic stack manipulation stay on the general
//! evaluator by compiling to `None`.

use super::{MAX_STACK, Op};

#[path = "function_fast_eval.rs"]
mod eval;

impl Default for super::EvalScratch {
    fn default() -> Self {
        Self {
            stack: Vec::new(),
            inputs: Vec::new(),
            numbers: [0.0; 256],
        }
    }
}

#[path = "function_fast_deps.rs"]
mod deps;

#[path = "function_fast_pair.rs"]
mod pair;

#[derive(Debug, Clone)]
pub(super) struct Fast {
    instructions: Vec<Inst>,
    outputs: Vec<u8>,
    inputs: usize,
    first_only: bool,
}

/// One straight-line instruction. Every instruction writes one slot from
/// values already in slots, so evaluation needs no stack pointer.
#[derive(Debug, Clone, Copy)]
enum Inst {
    Set(u8, f64),
    Copy(u8, u8),
    Add(u8, u8),
    Sub(u8, u8),
    Mul(u8, u8),
    Div(u8, u8),
    Idiv(u8, u8),
    Mod(u8, u8),
    Atan(u8, u8),
    Exp(u8, u8),
    AddConst(u8, f64),
    SubConst(u8, f64),
    MulConst(u8, f64),
    DivConst(u8, f64),
    IdivConst(u8, f64),
    ModConst(u8, f64),
    AtanConst(u8, f64),
    ExpConst(u8, f64),
    Eq(u8, u8),
    Ne(u8, u8),
    Lt(u8, u8),
    Le(u8, u8),
    Gt(u8, u8),
    Ge(u8, u8),
    And(u8, u8),
    Or(u8, u8),
    Xor(u8, u8),
    BitShift(u8, u8),
    Abs(u8),
    Neg(u8),
    Ceiling(u8),
    Floor(u8),
    Round(u8),
    Truncate(u8),
    Sqrt(u8),
    Sin(u8),
    Cos(u8),
    Ln(u8),
    Log(u8),
    Not(u8),
    Cvi(u8),
}

struct Builder {
    stack: Vec<u8>,
    free: Vec<u8>,
    next: usize,
    constants: [Option<f64>; MAX_STACK],
    instructions: Vec<Inst>,
}

impl Builder {
    fn new(inputs: usize) -> Option<Self> {
        if inputs > MAX_STACK {
            return None;
        }
        let stack = (0..inputs)
            .map(|slot| u8::try_from(slot).ok())
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            stack,
            free: Vec::new(),
            next: inputs,
            constants: [None; MAX_STACK],
            instructions: Vec::new(),
        })
    }

    fn allocate(&mut self) -> Option<u8> {
        let slot = if let Some(slot) = self.free.pop() {
            slot
        } else {
            let slot = u8::try_from(self.next).ok()?;
            if self.next >= MAX_STACK {
                return None;
            }
            self.next += 1;
            slot
        };
        Some(slot)
    }

    fn release(&mut self, slot: u8) {
        self.free.push(slot);
    }

    fn constant(&self, slot: u8) -> Option<f64> {
        self.constants[usize::from(slot)]
    }

    fn set_const(&mut self, value: f64) -> Option<()> {
        let slot = self.allocate()?;
        self.constants[usize::from(slot)] = Some(value);
        self.instructions.push(Inst::Set(slot, value));
        self.stack.push(slot);
        Some(())
    }

    fn unary(
        &mut self,
        emit: impl FnOnce(u8) -> Inst,
        fold: impl FnOnce(f64) -> Option<f64>,
    ) -> Option<()> {
        let &slot = self.stack.last()?;
        if let Some(value) = self.constants[usize::from(slot)]
            && matches!(self.instructions.last(), Some(Inst::Set(set, _)) if *set == slot)
            && let Some(folded) = fold(value)
        {
            self.instructions.pop();
            self.instructions.push(Inst::Set(slot, folded));
            self.constants[usize::from(slot)] = Some(folded);
            return Some(());
        }
        self.constants[usize::from(slot)] = None;
        self.instructions.push(emit(slot));
        Some(())
    }

    fn binary(&mut self, emit: impl FnOnce(u8, u8) -> Inst) -> Option<()> {
        let right = self.stack.pop()?;
        let left = self.stack.pop()?;
        self.release(right);
        self.constants[usize::from(left)] = None;
        self.instructions.push(emit(left, right));
        self.stack.push(left);
        Some(())
    }

    fn binary_dynamic(&mut self, operator: Op) -> Option<()> {
        match operator {
            Op::Add => self.binary(Inst::Add),
            Op::Sub => self.binary(Inst::Sub),
            Op::Mul => self.binary(Inst::Mul),
            Op::Div => self.binary(Inst::Div),
            Op::Idiv => self.binary(Inst::Idiv),
            Op::Mod => self.binary(Inst::Mod),
            Op::Atan => self.binary(Inst::Atan),
            Op::Exp => self.binary(Inst::Exp),
            _ => None,
        }
    }

    /// Fold an operator whose right operand is the most recently pushed
    /// constant into an immediate instruction, dropping the now-unused
    /// constant load.
    fn binary_arithmetic(&mut self, operator: Op) -> Option<()> {
        if self.stack.len() < 2 {
            return None;
        }
        let right = self.stack[self.stack.len() - 1];
        let Some(value) = self.constants[usize::from(right)] else {
            return self.binary_dynamic(operator);
        };
        if matches!(operator, Op::Div | Op::Idiv | Op::Mod) && value == 0.0 {
            return self.binary_dynamic(operator);
        }
        if !matches!(self.instructions.last(), Some(Inst::Set(slot, _)) if *slot == right) {
            return self.binary_dynamic(operator);
        }
        let right = self.stack.pop()?;
        let left = self.stack.pop()?;
        self.instructions.pop();
        self.release(right);
        self.constants[usize::from(left)] = None;
        let instruction = match operator {
            Op::Add => Inst::AddConst(left, value),
            Op::Sub => Inst::SubConst(left, value),
            Op::Mul => Inst::MulConst(left, value),
            Op::Div => Inst::DivConst(left, value),
            Op::Idiv => Inst::IdivConst(left, value),
            Op::Mod => Inst::ModConst(left, value),
            Op::Atan => Inst::AtanConst(left, value),
            Op::Exp => Inst::ExpConst(left, value),
            _ => return None,
        };
        self.instructions.push(instruction);
        self.stack.push(left);
        Some(())
    }

    fn dup(&mut self) -> Option<()> {
        let &top = self.stack.last()?;
        let slot = self.allocate()?;
        self.constants[usize::from(slot)] = self.constants[usize::from(top)];
        self.instructions.push(Inst::Copy(top, slot));
        self.stack.push(slot);
        Some(())
    }

    fn copy(&mut self) -> Option<()> {
        let count_slot = self.stack.pop()?;
        let count = self.constant(count_slot)?;
        self.release(count_slot);
        if !count.is_finite() || count < 0.0 {
            return None;
        }
        let count_u = count.trunc() as usize;
        if count_u > self.stack.len() {
            return None;
        }
        let from = self.stack.len() - count_u;
        for index in 0..count_u {
            let source = self.stack[from + index];
            let slot = self.allocate()?;
            self.constants[usize::from(slot)] = self.constants[usize::from(source)];
            self.instructions.push(Inst::Copy(source, slot));
            self.stack.push(slot);
        }
        Some(())
    }

    fn index(&mut self) -> Option<()> {
        let index_slot = self.stack.pop()?;
        let index = self.constant(index_slot)?;
        self.release(index_slot);
        if !index.is_finite() || index < 0.0 {
            return None;
        }
        let index = index.trunc() as usize;
        if index >= self.stack.len() {
            return None;
        }
        let source = self.stack[self.stack.len() - 1 - index];
        let slot = self.allocate()?;
        self.constants[usize::from(slot)] = self.constants[usize::from(source)];
        self.instructions.push(Inst::Copy(source, slot));
        self.stack.push(slot);
        Some(())
    }

    fn roll(&mut self) -> Option<()> {
        let count_slot = self.stack.pop()?;
        let shift_slot = self.stack.pop()?;
        let count = self.constant(count_slot)?;
        let shift = self.constant(shift_slot)?;
        self.release(count_slot);
        self.release(shift_slot);
        if !count.is_finite() || !shift.is_finite() || count < 0.0 {
            return None;
        }
        if count as usize > self.stack.len() {
            return None;
        }
        let count = count.trunc() as usize;
        if count == 0 {
            return Some(());
        }
        let start = self.stack.len() - count;
        let shift = (shift.trunc() as i64).rem_euclid(count as i64) as usize;
        self.stack[start..].rotate_right(shift);
        Some(())
    }

    fn apply(&mut self, operator: Op) -> Option<()> {
        match operator {
            Op::Abs => self.unary(Inst::Abs, |value| Some(value.abs())),
            Op::Add => self.binary_arithmetic(Op::Add),
            Op::Sub => self.binary_arithmetic(Op::Sub),
            Op::Mul => self.binary_arithmetic(Op::Mul),
            Op::Div => self.binary_arithmetic(Op::Div),
            Op::Idiv => self.binary_arithmetic(Op::Idiv),
            Op::Mod => self.binary_arithmetic(Op::Mod),
            Op::Neg => self.unary(Inst::Neg, |value| Some(-value)),
            Op::Ceiling => self.unary(Inst::Ceiling, |value| Some(value.ceil())),
            Op::Floor => self.unary(Inst::Floor, |value| Some(value.floor())),
            Op::Round => self.unary(Inst::Round, |value| Some(value.round())),
            Op::Truncate => self.unary(Inst::Truncate, |value| Some(value.trunc())),
            Op::Sqrt => self.unary(Inst::Sqrt, |value| (value >= 0.0).then(|| value.sqrt())),
            Op::Sin => self.unary(Inst::Sin, |value| Some(value.to_radians().sin())),
            Op::Cos => self.unary(Inst::Cos, |value| Some(value.to_radians().cos())),
            Op::Atan => self.binary_arithmetic(Op::Atan),
            Op::Exp => self.binary_arithmetic(Op::Exp),
            Op::Ln => self.unary(Inst::Ln, |value| (value > 0.0).then(|| value.ln())),
            Op::Log => self.unary(Inst::Log, |value| {
                (value > 0.0).then(|| value.ln() / 10.0_f64.ln())
            }),
            Op::Cvi => self.unary(Inst::Cvi, |value| Some(value.trunc())),
            Op::Cvr => Some(()),
            Op::True => self.set_const(1.0),
            Op::False => self.set_const(0.0),
            Op::Eq => self.binary(Inst::Eq),
            Op::Ne => self.binary(Inst::Ne),
            Op::Lt => self.binary(Inst::Lt),
            Op::Le => self.binary(Inst::Le),
            Op::Gt => self.binary(Inst::Gt),
            Op::Ge => self.binary(Inst::Ge),
            Op::And => self.binary(Inst::And),
            Op::Or => self.binary(Inst::Or),
            Op::Xor => self.binary(Inst::Xor),
            Op::Not => self.unary(Inst::Not, |value| Some(f64::from(u8::from(value == 0.0)))),
            Op::BitShift => self.binary(Inst::BitShift),
            Op::Dup => self.dup(),
            Op::Pop => {
                let slot = self.stack.pop()?;
                self.release(slot);
                Some(())
            }
            Op::Exch => {
                let len = self.stack.len();
                if len < 2 {
                    return None;
                }
                self.stack.swap(len - 1, len - 2);
                Some(())
            }
            Op::Copy => self.copy(),
            Op::Index => self.index(),
            Op::Roll => self.roll(),
            // A flat program cannot supply the procedure these consume.
            Op::If | Op::Ifelse => None,
        }
    }
}
