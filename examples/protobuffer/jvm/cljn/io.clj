
(ns cljn.io
  (:refer-clojure :exclude [bytes])
  (:import [java.nio.charset StandardCharsets]))

(defn bytes [values]
  (byte-array
   (map unchecked-byte values)))

(defn string->bytes [value]
  (.getBytes
   ^String value
   StandardCharsets/UTF_8))

(defn bytes->vector [value]
  (mapv
   #(bit-and % 255)
   value))

(defn byte-count [value]
  (alength ^bytes value))

(defn bytes->string [value]
  (String.
   ^bytes value
   StandardCharsets/UTF_8))
