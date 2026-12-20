//! A faster evaluator for calculator programs without procedures.
//!
//! Most calculator functions are straight arithmetic over a handful of
//! operators. Executing them on a fixed `f64` stack avoids the interpreter's
//! tagged `Value` stack; programs containing `{ ... }` procedures stay on the
//! general evaluator.

use super::{MAX_STACK, MAX_STEPS, Op, Token};

#[derive(Debug, Clone)]
pub(super) struct Fast {
    steps: Vec<Step>,
}

#[derive(Debug, Clone, Copy)]
enum Step {
    Number(f64),
    Op(Op),
}

impl Fast {
    pub(super) fn compile(program: &[Token]) -> Option<Self> {
        let mut steps = Vec::with_capacity(program.len());
        for token in program {
            match token {
                Token::Number(value) => steps.push(Step::Number(*value)),
                Token::Operator(operator) => steps.push(Step::Op(*operator)),
                Token::Proc(_) => return None,
            }
        }
        Some(Self { steps })
    }

    pub(super) fn eval(
        &self,
        inputs: &[f64],
        domain: &[(f64, f64)],
        out: &mut Vec<f64>,
        values: &mut Vec<f64>,
    ) -> Option<()> {
        if domain.len() > MAX_STACK {
            return None;
        }
        if values.len() < MAX_STACK {
            values.resize(MAX_STACK, 0.0);
        }
        let mut stack = Stack::new(values);
        for (index, (low, high)) in domain.iter().enumerate() {
            let value = inputs.get(index).copied().unwrap_or(0.0);
            stack.push(value.clamp(*low, *high))?;
        }
        let mut steps = 0;
        for step in &self.steps {
            steps += 1;
            if steps > MAX_STEPS {
                return None;
            }
            match step {
                Step::Number(value) => stack.push(*value)?,
                Step::Op(operator) => apply(*operator, &mut stack)?,
            }
            if stack.len > MAX_STACK {
                return None;
            }
        }
        out.clear();
        out.extend_from_slice(&stack.values[..stack.len]);
        Some(())
    }
}

struct Stack<'a> {
    values: &'a mut [f64],
    len: usize,
}

impl<'a> Stack<'a> {
    fn new(values: &'a mut [f64]) -> Self {
        Self { values, len: 0 }
    }

    fn push(&mut self, value: f64) -> Option<()> {
        if self.len >= MAX_STACK {
            return None;
        }
        self.values[self.len] = value;
        self.len += 1;
        Some(())
    }

    fn pop(&mut self) -> Option<f64> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        Some(self.values[self.len])
    }

    fn flag(&mut self) -> Option<bool> {
        self.pop().map(|value| value != 0.0)
    }

    fn push_bool(&mut self, value: bool) -> Option<()> {
        self.push(if value { 1.0 } else { 0.0 })
    }
}

fn apply(operator: Op, stack: &mut Stack<'_>) -> Option<()> {
    macro_rules! unary {
        ($body:expr) => {{
            let value = stack.pop()?;
            stack.push($body(value))
        }};
    }
    macro_rules! binary {
        ($body:expr) => {{
            let right = stack.pop()?;
            let left = stack.pop()?;
            stack.push($body(left, right))
        }};
    }
    match operator {
        Op::Abs => unary!(f64::abs),
        Op::Add => binary!(|a, b| a + b),
        Op::Sub => binary!(|a, b| a - b),
        Op::Mul => binary!(|a, b| a * b),
        Op::Div => {
            let right = stack.pop()?;
            if right == 0.0 {
                return None;
            }
            let left = stack.pop()?;
            stack.push(left / right)
        }
        Op::Idiv => {
            let right = stack.pop()?;
            if right == 0.0 {
                return None;
            }
            let left = stack.pop()?;
            stack.push((left / right).trunc())
        }
        Op::Mod => {
            let right = stack.pop()?;
            if right == 0.0 {
                return None;
            }
            let left = stack.pop()?;
            stack.push(left % right)
        }
        Op::Neg => unary!(|value: f64| -value),
        Op::Ceiling => unary!(f64::ceil),
        Op::Floor => unary!(f64::floor),
        Op::Round => unary!(f64::round),
        Op::Truncate => unary!(f64::trunc),
        Op::Sqrt => {
            let value = stack.pop()?;
            if value < 0.0 {
                return None;
            }
            stack.push(value.sqrt())
        }
        Op::Sin => unary!(|value: f64| value.to_radians().sin()),
        Op::Cos => unary!(|value: f64| value.to_radians().cos()),
        Op::Atan => {
            let denominator = stack.pop()?;
            let numerator = stack.pop()?;
            stack.push(numerator.atan2(denominator).to_degrees())
        }
        Op::Exp => {
            let exponent = stack.pop()?;
            let base = stack.pop()?;
            stack.push(base.powf(exponent))
        }
        Op::Ln => {
            let value = stack.pop()?;
            if value <= 0.0 {
                return None;
            }
            stack.push(value.ln())
        }
        Op::Log => {
            let value = stack.pop()?;
            if value <= 0.0 {
                return None;
            }
            stack.push(value.ln() / 10.0_f64.ln())
        }
        Op::Cvi => unary!(f64::trunc),
        Op::Cvr => Some(()),
        Op::True => stack.push(1.0),
        Op::False => stack.push(0.0),
        Op::Eq => {
            let b = stack.pop()?;
            let a = stack.pop()?;
            stack.push_bool(a == b)
        }
        Op::Ne => {
            let b = stack.pop()?;
            let a = stack.pop()?;
            stack.push_bool(a != b)
        }
        Op::Lt => {
            let b = stack.pop()?;
            let a = stack.pop()?;
            stack.push_bool(a < b)
        }
        Op::Le => {
            let b = stack.pop()?;
            let a = stack.pop()?;
            stack.push_bool(a <= b)
        }
        Op::Gt => {
            let b = stack.pop()?;
            let a = stack.pop()?;
            stack.push_bool(a > b)
        }
        Op::Ge => {
            let b = stack.pop()?;
            let a = stack.pop()?;
            stack.push_bool(a >= b)
        }
        Op::And => {
            let b = stack.flag()?;
            let a = stack.flag()?;
            stack.push_bool(a && b)
        }
        Op::Or => {
            let b = stack.flag()?;
            let a = stack.flag()?;
            stack.push_bool(a || b)
        }
        Op::Xor => {
            let b = stack.flag()?;
            let a = stack.flag()?;
            stack.push_bool(a ^ b)
        }
        Op::Not => {
            let value = stack.pop()?;
            stack.push_bool(value == 0.0)
        }
        Op::BitShift => {
            let shift = stack.pop()?;
            let value = stack.pop()?;
            #[allow(clippy::cast_possible_truncation)]
            let (value, shift) = (value.trunc() as i64, shift.trunc() as i32);
            let result = if shift >= 0 {
                value.checked_shl(shift.unsigned_abs()).unwrap_or(0)
            } else {
                value.checked_shr(shift.unsigned_abs()).unwrap_or(0)
            };
            stack.push(result as f64)
        }
        Op::Dup => {
            if stack.len == 0 {
                return None;
            }
            let value = stack.values[stack.len - 1];
            stack.push(value)
        }
        Op::Pop => {
            stack.pop()?;
            Some(())
        }
        Op::Exch => {
            let b = stack.pop()?;
            let a = stack.pop()?;
            stack.push(b)?;
            stack.push(a)
        }
        Op::Copy => {
            let count = stack.pop()?;
            if count < 0.0 {
                return None;
            }
            let count = count.trunc() as usize;
            if count > stack.len || stack.len + count > MAX_STACK {
                return None;
            }
            let from = stack.len - count;
            for index in 0..count {
                stack.values[stack.len + index] = stack.values[from + index];
            }
            stack.len += count;
            Some(())
        }
        Op::Index => {
            let index = stack.pop()?;
            if index < 0.0 {
                return None;
            }
            let index = index.trunc() as usize;
            if index >= stack.len {
                return None;
            }
            let value = stack.values[stack.len - 1 - index];
            stack.push(value)
        }
        Op::Roll => {
            let count = stack.pop()?;
            let shift = stack.pop()?;
            if count < 0.0 || count as usize > stack.len {
                return None;
            }
            let count = count.trunc() as usize;
            if count == 0 {
                return Some(());
            }
            let start = stack.len - count;
            let shift = (shift.trunc() as i64).rem_euclid(count as i64) as usize;
            stack.values[start..stack.len].rotate_right(shift);
            Some(())
        }
        // A flat program cannot supply the procedure these consume.
        Op::If | Op::Ifelse => None,
    }
}
