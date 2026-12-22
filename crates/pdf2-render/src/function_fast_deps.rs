//! Input-dependency analysis for compiled calculator programs.

use super::{Inst, MAX_STACK};

/// Whether every output and every fallible operation depends only on input 0.
pub(super) fn first_input_only(instructions: &[Inst], outputs: &[u8], inputs: usize) -> bool {
    let mut masks = [0u128; MAX_STACK];
    for (slot, mask) in masks.iter_mut().enumerate().take(inputs) {
        *mask = 1u128 << slot;
    }
    for inst in instructions {
        match *inst {
            Inst::Set(slot, _) => masks[usize::from(slot)] = 0,
            Inst::Copy(from, to) => masks[usize::from(to)] = masks[usize::from(from)],
            Inst::Add(l, r)
            | Inst::Sub(l, r)
            | Inst::Mul(l, r)
            | Inst::Atan(l, r)
            | Inst::Exp(l, r)
            | Inst::Eq(l, r)
            | Inst::Ne(l, r)
            | Inst::Lt(l, r)
            | Inst::Le(l, r)
            | Inst::Gt(l, r)
            | Inst::Ge(l, r)
            | Inst::And(l, r)
            | Inst::Or(l, r)
            | Inst::Xor(l, r)
            | Inst::BitShift(l, r) => {
                let (l, r) = (usize::from(l), usize::from(r));
                masks[l] |= masks[r];
            }
            Inst::Div(l, r) | Inst::Idiv(l, r) | Inst::Mod(l, r) => {
                let (l, r) = (usize::from(l), usize::from(r));
                if masks[r] & !1 != 0 {
                    return false;
                }
                masks[l] |= masks[r];
            }
            Inst::Sqrt(s) | Inst::Ln(s) | Inst::Log(s) => {
                if masks[usize::from(s)] & !1 != 0 {
                    return false;
                }
            }
            Inst::Abs(_)
            | Inst::Neg(_)
            | Inst::Ceiling(_)
            | Inst::Floor(_)
            | Inst::Round(_)
            | Inst::Truncate(_)
            | Inst::Sin(_)
            | Inst::Cos(_)
            | Inst::Not(_)
            | Inst::Cvi(_)
            | Inst::AddConst(_, _)
            | Inst::SubConst(_, _)
            | Inst::MulConst(_, _)
            | Inst::DivConst(_, _)
            | Inst::IdivConst(_, _)
            | Inst::ModConst(_, _)
            | Inst::AtanConst(_, _)
            | Inst::ExpConst(_, _) => {}
        }
    }
    outputs
        .iter()
        .all(|&slot| masks[usize::from(slot)] & !1 == 0)
}
