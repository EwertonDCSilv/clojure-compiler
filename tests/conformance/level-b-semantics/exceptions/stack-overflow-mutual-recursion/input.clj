(ns b.exceptions.stack-overflow-mutual-recursion)

(declare odd-depth)

(defn even-depth
  "Counts down from `n` through `odd-depth`, one native frame per step."
  [n]
  (if (zero? n) 0 (inc (odd-depth (dec n)))))

(defn odd-depth
  "Counts down from `n` through `even-depth`, one native frame per step."
  [n]
  (if (zero? n) 1 (inc (even-depth (dec n)))))

(defn step
  "Adds one; it calls no other function."
  [n]
  (inc n))

(defn twice
  "Adds two through `step`, a bounded chain of calls."
  [n]
  (step (step n)))

(defn through
  "Counts down from `n` by calling the function value `f` with itself."
  [f n]
  (if (zero? n) 0 (twice (f f (dec n)))))

(defn -main []
  (prn (try (even-depth 100000000) (catch StackOverflowError _ :mutual-overflow)))
  (prn (even-depth 10) (odd-depth 7))
  (prn (try (through through 100000000) (catch StackOverflowError _ :value-overflow)))
  (prn (through through 10))
  (prn (try (through (fn [f n] (f f n)) 1) (catch StackOverflowError _ :closure-overflow)))
  (prn :still-running (twice 40)))
(-main)
