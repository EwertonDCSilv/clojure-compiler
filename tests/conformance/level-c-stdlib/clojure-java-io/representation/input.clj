(ns c.io-representation (:require [clojure.java.io :as io]))
(let [f (io/as-file "path.txt")]
  (prn (instance? java.io.File f) (identical? f (io/as-file f)) (nil? (io/as-file nil)))
  (with-open [w (io/writer f)] (.write w "writer"))
  (prn (.exists f) (slurp f))
  (spit f "spit")
  (prn (.exists f) (slurp f))
  (prn (.getPath (io/file "parent" "child" "leaf"))))
