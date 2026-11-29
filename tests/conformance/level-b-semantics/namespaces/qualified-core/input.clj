(ns b.qualified-core)
(clojure.core/defn add [a b] (clojure.core/+ a b))
(clojure.core/defn- shadow [inc] (clojure.core/map clojure.core/inc [inc 1]))
(clojure.core/defn drop [] :user-drop)
(defn -main []
  (clojure.core/let [str "local" [x y] [1 2]]
    (clojure.core/println (clojure.core/str "a" 1) str x y))
  (clojure.core/when (clojure.core/= 3 (add 1 2)) (println :when))
  (println (shadow 10) (drop) (clojure.core/drop 1 [1 2 3]))
  (println (clojure.core/-> 5 clojure.core/inc (clojure.core/- 1)))
  (println (clojure.core/loop [i 0 acc []] (if (clojure.core/< i 3) (recur (clojure.core/inc i) (clojure.core/conj acc i)) acc)))
  (println ((clojure.core/fn [{:keys [k]}] k) {:k :v}) (clojure.core/cond false 1 :else 2))
  (println (clojure.core/with-out-str (clojure.core/print :captured))))
(-main)
