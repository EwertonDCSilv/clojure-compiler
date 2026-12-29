//! Generated root-plan cases (#498, D41): a deterministic xorshift generator
//! builds valid functions with allocations, diamonds, and loops that carry
//! heap values. The safe pipeline must accept each one; removing any root
//! store, or pointing it at another rooted value, must be rejected; and
//! corrupting an operand must give an error, never a panic.

use clojure_ir::{
    compute_liveness, run_safe_pipeline, verify_function, Effects, Function, FunctionBuilder,
    InstructionKind, Representation, Terminator, ValueId, VerifyOptions,
};
use std::time::Instant;

/// Options that require a complete, proven root plan.
const STRICT: VerifyOptions = VerifyOptions {
    require_root_plan: true,
};

/// Number of generated functions per test.
const CASES: u64 = 300;

/// xorshift64: deterministic and dependency-free.
struct Rng(u64);

impl Rng {
    /// A generator for case `case`; the seed is never zero.
    fn new(case: u64) -> Self {
        Self((0x9E37_79B9_7F4A_7C15 ^ case.wrapping_mul(0x2545_F491_4F6C_DD1D)) | 1)
    }

    /// The next pseudo-random number.
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number in `0..bound`; `bound` is positive.
    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

/// Builds one structured function: `scope` holds the heap values that
/// dominate the current point.
struct Generator {
    builder: FunctionBuilder,
    rng: Rng,
    scope: Vec<ValueId>,
    /// Segments still to generate, bounding the function size.
    budget: usize,
}

impl Generator {
    /// A random scope value, or a fresh allocation when the scope is empty.
    fn pick(&mut self) -> ValueId {
        if self.scope.is_empty() {
            return self.alloc();
        }
        let index = self.rng.below(self.scope.len());
        self.scope[index]
    }

    /// Appends an allocation of up to two scope values and scopes its result.
    fn alloc(&mut self) -> ValueId {
        let count = self.rng.below(3).min(self.scope.len());
        let arguments = (0..count)
            .map(|_| self.scope[self.rng.below(self.scope.len())])
            .collect();
        let value = self.builder.append(
            InstructionKind::RuntimeCall {
                symbol: "cljn_alloc".into(),
                arguments,
            },
            Representation::HeapReference,
            Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
            None,
        );
        self.scope.push(value);
        value
    }

    /// Appends an opaque boolean, which no pass can fold.
    fn condition(&mut self) -> ValueId {
        self.builder.append(
            InstructionKind::RuntimeCall {
                symbol: "cljn_flag".into(),
                arguments: Vec::new(),
            },
            Representation::BooleanImmediate,
            Effects::READS_STATE,
            None,
        )
    }

    /// Generates up to `count` segments at nesting `depth`.
    fn segments(&mut self, count: usize, depth: usize) {
        for _ in 0..count {
            if self.budget == 0 {
                return;
            }
            self.budget -= 1;
            match self.rng.below(if depth < 2 { 4 } else { 2 }) {
                0 | 1 => {
                    self.alloc();
                }
                2 => self.diamond(depth),
                _ => self.repeat(depth),
            }
        }
    }

    /// An if/else whose sides each pass one of their values to a join.
    fn diamond(&mut self, depth: usize) {
        let condition = self.condition();
        let sides = [
            self.builder.create_block(&[]),
            self.builder.create_block(&[]),
        ];
        let join = self.builder.create_block(&[Representation::UnknownTagged]);
        self.builder.terminate(Terminator::CondBranch {
            condition,
            then_target: sides[0],
            then_arguments: Vec::new(),
            else_target: sides[1],
            else_arguments: Vec::new(),
        });
        let outer = self.scope.clone();
        for side in sides {
            self.builder.switch_to_block(side);
            let count = self.rng.below(3);
            self.segments(count, depth + 1);
            let argument = self.pick();
            self.builder.terminate(Terminator::Branch {
                target: join,
                arguments: vec![argument],
            });
            self.scope.clone_from(&outer);
        }
        self.builder.switch_to_block(join);
        self.scope.push(self.builder.parameters(join)[0]);
    }

    /// A loop whose header carries a heap value and exits with one.
    fn repeat(&mut self, depth: usize) {
        let initial = self.pick();
        let header = self.builder.create_block(&[Representation::UnknownTagged]);
        let exit = self.builder.create_block(&[Representation::UnknownTagged]);
        self.builder.terminate(Terminator::Branch {
            target: header,
            arguments: vec![initial],
        });
        let outer = self.scope.clone();
        self.builder.switch_to_block(header);
        self.scope.push(self.builder.parameters(header)[0]);
        let count = 1 + self.rng.below(3);
        self.segments(count, depth + 1);
        let condition = self.condition();
        let (again, out) = (self.pick(), self.pick());
        self.builder.terminate(Terminator::CondBranch {
            condition,
            then_target: header,
            then_arguments: vec![again],
            else_target: exit,
            else_arguments: vec![out],
        });
        self.scope = outer;
        self.builder.switch_to_block(exit);
        self.scope.push(self.builder.parameters(exit)[0]);
    }
}

/// The function of case `case`, with about `budget` segments.
fn generate(case: u64, budget: usize) -> Function {
    let mut generator = Generator {
        builder: FunctionBuilder::new(format!("case{case}")),
        rng: Rng::new(case),
        scope: Vec::new(),
        budget,
    };
    for _ in 0..generator.rng.below(3) {
        let parameter = generator
            .builder
            .add_entry_parameter(Representation::UnknownTagged);
        generator.scope.push(parameter);
    }
    generator.segments(budget, 0);
    let result = generator.pick();
    generator.builder.terminate(Terminator::Return(result));
    generator.builder.finish()
}

/// The function of case `case` after the safe pipeline, which must accept it.
fn planned(case: u64) -> Function {
    let mut function = generate(case, 12);
    if let Err(error) = run_safe_pipeline(&mut function) {
        panic!("caso {case}: {error}");
    }
    function
}

/// The `(block, index)` of every root store of `function`.
fn store_positions(function: &Function) -> Vec<(usize, usize)> {
    let mut positions = Vec::new();
    for (block, body) in function.blocks.iter().enumerate() {
        for (index, instruction) in body.instructions.iter().enumerate() {
            if matches!(instruction.kind, InstructionKind::RootStore { .. }) {
                positions.push((block, index));
            }
        }
    }
    positions
}

#[test]
fn generated_functions_get_a_proven_root_plan() {
    let mut stores = 0;
    for case in 0..CASES {
        let function = planned(case);
        verify_function(&function, STRICT).unwrap();
        stores += store_positions(&function).len();
    }
    // The cases must exercise the proof, not only trivially empty plans.
    assert!(stores > CASES as usize, "{stores} stores");
}

#[test]
fn removing_any_generated_store_is_rejected() {
    for case in 0..CASES {
        let function = planned(case);
        for (block, index) in store_positions(&function) {
            let mut mutated = function.clone();
            mutated.blocks[block].instructions.remove(index);
            let error = verify_function(&mutated, STRICT).unwrap_err().to_string();
            assert!(
                error.contains("sem root inicializado"),
                "caso {case}: {error}"
            );
        }
    }
}

#[test]
fn redirecting_a_generated_store_is_rejected() {
    for case in 0..CASES {
        let function = planned(case);
        let positions = store_positions(&function);
        let values: Vec<_> = function.root_slots.keys().copied().collect();
        for (block, index) in positions {
            let mut mutated = function.clone();
            let InstructionKind::RootStore { value, .. } =
                &mut mutated.blocks[block].instructions[index].kind
            else {
                continue;
            };
            let Some(other) = values.iter().find(|other| **other != *value) else {
                continue;
            };
            *value = *other;
            let error = verify_function(&mutated, STRICT).unwrap_err().to_string();
            // A value that does not dominate the store fails dominance first.
            // One that shares the slot (#1465) either lives on, now together
            // with the stored value, or leaves that value without its root.
            let rejected = [
                "mas o slot de",
                "não domina",
                "antes da definição",
                "compartilhado por",
                "sem root inicializado",
            ];
            assert!(
                rejected.iter().any(|reason| error.contains(reason)),
                "caso {case}: {error}"
            );
        }
    }
}

#[test]
fn corrupted_operands_fail_without_panicking() {
    for case in 0..CASES {
        let mut function = planned(case);
        let mut rng = Rng::new(case + CASES);
        let block = rng.below(function.blocks.len());
        let instructions = &mut function.blocks[block].instructions;
        if instructions.is_empty() {
            continue;
        }
        let index = rng.below(instructions.len());
        let replacement = ValueId(rng.below(200) as u32);
        let replacements = instructions[index]
            .kind
            .operands()
            .into_iter()
            .map(|operand| (operand, replacement))
            .collect();
        instructions[index].kind.rewrite_operands(&replacements);
        let _ = verify_function(&function, STRICT);
    }
}

/// Measures the pipeline and both verifier modes on large generated
/// functions; run with
/// `cargo test --release -p clojure-ir --test ir_root_generator -- --ignored --nocapture`.
#[test]
#[ignore = "measurement, not a contract"]
fn root_proof_cost() {
    for budget in [50, 200, 800] {
        let mut functions: Vec<_> = (0..20).map(|case| generate(case, budget)).collect();
        let blocks: usize = functions.iter().map(|f| f.blocks.len()).sum();
        let start = Instant::now();
        for function in &mut functions {
            run_safe_pipeline(function).unwrap();
        }
        let pipeline = start.elapsed();
        let start = Instant::now();
        for function in &functions {
            verify_function(function, VerifyOptions::default()).unwrap();
        }
        let plain = start.elapsed();
        let start = Instant::now();
        for function in &functions {
            verify_function(function, STRICT).unwrap();
        }
        let strict = start.elapsed();
        let start = Instant::now();
        for function in &functions {
            compute_liveness(function);
        }
        let liveness = start.elapsed();
        println!(
            "budget={budget} blocks={blocks} pipeline={pipeline:?} \
             verify={plain:?} strict={strict:?} liveness={liveness:?}"
        );
    }
}
