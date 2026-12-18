(ns stream-arities
  (:import (java.io ByteArrayInputStream ByteArrayOutputStream OutputStreamWriter)))

(let [input (ByteArrayInputStream. (byte-array [1 -1 3]))
      buffer (byte-array [9 9])]
  (prn (.read input (byte-array 0)))
  (prn (.read input buffer) (vec buffer))
  (prn (.read input buffer) (vec buffer))
  (prn (.read input buffer) (vec buffer)))

(let [output (ByteArrayOutputStream.)
      writer (OutputStreamWriter. output "UTF-8")]
  (.write writer "A😀B" 1 2)
  (.write writer "last" 2 2)
  (.flush writer)
  (prn (String. (.toByteArray output) "UTF-8"))
  (prn (try (.write writer "abc" 2 2)
            (catch IndexOutOfBoundsException _ :bounds))))
