;; Inline fast paths of the core predicates (#1380): zero?, even?, odd?,
;; integer? and reduced? test a fixnum inline and keep the compiled-core call
;; for any other operand; some?, true? and false? compare one word.
(defn outcome [f]
  (try (f)
       (catch Exception e [(symbol (.getName (class e))) (ex-message e)])))

(def fix-max 4611686018427387903)
(def fix-min -4611686018427387904)

(defn numeric [x] [(zero? x) (integer? x) (reduced? x)])
(prn (numeric 0) (numeric 1) (numeric -1) (numeric fix-max) (numeric fix-min))
(prn (numeric 9223372036854775807) (numeric -9223372036854775808) (numeric 0N))
(prn (numeric 0.0) (numeric -0.0) (numeric ##NaN) (numeric 1/2) (numeric 0M))

(defn parity [x] [(even? x) (odd? x)])
(prn (parity 0) (parity 1) (parity -1) (parity -2) (parity 7) (parity -7))
(prn (parity fix-max) (parity fix-min) (parity (inc fix-max)) (parity (dec fix-min)))
(prn (parity 9223372036854775807) (parity -9223372036854775808) (parity 4N) (parity 5N))
(prn (outcome #(even? 2.0)) (outcome #(odd? 1/2)) (outcome #(even? nil)))

(defn tests [x]
  [(if (zero? x) :zero :nonzero) (if (even? x) :even :odd)
   (if (odd? x) :odd :even) (if (integer? x) :int :other)])
(prn (tests 0) (tests 3) (tests -4) (tests fix-min) (tests 12N))
(prn (outcome #(tests 2.5)))

(prn (reduced? (reduced 1)) (reduced? nil) (reduced? :k) (reduced? 0)
     (if (reduced? (reduced nil)) :reduced :plain) (if (reduced? 1) :reduced :plain))
(prn (map integer? [nil "1" \1 1.0 1/3 2N 3 (byte 4) (short 5) (int 6)]))
(prn (map zero? [0 0.0 -0.0 0N 0M 0/5 (byte 0) (short 0) (int 0)]))

(defn totals [x] [(some? x) (true? x) (false? x)])
(prn (totals nil) (totals false) (totals true) (totals 0) (totals "") (totals []))

(let [zero? (fn [x] (= x :none)) even? (fn [x] (list :even x))
      some? (fn [x] [:some x])]
  (prn (zero? 0) (zero? :none) (even? 3) (some? nil)))
(prn (count (filter even? (range -10 11))) (count (filter odd? (range -10 11)))
     (count (filter zero? (range -10 11))))

(let [v [1] k :a s (str "a")]
  (prn (identical? 5 5) (identical? 0 0) (identical? -3 -3) (identical? 5 6)
       (identical? nil nil) (identical? false false) (identical? nil false)
       (identical? v v) (identical? [1] [2]) (identical? k :a) (identical? s s)
       (if (identical? v v) :same :different) (if (identical? 1 2) :same :different)))
