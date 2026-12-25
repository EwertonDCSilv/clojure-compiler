(ns excluded.lib.forms
  (:refer-clojure :exclude [fn defn let loop]))

;; A namespace that excludes clojure.core's fn, defn, let and loop and
;; defines its own fn macro, as schema.core does.
(defmacro fn [& _] :captured)

(clojure.core/defn pairs [xs]
  (map (clojure.core/fn [[a b]] (+ a b)) xs))

(clojure.core/defn kind [this]
  (condp = this String 'Str Long 'Long :other))

(clojure.core/defn sums []
  [(reduce + [1 2 3]) (reduce conj [] [1 2]) (apply = [1 1 1]) (apply < [1 2 3])
   (apply str ["a" "b" "c"])])
