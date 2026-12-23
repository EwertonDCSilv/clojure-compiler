(ns ext.approx
  (:require [clojure.test :as t]))

(defn close?
  "Whether `a` and `b` differ by less than `eps`."
  [a b eps]
  (< (Math/abs (- a b)) eps))

(defn roughly-form
  "The code of `(is (roughly a b))`: passes when `a` and `b` are close."
  [msg form]
  (let [[_ a b] form]
    `(let [a# ~a
           b# ~b]
       (if (close? a# b# 0.01)
         (t/do-report {:type :pass :message ~msg :expected '~form :actual a#})
         (t/do-report {:type :fail :message ~msg :expected '~form
                       :actual (list '~'not-close a# b#)})))))

(defmethod t/assert-expr 'roughly [msg form]
  (roughly-form msg form))
