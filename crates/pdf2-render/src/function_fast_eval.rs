//! Compilation and execution of straight-line calculator programs.

use super::super::{MAX_STEPS, Token};
use super::{Builder, Fast, Inst, MAX_STACK};

impl Fast {
    pub(crate) fn compile(program: &[Token], inputs: usize) -> Option<Self> {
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
        let first_only =
            super::deps::first_input_only(&builder.instructions, &builder.stack, inputs);
        Some(Self {
            instructions: builder.instructions,
            outputs: builder.stack,
            inputs,
            first_only,
        })
    }

    pub(crate) fn first_only(&self) -> bool {
        self.first_only
    }

    /// The stack slot of output `index`, when the program leaves one there.
    pub(crate) fn output_slot(&self, index: usize) -> Option<u8> {
        self.outputs.get(index).copied()
    }

    pub(crate) fn eval(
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

    #[inline(always)]
    pub(crate) fn execute(&self, stack: &mut [f64; 256]) -> Option<()> {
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
                Inst::AddConst(slot, value) => stack[usize::from(slot)] += value,
                Inst::SubConst(slot, value) => stack[usize::from(slot)] -= value,
                Inst::MulConst(slot, value) => stack[usize::from(slot)] *= value,
                Inst::DivConst(slot, value) => stack[usize::from(slot)] /= value,
                Inst::IdivConst(slot, value) => {
                    let slot = usize::from(slot);
                    stack[slot] = (stack[slot] / value).trunc();
                }
                Inst::ModConst(slot, value) => stack[usize::from(slot)] %= value,
                Inst::AtanConst(slot, value) => {
                    let slot = usize::from(slot);
                    stack[slot] = stack[slot].atan2(value).to_degrees();
                }
                Inst::ExpConst(slot, value) => {
                    let slot = usize::from(slot);
                    stack[slot] = stack[slot].powf(value);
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
