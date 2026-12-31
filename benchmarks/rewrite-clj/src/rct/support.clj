(ns rct.support
  "Helpers shared by the comparison programs.

  Every program prints only values that both runtimes print the same way when
  their semantics agree: maps and sets are printed in a canonical order, and
  exceptions are reduced to a marker, because class names and messages differ by
  design. The generator is a fixed linear congruential generator, so a seed gives
  the same sequence natively and on the JVM."
  (:require [clojure.string :as str]))

(defn canon
  "Returns `x` with every map and set replaced by a tagged, sorted vector.

  Sequences become lists and vectors stay vectors, recursively. Ordering uses
  `pr-str` of the canonical elements, so the result does not depend on hash order."
  [x]
  (cond
    (map? x) (into [:map] (sort-by pr-str (map (fn [[k v]] [(canon k) (canon v)]) x)))
    (set? x) (into [:set] (sort-by pr-str (map canon x)))
    (vector? x) (mapv canon x)
    (seq? x) (apply list (map canon x))
    :else x))

(defn attempt
  "Calls `f` and returns its result, or `[:threw]` when it throws anything."
  [f]
  (try
    (f)
    (catch Throwable _
      [:threw])))

(defn unnumber-gensyms
  "Replaces the counter in auto-generated symbols (`p1__2967#`, `rest__12#`)
  with `N`, because each runtime numbers its gensyms from its own counter."
  [s]
  (str/replace s #"__\d+#" "__N#"))

(defn show
  "Prints `label` followed by the canonical, readable form of `(f)`.

  The result is canonicalised and printed inside `attempt`, so an exception
  raised while a lazy result is realised is also reduced to `[:threw]`."
  [label f]
  (println label (attempt #(unnumber-gensyms (pr-str (canon (f)))))))

(defn clip
  "Returns `s`, cut to `n` characters with a trailing `...` when it is longer."
  [n s]
  (if (> (count s) n) (str (subs s 0 n) "...") s))

(defn digest
  "Returns `[length polynomial-hash first-20 last-20]` of the string `s`.

  The hash is computed here, `h' = (31 h + code) mod 1000000007`, instead of
  with `hash`, whose value is not part of the comparison contract."
  [s]
  (let [n (count s)]
    [n
     (reduce (fn [h c] (mod (+ (* h 31) (int c)) 1000000007)) 0 s)
     (subs s 0 (min n 20))
     (subs s (max 0 (- n 20)))]))

(defn repeat-str
  "Returns `s` repeated `n` times."
  [n s]
  (apply str (repeat n s)))

(def ^:private state
  "Current generator state, an integer in [0, 2^31)."
  (atom 1))

(defn reseed!
  "Sets the generator state from `seed`."
  [seed]
  (reset! state (mod seed 2147483648)))

(defn rand-below
  "Returns the next pseudo-random integer in [0, n).

  The step is `s' = (1103515245 s + 12345) mod 2^31`; every intermediate value
  fits in a 64-bit long, so no overflow semantics are involved."
  [n]
  (let [s (swap! state (fn [s] (mod (+ (* s 1103515245) 12345) 2147483648)))]
    (mod (quot s 65536) n)))

(defn pick
  "Returns a pseudo-random element of the vector `v`."
  [v]
  (nth v (rand-below (count v))))
