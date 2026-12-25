(ns macros.expansion-collection-helpers
  (:require [clojure.set :as set]))

;; Each macro calls a collection function of clojure.core or clojure.set
;; while it expands, in the build-time interpreter, and quotes the result
;; (#1070). The set results print sorted, because the order in which a
;; compiled program prints a set is not the JVM's.

(defmacro building []
  (list 'quote
        [(into [] [1 2]) (into [0] '(1 2)) (into '(1) [2 3]) (into {} [[:a 1] [:b 2]])
         (into #{} [1 1 2]) (into nil [1]) (into [1] nil) (clojure.core/into [] #{3})
         (list* 1 [2]) (list* 1 2 [3 4]) (list* nil) (list* [1 2]) (clojure.core/list* 0 '(1))]))

(defmacro merging []
  (list 'quote
        [(merge {:a 1} {:b 2}) (merge {:a 1} {:a 3} nil {:c 4}) (merge) (merge nil)
         (merge nil {:a 1}) (merge {:a 1} [:b 2]) (clojure.core/merge {:x 1})]))

(defmacro emptying []
  (list 'quote
        [(empty [1]) (empty '(1 2)) (empty {:a 1}) (empty #{1}) (empty nil)
         (empty "abc") (empty 7) (clojure.core/empty [:x])]))

(defmacro entries []
  (let [entry (first {:a 1})]
    (list 'quote
          [(key entry) (val entry) (map key {:a 1 :b 2}) (map val {:a 1 :b 2})
           (clojure.core/key (first {:k :v})) (clojure.core/val (first {:k :v}))])))

(defmacro flattening []
  (list 'quote
        [(flatten [[1] 2]) (flatten [1 [2 [3 [4]]] '(5 (6))]) (flatten []) (flatten nil)
         (flatten 5) (flatten [{:a 1} #{2}]) (clojure.core/flatten '((a) b))]))

(defmacro grouping []
  (list 'quote
        [(group-by odd? [1 2 3 4 5]) (group-by count ["a" "bb" "c"]) (group-by :k [])
         (clojure.core/group-by first [[:a 1] [:b 2] [:a 3]])]))

(defmacro sets []
  (list 'quote
        [(set/union #{1} #{2}) (set/union) (set/union #{1 2}) (set/union #{1} #{1 2} #{3})
         (clojure.set/difference #{1 2 3} #{2}) (set/difference #{1 2}) (set/difference #{1 2 3} #{1} #{3})
         (clojure.set/intersection #{1 2 3} #{2 3 4}) (set/intersection #{1}) (set/intersection #{1 2} #{2} #{3})]))

(println (building))
(println (merging))
(println (emptying))
(println (entries))
(println (flattening))
(println (grouping))
(println (mapv (comp vec sort) (sets)))
