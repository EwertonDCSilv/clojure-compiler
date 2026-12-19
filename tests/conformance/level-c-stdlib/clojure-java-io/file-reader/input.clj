(ns io-file-reader
  (:require [clojure.java.io :as io])
  (:import (java.io ByteArrayInputStream PushbackReader)))

(spit "reader-fixture.txt" "ab")

(let [f (io/file "reader-fixture.txt")]
  (prn (.getName (.getClass f)) (.getName (io/file f))
       (.getPath (io/file "root" "nested" "sample.txt")) (io/file nil))
  (with-open [r (PushbackReader. (io/reader f :encoding "UTF-8") 2)]
    (prn (.read r) (.read r) (.read r))))

(with-open [r (PushbackReader. (io/reader (ByteArrayInputStream. (byte-array [67]))) 2)]
  (prn (.read r) (.read r)))
