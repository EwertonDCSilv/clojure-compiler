;; Members data.json uses (#1294): a class hint on a deftype field,
;; .subSequence of a String and .isNaN of a Double.
(ns user
  (:import (java.io PushbackReader)))

(definterface Source
  (^int readChar []))

(deftype ReaderSource [^PushbackReader rdr ^:unsynchronized-mutable ^String last-read]
  Source
  (readChar [_]
    (set! last-read (str last-read "x"))
    (count last-read)))

(let [source (->ReaderSource :reader "")]
  (println (.readChar source) (.readChar source)))

(let [s "hello, world"]
  (println (.subSequence s 7 12) (.subSequence s 0 0) (str (.subSequence s 0 5)))
  (println (try (.subSequence s 3 99) :no
                (catch Exception _ :out-of-bounds))))

(defn check [^Double x]
  (cond (.isInfinite x) :infinite
        (.isNaN x) :nan
        :else x))

(println (map check [1.5 ##NaN ##Inf ##-Inf -0.0]))
