;; A record is a map, as clojure.lang.IPersistentMap on the JVM (#1231):
;; `map?` and `instance?` of the record interfaces hold, and the core and
;; library functions that dispatch on `map?` treat it as one. Records are
;; printed through `into {}`, since their printed form differs natively (#412).
(ns b.records-are-maps
  (:require [clojure.data :as data]
            [clojure.walk :as walk]))

(defrecord P [x y])

(def p (->P 1 2))

(defn plain
  "The entries of `r` as a plain map, with a marker when `r` is a P."
  [r]
  [(instance? P r) (into {} r)])

(prn (map? p) (instance? java.util.Map p) (instance? clojure.lang.IPersistentMap p)
     (instance? clojure.lang.Associative p) (instance? clojure.lang.IRecord p)
     (record? p) (coll? p) (associative? p) (map? {}) (map? [1]))
(prn (map map? [p {} [] #{} nil]) (map (partial instance? java.util.Map) [p {} []]))
(prn (into {} p) (merge {:z 3} p) (select-keys p [:x]) (= p {:x 1 :y 2}) (= {:x 1 :y 2} p))
(prn (plain (conj p [:z 3])) (plain (conj p {:w 4})) (plain (merge p {:z 3})))
(prn (plain (walk/postwalk identity p)) (walk/stringify-keys p)
     (plain (:a (walk/postwalk (fn [v] (if (number? v) (inc v) v)) {:a p}))))
(prn (data/diff p (->P 1 3)) (data/diff p {:x 1 :y 2}) (data/diff {:a p} {:a {:x 1 :y 2}}))
(prn (plain (:a (update-in {:a p} [:a :x] inc))) (get-in {:a p} [:a :y]))
(prn (reduce (fn [acc [k v]] (+ acc v)) 0 p) (reduce-kv (fn [acc k v] (conj acc k)) [] p)
     (count p) (contains? p :x) (find p :x) (keys p) (vals p))
