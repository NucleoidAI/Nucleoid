use std::num::FpCategory;

use crate::error::{Error, Result};
use crate::value::Value;

/// `Math.<name>(...)`
pub fn math(name: &str, arguments: &[Value]) -> Result<Value> {
    if arguments.iter().any(Value::is_undefined) {
        return Ok(Value::Undefined);
    }

    let first = numeric_argument(arguments, 0);

    let result = match name {
        "max" | "min" => numeric_extremum(arguments.iter().map(Value::to_number), name == "max"),
        "hypot" => numeric_hypot(arguments.iter().map(Value::to_number)),
        "gcd" => numeric_gcd(arguments.iter().map(Value::to_number)),
        "lcm" => numeric_lcm(arguments.iter().map(Value::to_number)),
        "random" => return Err(Error::type_error("Math.random is not supported")),
        "PI" => std::f64::consts::PI,
        "E" => std::f64::consts::E,
        _ => math_unary(name, first)
            .or_else(|| math_hyperbolic(name, first))
            .or_else(|| math_interpolation(name, first, arguments))
            .ok_or_else(|| Error::type_error(format!("Math.{name} is not a function")))?,
    };

    Ok(Value::Number(result))
}

fn numeric_argument(arguments: &[Value], index: usize) -> f64 {
    arguments.get(index).map_or(f64::NAN, Value::to_number)
}

fn math_unary(name: &str, first: f64) -> Option<f64> {
    Some(match name {
        "abs" | "fabs" => first.abs(),
        "square" => first * first,
        "cube" => {
            let square = first * first;
            square * first
        }
        "ceil" | "Ceiling" => first.ceil(),
        "floor" => first.floor(),
        "fract" => {
            let floor = first.floor();
            first - floor
        }
        "toRadians" => {
            let factor = std::f64::consts::PI / 180.0;
            first * factor
        }
        "round" => {
            // Compare the fraction directly: host `round` can lose precision
            // just below 0.5. Truncation also preserves negative zero.
            let integer = first.trunc();
            let fraction = first - integer;
            if fraction >= 0.5 {
                integer + 1.0
            } else if fraction < -0.5 {
                integer - 1.0
            } else {
                integer
            }
        }
        "trunc" => first.trunc(),
        "sqrt" => first.sqrt(),
        "cbrt" => first.cbrt(),
        "sign" => {
            if first > 0.0 {
                1.0
            } else if first < 0.0 {
                -1.0
            } else {
                first
            }
        }
        "exp" => first.exp(),
        "expm1" => first.exp_m1(),
        "exp2" => 2.0_f64.powf(first),
        "exp10" => 10.0_f64.powf(first),
        "log" => first.ln(),
        "log1p" => first.ln_1p(),
        "log2" => first.log2(),
        "log10" => first.log10(),
        "sin" | "Sin" => first.sin(),
        "csc" => 1.0 / first.sin(),
        "cos" => first.cos(),
        "sec" => 1.0 / first.cos(),
        "tan" => first.tan(),
        "cot" => 1.0 / first.tan(),
        "atan" => first.atan(),
        "asin" => first.asin(),
        "acos" => first.acos(),
        _ => return None,
    })
}

fn math_hyperbolic(name: &str, first: f64) -> Option<f64> {
    let magnitude = first.abs();
    Some(match name {
        "sinh" => magnitude.sinh().copysign(first),
        "cosh" => magnitude.cosh(),
        "tanh" => magnitude.tanh().copysign(first),
        "asinh" => magnitude.asinh().copysign(first),
        "acosh" => first.acosh(),
        "atanh" => magnitude.atanh().copysign(first),
        _ => return None,
    })
}

fn math_interpolation(name: &str, first: f64, arguments: &[Value]) -> Option<f64> {
    let argument = |index| numeric_argument(arguments, index);

    Some(match name {
        "pow" => first.powf(argument(1)),
        "atan2" => first.atan2(argument(1)),
        "copySign" => {
            let sign = argument(1);
            if sign.is_nan() {
                f64::NAN
            } else {
                first.copysign(sign)
            }
        }
        "floorMod" => floor_mod(first, argument(1)),
        "clamp" => numeric_clamp(first, argument(1), argument(2)),
        "saturate" => numeric_clamp(first, 0.0, 1.0),
        "smoothstep" => smoothstep(first, argument(1), argument(2)),
        "smootherstep" => smootherstep(first, argument(1), argument(2)),
        "lerp" => lerp(first, argument(1), argument(2)),
        "inverseLerp" => inverse_lerp(first, argument(1), argument(2)),
        "remap" => remap(first, argument(1), argument(2), argument(3), argument(4)),
        _ => return None,
    })
}

fn floor_mod(dividend: f64, divisor: f64) -> f64 {
    let remainder = dividend % divisor;
    if remainder == 0.0 {
        0.0_f64.copysign(divisor)
    } else if remainder.is_sign_negative() == divisor.is_sign_negative() {
        remainder
    } else {
        remainder + divisor
    }
}

fn smoothstep(first: f64, upper: f64, value: f64) -> f64 {
    // `first` is the lower bound, not clamp's value-first argument.
    // Keep normalization and the cubic as separate ordered operations.
    let numerator = value - first;
    let denominator = upper - first;
    let normalize = numerator / denominator;
    let t = numeric_clamp(normalize, 0.0, 1.0);
    let square = t * t;
    let scaled = 2.0 * t;
    let falloff = 3.0 - scaled;
    square * falloff
}

fn smootherstep(first: f64, upper: f64, value: f64) -> f64 {
    // Match the accepted normalization and quintic expression's order,
    // including its rounding; do not clamp the polynomial's result.
    let numerator = value - first;
    let denominator = upper - first;
    let normalize = numerator / denominator;
    let t = numeric_clamp(normalize, 0.0, 1.0);
    let square = t * t;
    let cube = square * t;
    let scaled = 6.0 * t;
    let offset = scaled - 15.0;
    let weighted = t * offset;
    let polynomial = weighted + 10.0;
    cube * polynomial
}

fn lerp(first: f64, end: f64, weight: f64) -> f64 {
    // Preserve ordinary subtraction, multiplication, then addition.
    // No endpoint shortcut, clamping, reordering or fused operation.
    let delta = end - first;
    let scaled = delta * weight;
    first + scaled
}

fn inverse_lerp(first: f64, end: f64, value: f64) -> f64 {
    let numerator = value - first;
    let denominator = end - first;
    numerator / denominator
}

fn remap(first: f64, end: f64, target_start: f64, target_end: f64, value: f64) -> f64 {
    // Keep inverse interpolation and interpolation's separate rounding.
    // No clamping, rescaling, endpoint shortcuts or fused operation.
    let numerator = value - first;
    let denominator = end - first;
    let weight = numerator / denominator;
    let delta = target_end - target_start;
    let scaled = delta * weight;
    target_start + scaled
}

/// Ordered min(max(...), ...), not `f64::clamp`: retain the accepted folds for
/// NaN, reversed bounds and signed zeros, without allocating runtime values.
fn numeric_clamp(value: f64, lower: f64, upper: f64) -> f64 {
    let bounded = numeric_extremum([value, lower], true);
    numeric_extremum([bounded, upper], false)
}

/// The existing Math min/max fold, shared without changing its NaN or zero rules.
fn numeric_extremum(numbers: impl IntoIterator<Item = f64>, maximum: bool) -> f64 {
    let initial = if maximum {
        f64::NEG_INFINITY
    } else {
        f64::INFINITY
    };

    numbers.into_iter().fold(initial, |extreme, number| {
        if extreme.is_nan() || number.is_nan() {
            f64::NAN
        } else if maximum {
            extreme.max(number)
        } else {
            extreme.min(number)
        }
    })
}

const HYPOT_DIRECT_MAX: f64 = 2.907_354_897_182_427_6e135;
const HYPOT_DIRECT_MIN: f64 = 3.439_552_567_074_349_4e-136;
const HYPOT_GROW: f64 = 4.149_515_568_880_993e180;
const HYPOT_SHRINK: f64 = 2.409_919_865_102_884e-181;

fn numeric_hypot(numbers: impl Iterator<Item = f64> + Clone) -> f64 {
    let mut largest = 0.0_f64;
    for number in numbers.clone() {
        if number.is_infinite() {
            return f64::INFINITY;
        }
        largest = largest.max(number.abs());
    }
    let (scale, unscale) = hypot_scale(largest);
    let sum = numbers.fold(0.0, |total, number| {
        let scaled = number * scale;
        total + scaled * scaled
    });
    sum.sqrt() * unscale
}

fn hypot_scale(largest: f64) -> (f64, f64) {
    if largest > HYPOT_DIRECT_MAX {
        (HYPOT_SHRINK, HYPOT_GROW)
    } else if largest < HYPOT_DIRECT_MIN {
        (HYPOT_GROW, HYPOT_SHRINK)
    } else {
        (1.0, 1.0)
    }
}

const EUCLID_STEPS: usize = 1476;

fn euclid(mut larger: f64, mut smaller: f64) -> f64 {
    for _ in 0..EUCLID_STEPS {
        if smaller == 0.0 {
            return larger;
        }
        let remainder = larger % smaller;
        larger = smaller;
        smaller = remainder;
    }
    debug_assert_eq!(smaller.classify(), FpCategory::Zero);
    larger
}

fn is_integer(number: f64) -> bool {
    number.fract() == 0.0
}

fn numeric_gcd(numbers: impl Iterator<Item = f64> + Clone) -> f64 {
    if !numbers.clone().all(is_integer) {
        return f64::NAN;
    }
    numbers.fold(0.0, |divisor, number| euclid(divisor, number.abs()))
}

fn numeric_lcm(numbers: impl Iterator<Item = f64> + Clone) -> f64 {
    if !numbers.clone().all(is_integer) {
        return f64::NAN;
    }
    if numbers.clone().any(|number| number == 0.0) {
        return 0.0;
    }
    let mut multiple = 1.0;
    for number in numbers {
        let magnitude = number.abs();
        let quotient = multiple / euclid(multiple, magnitude);
        multiple = quotient * magnitude;
        if multiple.is_infinite() {
            return f64::INFINITY;
        }
    }
    multiple
}

/// `Math.<name>` read as a value rather than called.
#[must_use]
pub fn math_constant(name: &str) -> Option<Value> {
    Some(match name {
        "PI" => Value::Number(std::f64::consts::PI),
        "E" => Value::Number(std::f64::consts::E),
        "LN2" => Value::Number(std::f64::consts::LN_2),
        "LN10" => Value::Number(std::f64::consts::LN_10),
        "SQRT2" => Value::Number(std::f64::consts::SQRT_2),
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
