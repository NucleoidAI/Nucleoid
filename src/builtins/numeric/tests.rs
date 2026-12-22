use std::ops::RangeInclusive;

use super::*;

fn bits(pair: (f64, f64)) -> (u64, u64) {
    (pair.0.to_bits(), pair.1.to_bits())
}

#[test]
fn hypot_constants_are_exact_powers_of_two() {
    for (constant, pattern, power) in [
        (HYPOT_DIRECT_MAX, 0x5C10_0000_0000_0000_u64, 450),
        (HYPOT_DIRECT_MIN, 0x23D0_0000_0000_0000, -450),
        (HYPOT_GROW, 0x6570_0000_0000_0000, 600),
        (HYPOT_SHRINK, 0x1A70_0000_0000_0000, -600),
    ] {
        assert_eq!(constant.to_bits(), pattern);
        assert_eq!(constant.to_bits(), 2.0_f64.powi(power).to_bits());
    }
    assert_eq!(
        (HYPOT_DIRECT_MAX * HYPOT_DIRECT_MIN).to_bits(),
        1.0_f64.to_bits()
    );
    assert_eq!((HYPOT_GROW * HYPOT_SHRINK).to_bits(), 1.0_f64.to_bits());
}

#[test]
fn hypot_scale_leaves_the_direct_range_unscaled_and_scales_beyond_it() {
    let unscaled = bits((1.0, 1.0));
    let shrink = bits((HYPOT_SHRINK, HYPOT_GROW));
    let grow = bits((HYPOT_GROW, HYPOT_SHRINK));
    for largest in [HYPOT_DIRECT_MIN, 1.0, HYPOT_DIRECT_MAX] {
        assert_eq!(bits(hypot_scale(largest)), unscaled, "{largest:e}");
    }
    let above = f64::from_bits(HYPOT_DIRECT_MAX.to_bits() + 1);
    let below = f64::from_bits(HYPOT_DIRECT_MIN.to_bits() - 1);
    for largest in [above, f64::MAX] {
        assert_eq!(bits(hypot_scale(largest)), shrink, "{largest:e}");
    }
    for largest in [below, f64::MIN_POSITIVE, f64::from_bits(1), 0.0] {
        assert_eq!(bits(hypot_scale(largest)), grow, "{largest:e}");
    }
}

#[test]
fn numeric_hypot_sums_squares_in_order_without_overflow_or_underflow() {
    let hypot = |numbers: &[f64]| numeric_hypot(numbers.iter().copied()).to_bits();
    assert_eq!(hypot(&[]), 0.0_f64.to_bits());
    assert_eq!(hypot(&[-0.0]), 0.0_f64.to_bits());
    assert_eq!(hypot(&[3.0, 4.0]), 5.0_f64.to_bits());
    assert_eq!(
        hypot(&[f64::NAN, f64::NEG_INFINITY]),
        f64::INFINITY.to_bits()
    );
    assert!(f64::from_bits(hypot(&[f64::NAN, 3.0])).is_nan());
    let scale = 2.0_f64.powi(700);
    assert_eq!(hypot(&[3.0 * scale, 4.0 * scale]), (5.0 * scale).to_bits());
    assert_eq!(hypot(&[3.0 / scale, 4.0 / scale]), (5.0 / scale).to_bits());
    let direct = 0.1_f64 * 0.1 + 0.2 * 0.2;
    assert_eq!(hypot(&[0.1, 0.2]), direct.sqrt().to_bits());
    let tiny = 2.0_f64.powi(-27);
    let one_first = [1.0, tiny, tiny, tiny, tiny, tiny, tiny, tiny, tiny];
    let one_last = [tiny, tiny, tiny, tiny, tiny, tiny, tiny, tiny, 1.0];
    assert_eq!(hypot(&one_first), 1.0_f64.to_bits());
    assert_eq!(hypot(&one_last), (1.0 + f64::EPSILON).to_bits());
}

fn fibonacci() -> impl Iterator<Item = f64> {
    std::iter::successors(Some((0.0_f64, 1.0_f64)), |&(current, next)| {
        Some((next, current + next))
    })
    .map(|(current, _)| current)
}

fn gcd(numbers: &[f64]) -> f64 {
    numeric_gcd(numbers.iter().copied())
}

fn lcm(numbers: &[f64]) -> f64 {
    numeric_lcm(numbers.iter().copied())
}

#[test]
fn euclid_steps_cover_lames_bound_for_every_pair_of_finite_numbers() {
    let first_infinite = fibonacci().position(f64::is_infinite).unwrap();
    assert_eq!(first_infinite, 1477);
    assert!(fibonacci().nth(first_infinite - 1).unwrap() < f64::MAX);
    let division_steps = first_infinite - 3;
    let swap_and_final_test = 2;
    assert_eq!(EUCLID_STEPS, division_steps + swap_and_final_test);
}

#[test]
fn euclid_takes_consecutive_fibonacci_numbers_to_their_common_divisor() {
    let numbers: Vec<f64> = fibonacci().take(79).collect();
    assert_eq!(numbers[78].to_bits(), 8_944_394_323_791_464.0_f64.to_bits());
    let scale = 2.0_f64.powi(970);
    for pair in numbers.windows(2).skip(1) {
        let (smaller, larger) = (pair[0], pair[1]);
        for factor in [1.0, scale] {
            let expected = factor.to_bits();
            assert_eq!(
                euclid(larger * factor, smaller * factor).to_bits(),
                expected
            );
            assert_eq!(
                euclid(smaller * factor, larger * factor).to_bits(),
                expected
            );
        }
    }
}

#[test]
fn integers_are_the_numbers_without_a_fractional_part() {
    let large = 2.0_f64.powi(53);
    for number in [
        0.0,
        -0.0,
        6.0,
        -7.0,
        large + 2.0,
        2.0_f64.powi(1023),
        f64::MAX,
        -f64::MAX,
    ] {
        assert!(is_integer(number), "{number:e}");
    }
    for number in [
        0.5,
        -1.5,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        large / 2.0 - 0.5,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(!is_integer(number), "{number:e}");
    }
}

#[test]
fn the_folds_take_magnitudes_from_their_identities() {
    let top = 2.0_f64.powi(1023);
    for (numbers, divisor, multiple) in [
        (&[][..], 0.0_f64, 1.0_f64),
        (&[-7.0], 7.0, 7.0),
        (&[-4.0, 6.0], 2.0, 12.0),
        (&[12.0, -18.0, 8.0], 2.0, 72.0),
        (&[0.0, 0.0], 0.0, 0.0),
        (&[-0.0], 0.0, 0.0),
        (&[-0.0, -0.0], 0.0, 0.0),
        (&[0.0, 5.0], 5.0, 0.0),
        (&[5.0, -0.0, 3.0], 1.0, 0.0),
        (&[top, 3.0, 0.0], 1.0, 0.0),
    ] {
        assert_eq!(gcd(numbers).to_bits(), divisor.to_bits(), "{numbers:?}");
        assert_eq!(lcm(numbers).to_bits(), multiple.to_bits(), "{numbers:?}");
    }
}

#[test]
fn any_number_outside_the_integers_makes_either_result_nan() {
    let top = 2.0_f64.powi(1023);
    for numbers in [
        &[1.5, 3.0][..],
        &[3.0, 1.5],
        &[0.0, f64::INFINITY],
        &[f64::NEG_INFINITY, 0.0],
        &[f64::NAN],
        &[top, 3.0, 0.5],
        &[0.0, 0.0, f64::NAN],
    ] {
        assert!(gcd(numbers).is_nan(), "{numbers:?}");
        assert!(lcm(numbers).is_nan(), "{numbers:?}");
    }
}

#[test]
fn the_multiple_divides_before_it_multiplies_and_stops_at_infinity() {
    let power = |exponent| 2.0_f64.powi(exponent);
    let below = power(53) - 1.0;
    for (numbers, multiple) in [
        (&[power(600), power(600)][..], power(600)),
        (&[power(60), 3.0], 3.0 * power(60)),
        (&[below, 3.0, 2.0], 27_021_597_764_222_972.0),
        (&[2.0, 3.0, below], 54_043_195_528_445_944.0),
        (&[f64::MAX, f64::MAX, 2.0], f64::MAX),
        (&[power(1023), 3.0], f64::INFINITY),
        (&[power(1023), 3.0, 5.0], f64::INFINITY),
        (&[f64::MAX, 3.0, 7.0, 11.0], f64::INFINITY),
    ] {
        assert_eq!(lcm(numbers).to_bits(), multiple.to_bits(), "{numbers:?}");
    }
    assert_eq!(
        gcd(&[power(60), 3.0 * power(59)]).to_bits(),
        power(59).to_bits()
    );
    assert_eq!(gcd(&[f64::MAX, power(971)]).to_bits(), power(971).to_bits());
}

fn floored(dividend: f64, divisor: f64) -> u64 {
    floor_mod(dividend, divisor).to_bits()
}

fn eighths(range: RangeInclusive<i32>) -> impl Iterator<Item = f64> {
    range.map(|eighths| f64::from(eighths) / 8.0)
}

#[test]
fn floored_remainders_take_the_divisor_sign_stay_below_it_and_leave_whole_quotients() {
    for divisor in eighths(-64..=64).filter(|divisor| divisor.classify() != FpCategory::Zero) {
        for dividend in eighths(-200..=200) {
            let result = floor_mod(dividend, divisor);
            let context = format!("{dividend} mod {divisor} = {result}");
            assert_eq!(
                result.is_sign_negative(),
                divisor.is_sign_negative(),
                "{context}"
            );
            assert!(result.abs() < divisor.abs(), "{context}");
            let quotient = (dividend - result) / divisor;
            assert_eq!(quotient.fract().abs().to_bits(), 0, "{context}");
        }
    }
}

#[test]
fn integer_remainders_equal_the_accepted_spelling_bit_for_bit() {
    for divisor in (-13..=13).filter(|divisor| *divisor != 0).map(f64::from) {
        for dividend in (-100..=100).map(f64::from) {
            let accepted = (dividend % divisor + divisor) % divisor;
            assert_eq!(
                floored(dividend, divisor),
                accepted.to_bits(),
                "{dividend} mod {divisor}"
            );
        }
    }
}

#[test]
fn every_finite_dividend_over_a_nonzero_divisor_gives_a_remainder_with_the_divisor_sign() {
    let mut state = 0x5851_F42D_4C95_7F2D_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        f64::from_bits(state)
    };
    for _ in 0..100_000 {
        let (dividend, divisor) = (next(), next());
        if !dividend.is_finite() || divisor.is_nan() || divisor.classify() == FpCategory::Zero {
            continue;
        }
        let result = floor_mod(dividend, divisor);
        let truncated = dividend % divisor;
        let context = format!("{dividend:e} mod {divisor:e} = {result:e}");
        assert!(!result.is_nan(), "{context}");
        assert_eq!(
            result.is_sign_negative(),
            divisor.is_sign_negative(),
            "{context}"
        );
        assert!(result.abs() <= divisor.abs(), "{context}");
        if truncated.is_sign_negative() == divisor.is_sign_negative()
            && truncated.classify() != FpCategory::Zero
        {
            assert_eq!(result.to_bits(), truncated.to_bits(), "{context}");
        }
    }
}

#[test]
fn the_floored_remainder_by_one_is_the_fractional_part() {
    for value in eighths(-40..=40).chain([
        -1e-20,
        1e-20,
        -0.0,
        -f64::from_bits(1),
        -2.5e-16,
        123_456.789,
        -123_456.789,
        2.0_f64.powi(60) + 2048.0,
        -f64::MAX,
    ]) {
        let fract = math_unary("fract", value).unwrap();
        assert_eq!(floored(value, 1.0), fract.to_bits(), "{value:e}");
    }
}
