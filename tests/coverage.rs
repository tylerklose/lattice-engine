//! Brute-force checks: every row is valid, every valid tuple is covered, every
//! forced set appears, and the coverage counts add up.

use lattice_engine::{Assignment, Engine, Model, Options, SplitMix64, generate};

fn combos(n: usize, k: usize) -> Vec<Vec<usize>> {
    if k == 0 {
        return vec![vec![]];
    }
    if n < k {
        return vec![];
    }
    let mut out = combos(n - 1, k);
    for mut c in combos(n - 1, k - 1) {
        c.push(n - 1);
        out.push(c);
    }
    out.sort();
    out
}

fn all_rows(sizes: &[usize]) -> Vec<Vec<usize>> {
    let mut rows = vec![vec![]];
    for &n in sizes {
        rows = rows
            .into_iter()
            .flat_map(|r| (0..n).map(move |v| [r.clone(), vec![v]].concat()))
            .collect();
    }
    rows
}

fn valid(model: &Model, row: &[usize]) -> bool {
    let holds = |a: Assignment| row[a.0] == a.1;
    model.invalid_pairs.iter().all(|&(a, b)| !(holds(a) && holds(b)))
        && model.requires.iter().all(|&(a, b)| !holds(a) || holds(b))
        && model
            .higher_order
            .iter()
            .all(|(ants, f)| !(ants.iter().all(|&a| holds(a)) && holds(*f)))
}

fn check(model: &Model, options: &Options) -> usize {
    let result = generate(model, options).expect("generates");
    let valid_rows: Vec<Vec<usize>> = all_rows(&model.sizes).into_iter().filter(|r| valid(model, r)).collect();
    for row in &result.rows {
        assert!(valid(model, row), "invalid row {row:?}");
    }
    for forced in &model.forced {
        assert!(
            result.rows.iter().any(|r| forced.iter().all(|&(p, v)| r[p] == v)),
            "forced {forced:?} missing"
        );
    }
    let mut needed = 0;
    for combo in combos(model.sizes.len(), model.strength) {
        let mut seen = std::collections::BTreeSet::new();
        for row in &valid_rows {
            seen.insert(combo.iter().map(|&p| row[p]).collect::<Vec<_>>());
        }
        for tuple in seen {
            needed += 1;
            assert!(
                result
                    .rows
                    .iter()
                    .any(|r| combo.iter().zip(&tuple).all(|(&p, &v)| r[p] == v)),
                "tuple {combo:?}={tuple:?} not covered"
            );
        }
    }
    assert_eq!(result.valid_tuples, needed);
    assert_eq!(result.new_coverage.iter().sum::<usize>(), needed);
    assert!(result.new_coverage.windows(2).all(|w| w[0] >= w[1]) || model.strength > 0);
    result.rows.len()
}

fn plain(sizes: &[usize], strength: usize) -> Model {
    Model {
        sizes: sizes.to_vec(),
        weights: sizes.iter().map(|&n| vec![1.0 / n as f64; n]).collect(),
        strength,
        invalid_pairs: vec![],
        requires: vec![],
        higher_order: vec![],
        forced: vec![],
    }
}

#[test]
fn unconstrained_models() {
    for (sizes, strength) in [
        (vec![3, 3, 3, 3], 2),
        (vec![2; 10], 2),
        (vec![4, 3, 2, 2, 3], 2),
        (vec![3; 6], 3),
        (vec![2, 3, 4], 3),
    ] {
        check(&plain(&sizes, strength), &Options::default());
    }
}

#[test]
fn reaches_the_optimum_on_small_known_cases() {
    // 3^4 pairwise needs 9 rows (an orthogonal array); 2^10 pairwise needs 6.
    assert_eq!(check(&plain(&[3, 3, 3, 3], 2), &Options::default()), 9);
    assert_eq!(check(&plain(&[2; 10], 2), &Options::default()), 6);
}

#[test]
fn every_constraint_primitive() {
    let mut model = plain(&[3, 2, 2, 2, 2, 2], 2);
    model.invalid_pairs = vec![((0, 2), (3, 1))];
    model.requires = vec![((4, 1), (3, 0)), ((3, 0), (4, 1))];
    model.higher_order = vec![(vec![(0, 2), (1, 1)], (2, 0))];
    model.forced = vec![vec![(0, 2), (4, 1), (3, 0)]];
    check(&model, &Options::default());
    check(
        &model,
        &Options {
            shrink_steps: 0,
            ..Options::default()
        },
    );
    check(
        &model,
        &Options {
            candidates: 1,
            ..Options::default()
        },
    );
}

#[test]
fn same_input_same_output() {
    let model = plain(&[4, 4, 3, 3, 2, 2, 2], 2);
    let a = generate(&model, &Options::default()).unwrap();
    let b = generate(&model, &Options::default()).unwrap();
    assert_eq!(a, b);
    let c = generate(
        &model,
        &Options {
            seed: 7,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(c.valid_tuples, a.valid_tuples);
}

#[test]
fn unsatisfiable_model_is_an_error() {
    let mut model = plain(&[2, 2], 2);
    model.invalid_pairs = vec![((0, 0), (1, 0)), ((0, 0), (1, 1)), ((0, 1), (1, 0)), ((0, 1), (1, 1))];
    assert!(generate(&model, &Options::default()).is_err());
}

#[test]
fn malformed_models_are_errors_not_panics() {
    use lattice_engine::Error;
    let base = plain(&[3, 3, 3], 2);
    let cases: Vec<Model> = vec![
        Model {
            weights: vec![vec![], vec![], vec![]],
            ..base.clone()
        },
        Model {
            weights: vec![vec![1.0; 3]; 2],
            ..base.clone()
        },
        Model {
            strength: 0,
            ..base.clone()
        },
        Model {
            strength: 4,
            ..base.clone()
        },
        Model {
            sizes: vec![3, 0, 3],
            ..base.clone()
        },
        Model {
            invalid_pairs: vec![((0, 3), (1, 0))],
            ..base.clone()
        },
        Model {
            requires: vec![((5, 0), (1, 0))],
            ..base.clone()
        },
        Model {
            higher_order: vec![(vec![(0, 0)], (2, 9))],
            ..base.clone()
        },
        Model {
            forced: vec![vec![(1, 7)]],
            ..base.clone()
        },
        Model {
            weights: vec![vec![f64::NAN; 3], vec![1.0; 3], vec![1.0; 3]],
            ..base.clone()
        },
    ];
    for model in cases {
        assert!(
            matches!(generate(&model, &Options::default()), Err(Error::InvalidInput(_))),
            "{model:?}"
        );
    }
}

#[test]
fn feasibility_reports_impossible_forced_sets_before_unsatisfiable_models() {
    use lattice_engine::{Engine, Error};
    // a=0 and b=0 can't coexist; forcing them together is impossible.
    let mut model = plain(&[2, 2, 2], 2);
    model.invalid_pairs = vec![((0, 0), (1, 0))];
    model.forced = vec![vec![(0, 1)], vec![(0, 0), (1, 0)]];
    let mut engine = Engine::new(model.clone()).unwrap();
    assert_eq!(engine.feasibility(), Err(Error::ForcedInfeasible(1)));
    assert_eq!(generate(&model, &Options::default()), Err(Error::ForcedInfeasible(1)));

    // Every value of parameter 0 conflicts with something required: no valid row.
    let mut none = plain(&[2, 2], 2);
    none.invalid_pairs = vec![((0, 0), (1, 0)), ((0, 0), (1, 1)), ((0, 1), (1, 0)), ((0, 1), (1, 1))];
    let mut engine = Engine::new(none.clone()).unwrap();
    assert_eq!(engine.feasibility(), Err(Error::NoValidAssignments));
    none.forced = vec![vec![(0, 0)]];
    assert_eq!(
        Engine::new(none).unwrap().feasibility(),
        Err(Error::ForcedInfeasible(0))
    );
}

#[test]
fn can_complete_answers_partial_assignments() {
    use lattice_engine::{Engine, Error};
    let mut model = plain(&[3, 2, 2], 2);
    model.requires = vec![((0, 2), (1, 1))];
    model.invalid_pairs = vec![((1, 1), (2, 0))];
    let mut engine = Engine::new(model).unwrap();
    assert_eq!(engine.can_complete(&[]), Ok(true));
    assert_eq!(engine.can_complete(&[(0, 2)]), Ok(true));
    assert_eq!(engine.can_complete(&[(0, 2), (2, 0)]), Ok(false)); // implied b=1 conflicts with c=0
    assert_eq!(engine.can_complete(&[(0, 2), (1, 0)]), Ok(false));
    assert_eq!(engine.can_complete(&[(0, 0), (0, 1)]), Ok(false));
    assert!(matches!(engine.can_complete(&[(3, 0)]), Err(Error::InvalidInput(_))));
}

fn brute_count(model: &Model) -> u64 {
    all_rows(&model.sizes).iter().filter(|row| valid(model, row)).count() as u64
}

fn counted(model: &Model) -> Option<u64> {
    Engine::new(model.clone()).unwrap().count_valid_rows(1_000_000)
}

#[test]
fn valid_row_count_matches_brute_force() {
    assert_eq!(counted(&plain(&[3, 3, 3, 3], 2)), Some(81));
    let mut model = plain(&[3, 2, 2, 2, 2, 2], 2);
    model.invalid_pairs = vec![((0, 2), (3, 1))];
    model.requires = vec![((4, 1), (3, 0)), ((3, 0), (4, 1))];
    model.higher_order = vec![(vec![(0, 2), (1, 1)], (2, 0))];
    assert_eq!(counted(&model), Some(brute_count(&model)));

    // A conditional parameter: `n/a` (value 0) exactly when the gate is off.
    let mut gated = plain(&[2, 3, 4], 2);
    gated.requires = vec![((0, 0), (2, 0))];
    gated.invalid_pairs = vec![((0, 1), (2, 0))];
    assert_eq!(counted(&gated), Some(3 + 3 * 3));
    assert_eq!(counted(&gated), Some(brute_count(&gated)));
}

fn pick(rng: &mut SplitMix64, n: usize) -> usize {
    (rng.next_u64() % n as u64) as usize
}

fn any_assignment(rng: &mut SplitMix64, sizes: &[usize]) -> Assignment {
    let p = pick(rng, sizes.len());
    (p, pick(rng, sizes[p]))
}

#[test]
fn valid_row_count_matches_brute_force_on_random_models() {
    let rng = &mut SplitMix64::new(7);
    let mut checked = 0;
    for _ in 0..200 {
        let params = 2 + pick(rng, 4);
        let sizes: Vec<usize> = (0..params).map(|_| 1 + pick(rng, 4)).collect();
        let mut model = plain(&sizes, 2);
        for _ in 0..pick(rng, 4) {
            let (a, b) = (any_assignment(rng, &sizes), any_assignment(rng, &sizes));
            if a.0 != b.0 {
                model.invalid_pairs.push((a, b));
            }
        }
        for _ in 0..pick(rng, 3) {
            let (a, b) = (any_assignment(rng, &sizes), any_assignment(rng, &sizes));
            if a.0 != b.0 {
                model.requires.push((a, b));
            }
        }
        for _ in 0..pick(rng, 2) {
            let (a, b, f) = (
                any_assignment(rng, &sizes),
                any_assignment(rng, &sizes),
                any_assignment(rng, &sizes),
            );
            if a.0 != b.0 && a.0 != f.0 && b.0 != f.0 {
                model.higher_order.push((vec![a, b], f));
            }
        }
        let Ok(engine) = Engine::new(model.clone()) else {
            continue;
        };
        assert_eq!(
            engine.count_valid_rows(1_000_000),
            Some(brute_count(&model)),
            "{model:?}"
        );
        checked += 1;
    }
    assert!(checked > 150, "only {checked} random models were well-formed");
}

#[test]
fn valid_row_count_gives_up_past_its_budget() {
    let mut model = plain(&[4; 8], 2);
    model.invalid_pairs = vec![((0, 0), (1, 0))];
    let engine = Engine::new(model.clone()).unwrap();
    assert_eq!(engine.count_valid_rows(10), None);
    assert_eq!(engine.count_valid_rows(1_000_000), Some(brute_count(&model)));
    // Unconstrained models need no search, whatever the budget.
    assert_eq!(
        Engine::new(plain(&[10; 12], 2)).unwrap().count_valid_rows(0),
        Some(10u64.pow(12))
    );
    assert_eq!(Engine::new(plain(&[1000; 7], 2)).unwrap().count_valid_rows(0), None);
}

#[test]
fn forced_rows_survive_pruning_whatever_the_seed() {
    // Found in a real session: with seeds 13, 23 and 24 this model lost the forced set {p0=0, p3=2, p4=1},
    // because pruning dropped the only row holding it once other rows covered all its pairs.
    let mut model = plain(&[4, 2, 4, 3, 4], 2);
    model.forced = vec![
        vec![(0, 2), (2, 3), (3, 1), (4, 3)],
        vec![(0, 3), (1, 0), (2, 1)],
        vec![(0, 0), (3, 2), (4, 1)],
        vec![(0, 3), (1, 1), (2, 0), (3, 2), (4, 1)],
    ];
    for seed in [7, 13, 23, 24] {
        check(
            &model,
            &Options {
                seed,
                ..Options::default()
            },
        );
    }
}

#[test]
fn every_feasible_forced_set_appears_for_any_seed() {
    // Property: random models with overlapping, partial forced sets; every forced set appears, every seed.
    let mut rng = SplitMix64::new(9359);
    let mut pick = |n: usize| (rng.next_u64() % n as u64) as usize;
    for _ in 0..200 {
        let count = 3 + pick(4);
        let sizes: Vec<usize> = (0..count).map(|_| 2 + pick(3)).collect();
        let mut model = plain(&sizes, 2);
        for _ in 0..1 + pick(4) {
            let mut set: Vec<Assignment> = Vec::new();
            for (p, &size) in sizes.iter().enumerate() {
                if pick(2) == 0 {
                    set.push((p, pick(size)));
                }
            }
            if set.len() < 2 {
                set = vec![(0, pick(sizes[0])), (1, pick(sizes[1]))];
            }
            model.forced.push(set);
        }
        for seed in 0..15 {
            check(
                &model,
                &Options {
                    seed,
                    ..Options::default()
                },
            );
        }
    }
}

#[test]
fn a_forced_row_that_adds_no_new_pairs_is_kept() {
    // Every full row of a 2x2x2 model is forced, so the later ones repeat pairs already covered.
    let mut model = plain(&[2, 2, 2], 2);
    model.forced = all_rows(&model.sizes)
        .into_iter()
        .map(|row| row.into_iter().enumerate().collect())
        .collect();
    for seed in 0..20 {
        let options = Options {
            seed,
            ..Options::default()
        };
        assert_eq!(check(&model, &options), 8);
    }
}
