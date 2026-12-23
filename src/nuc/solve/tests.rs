use crate::nuc::search::combination;
use crate::value::Value;

fn domains(sizes: &[i32]) -> Vec<Vec<Value>> {
    sizes
        .iter()
        .map(|&size| (0..size).map(Value::number).collect())
        .collect()
}

#[test]
fn trials_number_the_combinations_with_the_first_domain_varying_slowest() {
    let domains = domains(&[2, 3, 2]);
    let mut trial = 0;
    for first in &domains[0] {
        for second in &domains[1] {
            for third in &domains[2] {
                assert_eq!(
                    combination(&domains, trial),
                    Some(vec![first, second, third]),
                    "{trial}"
                );
                trial += 1;
            }
        }
    }
    for beyond in [trial, trial + 1, 2 * trial, usize::MAX] {
        assert_eq!(combination(&domains, beyond), None, "{beyond}");
    }
}

#[test]
fn every_domain_offers_a_candidate_to_a_combination() {
    for sizes in [&[0][..], &[0, 2], &[2, 0], &[2, 0, 3]] {
        for trial in [0, 1, 6] {
            assert_eq!(combination(&domains(sizes), trial), None, "{sizes:?}");
        }
    }
    assert_eq!(combination(&[], 0), Some(Vec::new()));
    assert_eq!(combination(&[], 1), None);
}

#[test]
fn combinations_may_outnumber_every_trial_number() {
    let domains = domains(&[2; 65]);
    let picks = |trial: usize| {
        combination(&domains, trial).map(|candidates| {
            candidates
                .into_iter()
                .filter(|candidate| candidate.truthy())
                .count()
        })
    };
    assert_eq!(picks(0), Some(0));
    assert_eq!(picks(5), Some(2));
    assert_eq!(picks(usize::MAX), usize::try_from(usize::BITS).ok());
}
