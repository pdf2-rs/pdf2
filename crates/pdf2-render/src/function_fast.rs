//! A compiled evaluator for calculator programs without procedures.
//!
//! Most calculator functions are straight arithmetic over a handful of
//! operators. Compiling the token program into slot-addressed instructions
//! removes the tagged `Value` stack and the per-operation stack-length checks
//! of the general interpreter; the arithmetic itself is unchanged. Programs
//! with procedures or dynamic stack manipulation stay on the general
//! evaluator by compiling to `None`.

use super::{MAX_STACK, MAX_STEPS, Op, Token};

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

    fn unary(&mut self, emit: impl FnOnce(u8) -> Inst) -> Option<()> {
        let &slot = self.stack.last()?;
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
            Op::Abs => self.unary(Inst::Abs),
            Op::Add => self.binary(Inst::Add),
            Op::Sub => self.binary(Inst::Sub),
            Op::Mul => self.binary(Inst::Mul),
            Op::Div => self.binary(Inst::Div),
            Op::Idiv => self.binary(Inst::Idiv),
            Op::Mod => self.binary(Inst::Mod),
            Op::Neg => self.unary(Inst::Neg),
            Op::Ceiling => self.unary(Inst::Ceiling),
            Op::Floor => self.unary(Inst::Floor),
            Op::Round => self.unary(Inst::Round),
            Op::Truncate => self.unary(Inst::Truncate),
            Op::Sqrt => self.unary(Inst::Sqrt),
            Op::Sin => self.unary(Inst::Sin),
            Op::Cos => self.unary(Inst::Cos),
            Op::Atan => self.binary(Inst::Atan),
            Op::Exp => self.binary(Inst::Exp),
            Op::Ln => self.unary(Inst::Ln),
            Op::Log => self.unary(Inst::Log),
            Op::Cvi => self.unary(Inst::Cvi),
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
            Op::Not => self.unary(Inst::Not),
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

impl Fast {
    pub(super) fn compile(program: &[Token], inputs: usize) -> Option<Self> {
        if program.len() > MAX_STEPS {
            return None;
        }
        let mut builder = Builder::new(inputs)?;
        for token in program {
            match token {
                Token::Number(value) => builder.set_const(*value)?,
                Token::Operator(operator) => builder.apply(*operator)?,
                Token::Proc(_) => return None,
            }
        }
        let first_only = deps::first_input_only(&builder.instructions, &builder.stack, inputs);
        Some(Self {
            instructions: builder.instructions,
            outputs: builder.stack,
            inputs,
            first_only,
        })
    }

    pub(super) fn first_only(&self) -> bool {
        self.first_only
    }

    pub(super) fn eval(
        &self,
        inputs: &[f64],
        domain: &[(f64, f64)],
        out: &mut Vec<f64>,
        stack: &mut [f64; 256],
    ) -> Option<()> {
        if self.inputs > MAX_STACK || domain.len() < self.inputs {
            return None;
        }
        for (index, (low, high)) in domain.iter().take(self.inputs).enumerate() {
            let value = inputs.get(index).copied().unwrap_or(0.0);
            stack[index] = value.clamp(*low, *high);
        }
        self.execute(stack)?;
        out.clear();
        out.extend(self.outputs.iter().map(|&slot| stack[usize::from(slot)]));
        Some(())
    }

    #[inline]
    pub(super) fn execute(&self, stack: &mut [f64; 256]) -> Option<()> {
        for instruction in &self.instructions {
            match *instruction {
                Inst::Set(slot, value) => stack[usize::from(slot)] = value,
                Inst::Copy(from, to) => stack[usize::from(to)] = stack[usize::from(from)],
                Inst::Add(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] += stack[r];
                }
                Inst::Sub(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] -= stack[r];
                }
                Inst::Mul(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] *= stack[r];
                }
                Inst::Div(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    if stack[r] == 0.0 {
                        return None;
                    }
                    stack[l] /= stack[r];
                }
                Inst::Idiv(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    if stack[r] == 0.0 {
                        return None;
                    }
                    stack[l] = (stack[l] / stack[r]).trunc();
                }
                Inst::Mod(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    if stack[r] == 0.0 {
                        return None;
                    }
                    stack[l] %= stack[r];
                }
                Inst::Atan(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] = stack[l].atan2(stack[r]).to_degrees();
                }
                Inst::Exp(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] = stack[l].powf(stack[r]);
                }
                Inst::Eq(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] = f64::from(u8::from(stack[l] == stack[r]));
                }
                Inst::Ne(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] = f64::from(u8::from(stack[l] != stack[r]));
                }
                Inst::Lt(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] = f64::from(u8::from(stack[l] < stack[r]));
                }
                Inst::Le(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] = f64::from(u8::from(stack[l] <= stack[r]));
                }
                Inst::Gt(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] = f64::from(u8::from(stack[l] > stack[r]));
                }
                Inst::Ge(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] = f64::from(u8::from(stack[l] >= stack[r]));
                }
                Inst::And(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] = f64::from(u8::from(stack[l] != 0.0 && stack[r] != 0.0));
                }
                Inst::Or(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] = f64::from(u8::from(stack[l] != 0.0 || stack[r] != 0.0));
                }
                Inst::Xor(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    stack[l] = f64::from(u8::from((stack[l] != 0.0) ^ (stack[r] != 0.0)));
                }
                Inst::BitShift(left, right) => {
                    let (l, r) = (usize::from(left), usize::from(right));
                    #[allow(clippy::cast_possible_truncation)]
                    let (value, shift) = (stack[l].trunc() as i64, stack[r].trunc() as i32);
                    let result = if shift >= 0 {
                        value.checked_shl(shift.unsigned_abs()).unwrap_or(0)
                    } else {
                        value.checked_shr(shift.unsigned_abs()).unwrap_or(0)
                    };
                    stack[l] = result as f64;
                }
                Inst::Abs(slot) => {
                    let s = usize::from(slot);
                    stack[s] = stack[s].abs();
                }
                Inst::Neg(slot) => {
                    let s = usize::from(slot);
                    stack[s] = -stack[s];
                }
                Inst::Ceiling(slot) => {
                    let s = usize::from(slot);
                    stack[s] = stack[s].ceil();
                }
                Inst::Floor(slot) => {
                    let s = usize::from(slot);
                    stack[s] = stack[s].floor();
                }
                Inst::Round(slot) => {
                    let s = usize::from(slot);
                    stack[s] = stack[s].round();
                }
                Inst::Truncate(slot) | Inst::Cvi(slot) => {
                    let s = usize::from(slot);
                    stack[s] = stack[s].trunc();
                }
                Inst::Sqrt(slot) => {
                    let s = usize::from(slot);
                    if stack[s] < 0.0 {
                        return None;
                    }
                    stack[s] = stack[s].sqrt();
                }
                Inst::Sin(slot) => {
                    let s = usize::from(slot);
                    stack[s] = stack[s].to_radians().sin();
                }
                Inst::Cos(slot) => {
                    let s = usize::from(slot);
                    stack[s] = stack[s].to_radians().cos();
                }
                Inst::Ln(slot) => {
                    let s = usize::from(slot);
                    if stack[s] <= 0.0 {
                        return None;
                    }
                    stack[s] = stack[s].ln();
                }
                Inst::Log(slot) => {
                    let s = usize::from(slot);
                    if stack[s] <= 0.0 {
                        return None;
                    }
                    stack[s] = stack[s].ln() / 10.0_f64.ln();
                }
                Inst::Not(slot) => {
                    let s = usize::from(slot);
                    stack[s] = f64::from(u8::from(stack[s] == 0.0));
                }
            }
        }
        Some(())
    }
}
