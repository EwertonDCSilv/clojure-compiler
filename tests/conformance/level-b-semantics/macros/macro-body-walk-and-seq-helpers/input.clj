;; map over several collections, set, ns-aliases and clojure.walk evaluated
;; while a macro expands (#1227), as algo.monads, core.logic, meander and
;; state-flow (through cats) do. Each macro quotes its value, so the compiled
;; program prints the data the expansion computed.
(ns user
  (:require [clojure.walk :as walk]
            [clojure.string :as str]))

(defmacro seq-helpers []
  (list 'quote
        [(map + [1 2 3] [10 20 30] [100 200])
         (mapv vector [:a :b] '(1 2 3))
         (map list "ab" [1 2])
         (set [3 1 3 2])
         (set nil)
         (count (set "hello"))]))

(defmacro alias-names []
  (let [aliases (ns-aliases *ns*)]
    (list 'quote
          (set (map (fn [[alias ns]] [alias (ns-name ns)]) aliases)))))

(defmacro walk-helpers []
  (list 'quote
        [(walk/postwalk #(if (number? %) (inc %) %) [1 {:a 2} '(3 [4])])
         (walk/prewalk #(if (map? %) (dissoc % :drop) %) {:keep 1 :drop 2 :in {:drop 3 :x 4}})
         (walk/prewalk-replace {:a :b} [:a {:a :a} #{:a}])
         (walk/postwalk-replace {1 :one} '(1 (2 1)))
         (walk/keywordize-keys {"a" 1 "b" {"c" 2} :d 3})
         (walk/stringify-keys {:a 1 :b {:c 2} "d" 3})
         (walk/walk inc #(apply + %) [1 2 3])]))

(prn (seq-helpers))
(prn (alias-names))
(prn (walk-helpers))
(prn (str/upper-case "ok"))
