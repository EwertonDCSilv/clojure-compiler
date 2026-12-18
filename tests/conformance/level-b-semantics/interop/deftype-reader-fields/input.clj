(ns deftype-reader-fields
  (:import (java.io ByteArrayInputStream InputStream)))

(defprotocol ReaderFields
  (snapshot [r])
  (swap-bytes [r bs])
  (swap-values [r xs])
  (read-one [r]))

(deftype ReaderBuffer
    [^InputStream stream
     ^:unsynchronized-mutable ^"[B" bytes
     ^:unsynchronized-mutable ^"[Ljava.lang.Object;" values
     ^:unsynchronized-mutable ^long total]
  ReaderFields
  (snapshot [_]
    [(when bytes (vec bytes)) (when values (vec values)) total])
  (swap-bytes [_ bs] (set! bytes bs))
  (swap-values [_ xs] (set! values xs))
  (read-one [_]
    (let [n (.read stream)]
      (set! total (inc total))
      n)))

(let [r (ReaderBuffer. (ByteArrayInputStream. (byte-array [65 66]))
                       (byte-array [7]) (object-array [:a]) 0)]
  (prn (read-one r) (snapshot r))
  (swap-bytes r nil)
  (swap-values r (object-array [:b :c]))
  (prn (swap-values r [:plain]) (swap-bytes r "text"))
  (prn (read-one r) (snapshot r)))

(prn (snapshot (ReaderBuffer. "unused" nil nil 0))
     (snapshot (ReaderBuffer. nil nil nil 0)))
