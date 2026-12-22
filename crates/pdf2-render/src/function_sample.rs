//! Multilinear interpolation in sampled `/Function` tables (7.10.2).

#[derive(Clone, Copy)]
struct Active {
    low: usize,
    high: usize,
    fraction: f64,
    stride: usize,
}

#[allow(clippy::cast_precision_loss)]
fn axis_sample(
    size: usize,
    axis: usize,
    encode: &[f64],
    inputs: &[f64],
    domain: &[(f64, f64)],
) -> (usize, usize, f64) {
    let default_high = (size.max(1) - 1) as f64;
    let (low, high) = encode
        .get(axis * 2)
        .copied()
        .zip(encode.get(axis * 2 + 1).copied())
        .unwrap_or((0.0, default_high));
    let raw = inputs.get(axis).copied().unwrap_or(0.0);
    let value = domain
        .get(axis)
        .map_or(raw, |(low, high)| raw.clamp(*low, *high));
    let position = (low + value * (high - low)).clamp(0.0, (size as f64).max(1.0));
    let low_index = (position.floor() as usize).min(size.saturating_sub(1));
    let fraction = (position - position.floor()).clamp(0.0, 1.0);
    (low_index, (low_index + 1).min(size - 1), fraction)
}

fn decode_pair(output: usize, decode: &[f64], range: &[(f64, f64)]) -> (f64, f64) {
    decode
        .get(output * 2)
        .copied()
        .zip(decode.get(output * 2 + 1).copied())
        .or_else(|| range.get(output).copied())
        .unwrap_or((0.0, 1.0))
}

/// Decode the packed samples once into output-space values, plus the value a
/// missing sample falls back to, so the per-pixel loop does no bit unpacking.
pub(crate) fn decode_table(
    samples: &[u32],
    bits: u8,
    decode: &[f64],
    range: &[(f64, f64)],
    outputs: usize,
) -> (Vec<f64>, Vec<f64>) {
    let max_bits = if bits >= 32 {
        u32::MAX
    } else {
        (1u32 << bits) - 1
    };
    let defaults: Vec<f64> = (0..outputs)
        .map(|output| decode_pair(output, decode, range).0)
        .collect();
    let mut values = Vec::with_capacity(samples.len());
    for (index, raw) in samples.iter().enumerate() {
        let output = index % outputs;
        let (from, to) = decode_pair(output, decode, range);
        #[allow(clippy::cast_precision_loss)]
        let normalised = if max_bits == 0 {
            0.0
        } else {
            f64::from(*raw) / f64::from(max_bits)
        };
        values.push(from + normalised * (to - from));
    }
    (values, defaults)
}

#[derive(Clone, Copy)]
struct Axis {
    low: f64,
    high: f64,
    scale: f64,
    max: f64,
    last: usize,
}

impl Axis {
    fn new(size: usize, (low, high): (f64, f64)) -> Self {
        Self {
            low,
            high,
            #[allow(clippy::cast_precision_loss)]
            scale: (size.max(1) - 1) as f64,
            #[allow(clippy::cast_precision_loss)]
            max: size as f64,
            last: size.saturating_sub(1),
        }
    }

    #[inline]
    fn sample(self, input: f64) -> (usize, usize, f64) {
        let value = input.clamp(self.low, self.high);
        let position = (value * self.scale).clamp(0.0, self.max);
        let floor = position.floor();
        let index = (floor as usize).min(self.last);
        let fraction = (position - floor).clamp(0.0, 1.0);
        (index, (index + 1).min(self.last), fraction)
    }
}

/// A full two-axis sampled table evaluated into a caller's four-slot buffer.
pub(crate) struct Sampled2<'a> {
    axes: [Axis; 2],
    stride: usize,
    values: &'a [f64],
    /// Up to four output ranges, padded with a no-op range for missing entries
    /// so clamping is a fixed-size loop instead of a zipped slice.
    range: [(f64, f64); 4],
    outputs: usize,
    /// Every output is clamped to a range inside `[0, 1]`, so direct RGB/CMYK
    /// conversion need not clamp its inputs again.
    in_unit: bool,
    /// Every output's range is exactly `[0, 1]` and every decoded sample is in
    /// `[0, 1]`: a non-negative interpolation of them cannot leave `[0, 1]`
    /// except by a few ulps, which the byte conversion's own clamp absorbs, so
    /// the per-pixel range clamp is a no-op.
    skip_clamp: bool,
}

impl<'a> Sampled2<'a> {
    pub(crate) fn new(
        sizes: [usize; 2],
        domain: [(f64, f64); 2],
        values: &'a [f64],
        range: &'a [(f64, f64)],
        outputs: usize,
    ) -> Option<Self> {
        if sizes[0] == 0 || sizes[1] == 0 || outputs == 0 || outputs > 4 {
            return None;
        }
        let total = sizes[0].checked_mul(sizes[1])?.checked_mul(outputs)?;
        if values.len() < total {
            return None;
        }
        let mut ranges = [(f64::NEG_INFINITY, f64::INFINITY); 4];
        for (slot, &pair) in ranges.iter_mut().zip(range) {
            *slot = pair;
        }
        let in_unit = range.len() >= outputs
            && range
                .iter()
                .take(outputs)
                .all(|&(low, high)| low >= 0.0 && high <= 1.0);
        let skip_clamp = range.len() >= outputs
            && range
                .iter()
                .take(outputs)
                .all(|&(low, high)| low == 0.0 && high == 1.0)
            && values[..total]
                .iter()
                .all(|&value| (0.0..=1.0).contains(&value));
        Some(Self {
            axes: [
                Axis::new(sizes[0], domain[0]),
                Axis::new(sizes[1], domain[1]),
            ],
            stride: sizes[0].max(1),
            values,
            range: ranges,
            outputs,
            in_unit,
            skip_clamp,
        })
    }

    pub(crate) fn outputs(&self) -> usize {
        self.outputs
    }

    /// Whether every evaluated output is clamped into `[0, 1]` (or NaN).
    pub(crate) fn range_in_unit(&self) -> bool {
        self.in_unit
    }

    /// Whether the table samples already lie in `[0, 1]` and every range is
    /// exactly `[0, 1]`, making the output clamp a no-op.
    pub(crate) fn skip_clamp(&self) -> bool {
        self.skip_clamp
    }

    #[inline]
    pub(crate) fn eval<const N: usize>(&self, x: f64, y: f64, out: &mut [f64; 4]) {
        let x = self.axes[0].sample(x);
        let y = self.axes[1].sample(y);
        self.eval_prepared::<N>(x, y, out);
    }

    /// The first axis sample at input `x`, for reuse across pixels sharing it.
    #[inline]
    pub(crate) fn sample_x(&self, x: f64) -> (usize, usize, f64) {
        self.axes[0].sample(x)
    }

    /// The second axis sample at input `y`, for reuse across pixels sharing it.
    #[inline]
    pub(crate) fn sample_y(&self, y: f64) -> (usize, usize, f64) {
        self.axes[1].sample(y)
    }

    /// Whether the table is 2×2: both rows can be interpolated along `x`
    /// once per column, and then combined along `y` per pixel.
    pub(crate) fn is_bilinear(&self) -> bool {
        self.axes[0].last == 1 && self.axes[1].last == 1
    }

    /// Interpolate both table rows along `x` at a prepared sample, for
    /// [`Sampled2::eval_rows`].
    #[inline]
    pub(crate) fn sample_x_rows<const N: usize>(&self, x: (usize, usize, f64)) -> [[f64; 4]; 2] {
        let (l0, h0, f0) = x;
        let (w0, w1) = (1.0 - f0, f0);
        let mut rows = [[0.0; 4]; 2];
        for (row, out) in rows.iter_mut().enumerate() {
            let base = row * 2 * N;
            let low = &self.values[base + l0 * N..base + (l0 + 1) * N];
            let high = &self.values[base + h0 * N..base + (h0 + 1) * N];
            for ((slot, a), b) in out.iter_mut().zip(low).zip(high) {
                *slot = w0 * *a + w1 * *b;
            }
        }
        rows
    }

    /// Evaluate a 2×2 table from its two `x`-interpolated rows at prepared `y`.
    #[inline(always)]
    pub(crate) fn eval_rows<const N: usize>(
        &self,
        rows: &[[f64; 4]; 2],
        y: (usize, usize, f64),
        out: &mut [f64; 4],
    ) {
        let (l1, h1, f1) = y;
        let low = &rows[usize::from(l1 != 0)];
        let high = &rows[usize::from(h1 != 0)];
        let (w0, w1) = (1.0 - f1, f1);
        for index in 0..N {
            let value = w0 * low[index] + w1 * high[index];
            out[index] = if self.skip_clamp {
                value
            } else {
                let (low, high) = self.range[index];
                value.clamp(low, high)
            };
        }
    }

    /// [`Sampled2::eval`] with both axis samples already taken.
    #[inline(always)]
    pub(crate) fn eval_prepared<const N: usize>(
        &self,
        x: (usize, usize, f64),
        y: (usize, usize, f64),
        out: &mut [f64; 4],
    ) {
        let (l0, h0, f0) = x;
        let (l1, h1, f1) = y;
        let stride = self.stride;
        // Accumulate in fixed-size locals and write the caller's buffer once at
        // the end: the corners' table slices are bounds-checked once each, and
        // no panic path can observe a half-updated output, which lets the
        // compiler keep every output in a register across the four corners.
        let mut sums = [0.0_f64; N];
        let low = (l1 * stride) * N;
        let high = (h1 * stride) * N;
        let (low_l0, low_h0) = (l0 * N, h0 * N);
        let weight = (1.0 - f0) * (1.0 - f1);
        if weight > 0.0 {
            let base = low + low_l0;
            for (sum, value) in sums.iter_mut().zip(&self.values[base..base + N]) {
                *sum += weight * *value;
            }
        }
        let weight = f0 * (1.0 - f1);
        if weight > 0.0 {
            let base = low + low_h0;
            for (sum, value) in sums.iter_mut().zip(&self.values[base..base + N]) {
                *sum += weight * *value;
            }
        }
        let weight = (1.0 - f0) * f1;
        if weight > 0.0 {
            let base = high + low_l0;
            for (sum, value) in sums.iter_mut().zip(&self.values[base..base + N]) {
                *sum += weight * *value;
            }
        }
        let weight = f0 * f1;
        if weight > 0.0 {
            let base = high + low_h0;
            for (sum, value) in sums.iter_mut().zip(&self.values[base..base + N]) {
                *sum += weight * *value;
            }
        }
        if !self.skip_clamp {
            for (sum, &(low, high)) in sums.iter_mut().zip(&self.range) {
                *sum = sum.clamp(low, high);
            }
        }
        for (slot, sum) in out.iter_mut().zip(sums) {
            *slot = sum;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sample_into(
    sizes: &[usize],
    encode: &[f64],
    values: &[f64],
    defaults: &[f64],
    inputs: &[f64],
    domain: &[(f64, f64)],
    active_len: usize,
    outputs: usize,
    out: &mut Vec<f64>,
) {
    out.clear();
    if sizes.is_empty() {
        return;
    }
    let interpolate = active_len <= 8;
    out.reserve(outputs);
    if active_len == 0 {
        for output in 0..outputs {
            out.push(
                values
                    .get(output)
                    .copied()
                    .unwrap_or_else(|| defaults.get(output).copied().unwrap_or(0.0)),
            );
        }
        return;
    }
    if interpolate {
        if active_len == 2 && sizes.len() == 2 && encode.is_empty() {
            let sample_axis = |axis: usize, size: usize, inputs: &[f64]| {
                let raw = inputs.get(axis).copied().unwrap_or(0.0);
                let value = domain
                    .get(axis)
                    .map_or(raw, |(low, high)| raw.clamp(*low, *high));
                let position = (value * (size.max(1) - 1) as f64).clamp(0.0, size as f64);
                let low = (position.floor() as usize).min(size.saturating_sub(1));
                let fraction = (position - position.floor()).clamp(0.0, 1.0);
                (low, (low + 1).min(size - 1), fraction)
            };
            let (l0, h0, f0) = sample_axis(0, sizes[0], inputs);
            let (l1, h1, f1) = sample_axis(1, sizes[1], inputs);
            let stride = sizes[0].max(1);
            let corners = [
                (l0 + l1 * stride, (1.0 - f0) * (1.0 - f1)),
                (h0 + l1 * stride, f0 * (1.0 - f1)),
                (l0 + h1 * stride, (1.0 - f0) * f1),
                (h0 + h1 * stride, f0 * f1),
            ];
            corners_into(&corners, outputs, values, defaults, out);
            return;
        }
        if active_len == 2 && sizes.len() == 2 {
            let (l0, h0, f0) = axis_sample(sizes[0], 0, encode, inputs, domain);
            let (l1, h1, f1) = axis_sample(sizes[1], 1, encode, inputs, domain);
            let stride = sizes[0].max(1);
            let corners = [
                (l0 + l1 * stride, (1.0 - f0) * (1.0 - f1)),
                (h0 + l1 * stride, f0 * (1.0 - f1)),
                (l0 + h1 * stride, (1.0 - f0) * f1),
                (h0 + h1 * stride, f0 * f1),
            ];
            corners_into(&corners, outputs, values, defaults, out);
            return;
        }
        let mut active = [Active {
            low: 0,
            high: 0,
            fraction: 0.0,
            stride: 0,
        }; 8];
        let mut stride = 1usize;
        let mut count = 0usize;
        for (axis, &size) in sizes.iter().enumerate() {
            if size > 1 {
                let (low, high, fraction) = axis_sample(size, axis, encode, inputs, domain);
                active[count] = Active {
                    low,
                    high,
                    fraction,
                    stride,
                };
                count += 1;
            }
            stride *= size.max(1);
        }
        if active_len == 2 {
            let first = active[0];
            let second = active[1];
            let corners = [
                (
                    first.low * first.stride + second.low * second.stride,
                    (1.0 - first.fraction) * (1.0 - second.fraction),
                ),
                (
                    first.high * first.stride + second.low * second.stride,
                    first.fraction * (1.0 - second.fraction),
                ),
                (
                    first.low * first.stride + second.high * second.stride,
                    (1.0 - first.fraction) * second.fraction,
                ),
                (
                    first.high * first.stride + second.high * second.stride,
                    first.fraction * second.fraction,
                ),
            ];
            corners_into(&corners, outputs, values, defaults, out);
            return;
        }
        let corners = 1usize << active_len;
        for output in 0..outputs {
            let fallback = defaults.get(output).copied().unwrap_or(0.0);
            let mut accumulator = 0.0;
            for corner in 0..corners {
                let mut weight = 1.0;
                let mut index = 0usize;
                for (position, axis) in active.iter().enumerate().take(active_len) {
                    if corner & (1 << position) != 0 {
                        weight *= axis.fraction;
                        index += axis.high * axis.stride;
                    } else {
                        weight *= 1.0 - axis.fraction;
                        index += axis.low * axis.stride;
                    }
                }
                if weight <= 0.0 {
                    continue;
                }
                let value = values
                    .get(index * outputs + output)
                    .copied()
                    .unwrap_or(fallback);
                accumulator += weight * value;
            }
            out.push(accumulator);
        }
        return;
    }
    let mut index = 0usize;
    let mut stride = 1usize;
    for (axis, &size) in sizes.iter().enumerate() {
        if size > 1 {
            let (low, high, fraction) = axis_sample(size, axis, encode, inputs, domain);
            index += if fraction >= 0.5 { high } else { low } * stride;
        }
        stride *= size.max(1);
    }
    for output in 0..outputs {
        let fallback = defaults.get(output).copied().unwrap_or(0.0);
        out.push(
            values
                .get(index * outputs + output)
                .copied()
                .unwrap_or(fallback),
        );
    }
}

fn corners_into<const N: usize>(
    corners: &[(usize, f64); N],
    outputs: usize,
    values: &[f64],
    defaults: &[f64],
    out: &mut Vec<f64>,
) {
    out.clear();
    out.resize(outputs, 0.0);
    for &(index, weight) in corners {
        if weight <= 0.0 {
            continue;
        }
        let base = index * outputs;
        for (output, sum) in out.iter_mut().enumerate() {
            let fallback = defaults.get(output).copied().unwrap_or(0.0);
            let value = values.get(base + output).copied().unwrap_or(fallback);
            *sum += weight * value;
        }
    }
}
