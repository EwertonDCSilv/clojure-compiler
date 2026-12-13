(ns native-lazy-seq)

(def forced (atom []))

(defn counted [n]
  (lazy-seq
    (swap! forced conj n)
    (when (< n 3)
      (cons n (counted (inc n))))))

(let [xs (counted 0)]
  (prn @forced (seq? xs) (realized? xs) (list? xs))
  (prn (first xs) (first xs) @forced (realized? xs))
  (let [tail (rest xs)]
    (prn @forced (first tail) @forced))
  (prn (nth xs 2) (nth xs 4 :missing) (count xs) @forced)
  (prn (= xs '(0 1 2)) (pr-str xs) (= (conj xs -1) '(-1 0 1 2)))
  (prn (vec xs) (apply + xs)))

(let [calls (atom 0)
      xs (lazy-seq (swap! calls inc) (lazy-seq nil))]
  (prn (seq xs) (empty? xs) (first xs) (rest xs) @calls))

(def tries (atom 0))

(let [xs (lazy-seq
           (if (= 1 (swap! tries inc))
             (throw (ex-info "retry" {}))
             (list :ok)))]
  (prn (try (first xs) (catch Exception e (ex-message e)))
       (first xs) @tries))
