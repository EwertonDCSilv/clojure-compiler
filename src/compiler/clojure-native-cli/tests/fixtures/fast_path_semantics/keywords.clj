(ns fast-path.keywords
  (:require [clojure.edn :as edn]))
(defn built [s] (keyword s))
(defn churn [n]
  (loop [i 0 acc 0]
    (if (= i n)
      acc
      (let [k (keyword (str "churn-" (mod i 97)))]
        (recur (inc i) (if (identical? k (keyword (str "churn-" (mod i 97)))) (inc acc) acc))))))
(defn long-text [n] (apply str (repeat n "k")))
(defn -main []
  (println (identical? :a (built "a")) (= :a (built "a")) (identical? :a :b) (= :a :b))
  (println (identical? :ns/n (keyword "ns" "n")) (= :ns/n (keyword "ns/n"))
           (name (keyword "ns" "n")) (namespace (keyword "ns" "n")))
  (println (identical? :edn (edn/read-string ":edn")) (= {:x 1} (edn/read-string "{:x 1}")))
  (println (get {(built "k") 1} :k) (get (zipmap (map #(built (str "k" %)) (range 12)) (range 12)) :k11)
           (get (sorted-map (built "b") 2 (built "a") 1) :a) (contains? #{(built "s")} :s))
  (println (contains? (into #{} (map #(built (str "h" %)) (range 20))) :h19) (= :x 'x) (= :x "x") (= "x" :x) (= :x (symbol "x")))
  (println (churn 5000))
  (let [k (built (long-text 500))]
    (println (identical? k (built (long-text 500))) (count (name k)) (= k (built (long-text 499)))))
  (let [s (long-text 481) t (str (long-text 480) "k")]
    (println (= s t) (count s) (count (str s s)) (= (symbol s) (symbol t)))))
(-main)
