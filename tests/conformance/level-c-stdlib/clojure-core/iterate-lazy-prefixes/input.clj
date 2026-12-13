(ns iterate-prefixes)

(def invoked (atom []))

(defn step [x]
  (swap! invoked conj x)
  (inc x))

(let [xs (iterate step 10)]
  (prn @invoked (seq? xs) (empty? xs))
  (let [tail (rest xs)]
    (prn @invoked (seq? tail) (first tail) @invoked)
    (prn (first (next xs)) @invoked))
  (prn (first xs) (vec (take 3 xs)) @invoked))

(let [seen (atom [])
      xs (iterate (fn [x] (swap! seen conj x) (inc x)) 30)
      tail (next xs)]
  (prn @seen (realized? xs) (realized? tail))
  (prn (nth tail 1) @seen (realized? tail)))

(let [calls (atom 0)
      xs (lazy-seq (swap! calls inc) (list 1))]
  (prn (vec (take 0 xs)) @calls))

(prn (first (drop-while #(< % 8)
                       (take-while #(< % 20)
                                   (take-while identity (iterate inc 0))))))
(prn (vec (take 4 (iterate (fn [x] (when x (dec x))) nil))))
