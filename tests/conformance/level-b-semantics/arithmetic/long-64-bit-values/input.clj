(ns b.long-64-bit-values
  (:require [clojure.edn :as edn]))

;; Literals at the 63-bit fixnum edges and at the 64-bit Long edges.
(def edges [-9223372036854775808 -4611686018427387905 -4611686018427387904
            4611686018427387903 4611686018427387904 9223372036854775807])

(defn describe [x]
  [x (class x) (integer? x) (int? x) (number? x) (float? x)])

(doseq [x edges]
  (println (describe x)))

(println (= Long/MIN_VALUE -9223372036854775808)
         (= Long/MAX_VALUE 9223372036854775807)
         Long/MIN_VALUE Long/MAX_VALUE)

;; Boxes compare, hash and order as the Long of the same value.
(def big 4611686018427387904)
(println (= big 4611686018427387904) (= big 4611686018427387903)
         (not= Long/MIN_VALUE Long/MAX_VALUE))
(println (compare Long/MIN_VALUE -4611686018427387904)
         (compare 4611686018427387903 big)
         (compare big 4611686018427387904))
(println (sort (concat (drop 3 edges) (take 3 edges))))
(println (sort #(compare %2 %1) edges))
(println (get {big :big Long/MIN_VALUE :min} 4611686018427387904)
         (contains? #{Long/MAX_VALUE} 9223372036854775807)
         (count (set (concat edges edges))))
(println (reduce (fn [m x] (assoc m x (inc (get m x 0)))) {} [big 4611686018427387904 Long/MAX_VALUE]))

;; Quoted, syntax-quoted and printed forms.
(prn '(9223372036854775807 -9223372036854775808) `{:k 4611686018427387904})
(println (str big) (pr-str Long/MIN_VALUE) (format "%d|%s" Long/MAX_VALUE big))

;; Runtime reading accepts the 64-bit range.
(println (read-string "9223372036854775807") (read-string "-9223372036854775808")
         (class (read-string "4611686018427387904")))
(println (edn/read-string "[-9223372036854775808 4611686018427387904]"))

;; Dispatch on Long covers boxes.
(defmulti kind class)
(defmethod kind Long [_] :long)
(defmethod kind :default [_] :other)
(defprotocol Sized (size-of [x]))
(extend-protocol Sized Long (size-of [_] :long))
(println (map kind [1 big Long/MIN_VALUE]) (map size-of [1 big Long/MAX_VALUE]))
