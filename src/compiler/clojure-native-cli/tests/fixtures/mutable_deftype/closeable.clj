(ns closeable-probe (:import [java.io Closeable]))
(defprotocol State (state [reader]))
(deftype Reader [^:unsynchronized-mutable ^long closes]
  State
  (state [_] closes)
  Closeable
  (close [_] (set! closes (inc closes))))
(deftype Plain [] State (state [_] -1))
(deftype Qualified [] java.io.Closeable (close [_] :ignored))
(let [r (->Reader 0)]
  (prn (instance? Closeable r) (instance? java.io.Closeable (->Qualified))
       (instance? Closeable (->Plain)) (instance? Closeable nil))
  (prn (.close r) (state r))
  (prn (with-open [resource r] (state resource)) (state r))
  (prn (try
         (with-open [resource r] (throw (ex-info "body" {})))
         (catch Exception e (ex-message e)))
       (state r)))
