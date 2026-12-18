# Transducer compatibility refinement

This refinement covers [#553](https://github.com/EwertonDCSilv/clojure-compiler/issues/553).
The historical matrix marked the eight primary symbols unverified. The probes
below classify individual calls. The shared executable catalog in
[#524](https://github.com/EwertonDCSilv/clojure-compiler/issues/524) remains open.

## Reproduce the probes

Write one expression from the evidence table to a temporary `case.clj`.
Use the repository Native executable and the local Clojure/JVM 1.12.5 classpath.

```bash
clojure-native run case.clj
clojure-native build case.clj -o case-native && ./case-native
java -XX:-UsePerfData -Xmx512m -cp "$CLOJURE_CLASSPATH" clojure.main case.clj
```

`run` invokes the bootstrap interpreter. A successful `build` followed by the
emitted binary exercises the compiler and runtime. Each probe used a separate
working directory per engine. The build timeout was 30 seconds. Other steps
had 15 seconds each. The process group used a 4 GB cgroup ceiling and zero swap.

## Contracts for the implementation slices

- Separate transducer application from reducing-function invocation. A reducing
  function can initialize with zero arguments, complete with one, and step with
  two. The three-argument `transduce` probe initializes through the original
  reducer. The explicit-init arity uses the caller's initial value.
- The transformed reducer completes once on normal exhaustion, empty input and
  successful early termination. The transformed reducer's completion result is
  the final value. A step exception propagates before completion.
- A reduced value stops pulling input. Nested reducers must forward reduced
  values across inner reduction boundaries until the owning fold stops.
  `ensure-reduced` must be idempotent. Preserve the existing Native reduced
  representation and use the current `reduced?` and `unreduced` contracts.
- Allocate state when a stateful transducer is applied to a reducing function.
  Applying the same transducer twice must create independent state, including
  for adjacent-value tracking and pending partitions.
- Preserve the current eager collection arities in compiled core. Keep
  `partition` at its collection arities and put partition transduction in
  `partition-all`. The pinned JVM rejects `(partition 2)`.
- Keep the existing explicit-init `IReduceInit` dispatch in `reduce`. Probe
  the transducing consumer with a reified reducible separately. Eduction needs
  real reduction and iteration semantics. The `sequence` consumer needs a
  separate lazy realization contract.

## Planned delivery slices

These estimates are planning proposals. Each implementation needs its own
guarded issue and observable conformance fixtures under the owning epic.

| Slice | Points | Depends on | Acceptance evidence |
| --- | ---: | --- | --- |
| `ensure-reduced` and `completing` in compiled core | 3 | #524 | Identity of an already-reduced value and reducing-function init, step and completion arities |
| `transduce` consumers in compiled core | 5 | Reducing helpers and existing #462 `IReduceInit` | Both arities, empty input, completion exactly once, early stop, step exception and custom reducible |
| Stateless `map`, `filter`, `remove`, `keep` xforms | 5 | Transduce contract | Emission and filtering with unchanged collection arities and early reduced propagation |
| `cat` and `mapcat` xforms | 5 | Transduce contract | Nested reducibles and early exit from both folds, with collection arity preserved |
| `take`, `drop` and `halt-when` | 5 | Transduce contract | Zero bounds, first trigger, early termination and completion |
| `dedupe` and `distinct` xforms | 5 | Transduce contract | Adjacent versus global equality and fresh state on reuse |
| `partition-all` xform | 5 | Transduce contract | Full and partial buffers, completion flush and early reduced propagation |
| `into` transducing arity | 5 | Transduce contract | Vector, set and map targets, empty input and existing arity compatibility |
| `eduction` reduction bridge | 8 | Transduce and #462 | Independent reductions of one eduction and explicit-init interop |
| `sequence` and eduction iteration design | 5 | Eduction bridge and existing laziness work | Define realization and iteration contracts before adding lazy consumers |

Keep function contracts in compiled core. Handle representation and protocol
dispatch in their owning layers when a future slice demonstrates the need.

## Executed evidence

Unless otherwise stated, an unqualified name refers to a public
`clojure.core` function. `reify` is an analyzer form and `IReduceInit` is a host
interface, used here only as controls for reduction dispatch. Exact first
diagnostic lines are shown for failures. Compiler acceptance requires successful
execution of the emitted binary. The interpreter column describes `run`.

Of the 40 probes, 12 compiled and produced the JVM result, 5
succeeded in the interpreter and 39 succeeded on the JVM. The compiler
rejected all eight tracked symbols on their isolated probes. The explicit-init
`reduce` control accepted the reified `IReduceInit` input. The vector control
stopped at `reduced` and visited only the first two elements.

| Probe and source | Native compiler and emitted binary | Native interpreter | Clojure/JVM 1.12.5 |
| --- | --- | --- | --- |
| **cat-step** `(let [rf (cat conj)] (prn (rf [] [1 2])))` | `error[E0101]: função não resolvida: cat` | `erro: símbolo não resolvido: cat [0:10..13]` | `[1 2]` |
| **completing** `(let [rf (completing + inc)] (prn [(rf) (rf 2 3) (rf 5)]))` | `error[E0101]: função não resolvida: completing` | `erro: símbolo não resolvido: completing [0:10..20]` | `[0 5 6]` |
| **dedupe-eager** `(prn (vec (dedupe [1 1 2 1])))` | `error[E0101]: função não resolvida: dedupe` | `erro: símbolo não resolvido: dedupe [0:11..17]` | `[1 2 1]` |
| **dedupe-xform** `(prn (fn? (dedupe)))` | `error[E0101]: função não resolvida: dedupe` | `erro: símbolo não resolvido: dedupe [0:11..17]` | `true` |
| **eduction** `(prn (reduce + 0 (eduction identity [1 2])))` | `error[E0101]: função não resolvida: eduction` | `erro: símbolo não resolvido: eduction [0:18..26]` | `3` |
| **ensure-reduced** `(let [r (reduced 1)] (prn [(identical? r (ensure-reduced r)) @(ensure-reduced 2)]))` | `error[E0101]: função não resolvida: ensure-reduced` | `erro: símbolo não resolvido: reduced [0:9..16]` | `[true 2]` |
| **halt-when** `(let [rf ((halt-when pos?) conj)] (prn (reduced? (rf [] 1))))` | `error[E0101]: função não resolvida: halt-when` | `erro: símbolo não resolvido: halt-when [0:11..20]` | `true` |
| **sequence-eager** `(prn (vec (sequence [1 2])))` | `error[E0101]: função não resolvida: sequence` | `erro: símbolo não resolvido: sequence [0:11..19]` | `[1 2]` |
| **sequence-xform** `(prn (vec (sequence identity [1 2])))` | `error[E0101]: função não resolvida: sequence` | `erro: símbolo não resolvido: sequence [0:11..19]` | `[1 2]` |
| **reduce-reified** `(let [r (reify clojure.lang.IReduceInit (reduce [_ f init] (f init 3)))] (prn (reduce + 0 r)))` | `3` | `erro: símbolo não resolvido: reify [0:9..14]` | `3` |
| **transduce-reified** `(let [r (reify clojure.lang.IReduceInit (reduce [_ f init] (f init 3)))] (prn (transduce identity + 0 r)))` | `error[E0101]: função não resolvida: transduce` | `erro: símbolo não resolvido: reify [0:9..14]` | `3` |
| **completion-empty** `(let [calls (atom 0) rf (fn ([] 0) ([acc] (swap! calls inc) (+ acc 10)) ([acc x] (+ acc x)))] (prn [(transduce identity rf []) @calls]))` | `error[E0101]: função não resolvida: transduce` | `erro: símbolo não resolvido: atom [0:13..17]` | `[10 1]` |
| **transduce-init** `(prn (transduce identity + []))` | `error[E0101]: função não resolvida: transduce` | `erro: símbolo não resolvido: transduce [0:6..15]` | `0` |
| **transduce-explicit** `(prn (transduce identity + 0 [1 2]))` | `error[E0101]: função não resolvida: transduce` | `erro: símbolo não resolvido: transduce [0:6..15]` | `3` |
| **reduce-stop** `(let [seen (atom []) r (reduce (fn [acc x] (swap! seen conj x) (if (= x 2) (reduced acc) (+ acc x))) 0 [1 2 3])] (prn [r @seen]))` | `[1 [1 2]]` | `erro: símbolo não resolvido: atom [0:12..16]` | `[1 [1 2]]` |
| **completion-once** `(let [calls (atom 0) rf (fn ([] 0) ([acc] (swap! calls inc) acc) ([acc x] (+ acc x)))] (prn [(transduce identity rf [1 2]) @calls]))` | `error[E0101]: função não resolvida: transduce` | `erro: símbolo não resolvido: atom [0:13..17]` | `[3 1]` |
| **transduce-stop** `(let [seen (atom []) calls (atom 0) rf (fn ([acc] (swap! calls inc) acc) ([acc x] (swap! seen conj x) (if (= x 2) (reduced acc) (+ acc x))))] (prn [(transduce identity rf 0 [1 2 3]) @seen @calls]))` | `error[E0101]: função não resolvida: transduce` | `erro: símbolo não resolvido: atom [0:12..16]` | `[1 [1 2] 1]` |
| **state-reuse** `(let [xf (dedupe)] (prn [(into [] xf [1 1 2]) (into [] xf [2 2 1])]))` | `error[E0101]: função não resolvida: dedupe` | `erro: símbolo não resolvido: dedupe [0:10..16]` | `[[1 2] [2 1]]` |
| **step-exception** `(let [calls (atom 0) rf (fn ([acc] (swap! calls inc) acc) ([acc x] (throw (ex-info "step" {}))))] (try (transduce identity rf 0 [1]) (catch Exception e (prn [(ex-message e) @calls]))))` | `error[E0101]: função não resolvida: transduce` | `erro: símbolo não resolvido: atom [0:13..17]` | `["step" 0]` |
| **map-eager** `(prn (vec (map inc [1 2])))` | `[2 3]` | `[2 3]` | `[2 3]` |
| **map-xform** `(prn (fn? (map inc)))` | `error[E0103]: aridade errada ao chamar map: recebeu 1` | `erro: aridade errada: map recebeu 1 args [0:10..19]` | `true` |
| **filter-eager** `(prn (vec (filter odd? [1 2 3])))` | `[1 3]` | `[1 3]` | `[1 3]` |
| **filter-xform** `(prn (fn? (filter odd?)))` | `error[E0103]: aridade errada ao chamar filter: recebeu 1` | `erro: aridade errada: filter recebeu 1 args [0:10..23]` | `true` |
| **remove-eager** `(prn (vec (remove odd? [1 2 3])))` | `[2]` | `[2]` | `[2]` |
| **remove-xform** `(prn (fn? (remove odd?)))` | `error[E0103]: aridade errada ao chamar remove: recebeu 1` | `erro: aridade errada: remove recebeu 1 args [0:10..23]` | `true` |
| **keep-eager** `(prn (vec (keep identity [nil 1 nil 2])))` | `[1 2]` | `erro: símbolo não resolvido: keep [0:11..15]` | `[1 2]` |
| **keep-xform** `(prn (fn? (keep identity)))` | `error[E0103]: aridade errada ao chamar keep: recebeu 1` | `erro: símbolo não resolvido: keep [0:11..15]` | `true` |
| **mapcat-eager** `(prn (vec (mapcat vector [1 2])))` | `[1 2]` | `erro: símbolo não resolvido: mapcat [0:11..17]` | `[1 2]` |
| **mapcat-xform** `(prn (fn? (mapcat vector)))` | `error[E0103]: aridade errada ao chamar mapcat: recebeu 1` | `erro: símbolo não resolvido: mapcat [0:11..17]` | `true` |
| **take-eager** `(prn (vec (take 2 [1 2 3])))` | `[1 2]` | `[1 2]` | `[1 2]` |
| **take-xform** `(prn (fn? (take 2)))` | `error[E0103]: aridade errada ao chamar take: recebeu 1` | `erro: aridade errada: take recebeu 1 args [0:10..18]` | `true` |
| **drop-eager** `(prn (vec (drop 2 [1 2 3])))` | `[3]` | `[3]` | `[3]` |
| **drop-xform** `(prn (fn? (drop 2)))` | `error[E0103]: aridade errada ao chamar drop: recebeu 1` | `erro: aridade errada: drop recebeu 1 args [0:10..18]` | `true` |
| **partition-eager** `(prn (mapv vec (partition 2 [1 2 3])))` | `[[1 2]]` | `erro: símbolo não resolvido: partition [0:16..25]` | `[[1 2]]` |
| **partition-xform** `(prn (fn? (partition 2)))` | `error[E0103]: aridade errada ao chamar partition: recebeu 1` | `erro: símbolo não resolvido: partition [0:11..20]` | `Execution error (ArityException) at user/eval1 (case.clj:1).` |
| **partition-all-xform** `(prn (fn? (partition-all 2)))` | `error[E0101]: função não resolvida: partition-all` | `erro: símbolo não resolvido: partition-all [0:11..24]` | `true` |
| **distinct-eager** `(prn (vec (distinct [1 1 2 1])))` | `[1 2]` | `erro: símbolo não resolvido: distinct [0:11..19]` | `[1 2]` |
| **distinct-xform** `(prn (fn? (distinct)))` | `error[E0103]: aridade errada ao chamar distinct: recebeu 0` | `erro: símbolo não resolvido: distinct [0:11..19]` | `true` |
| **into-eager** `(prn (into [] [1 2]))` | `[1 2]` | `erro: símbolo não resolvido: into [0:6..10]` | `[1 2]` |
| **into-xform** `(prn (into [] identity [1 2]))` | `error[E0103]: aridade errada ao chamar into: recebeu 3` | `erro: símbolo não resolvido: into [0:6..10]` | `[1 2]` |
