;; Native character readers report the JVM class of the reader that created
;; them, for class, instance? and protocol dispatch (#1085).
(ns c.clojure-core.reader-jvm-classes
  (:require [clojure.java.io :as io]))

(defprotocol Describe
  (describe [x] "Names the reader family of `x`."))

(extend-protocol Describe
  java.io.Reader
  (describe [_] :reader)
  java.io.BufferedReader
  (describe [_] :buffered)
  Object
  (describe [_] :object))

(prn (class *in*) (instance? java.io.Reader *in*) (instance? java.io.PushbackReader *in*))
(let [r (io/reader (java.io.ByteArrayInputStream. (.getBytes "x\n")))]
  (prn (class r) (instance? java.io.Reader r) (instance? java.io.BufferedReader r) (describe r)
       (binding [*in* r] (read-line))))
(let [r (java.io.InputStreamReader. (java.io.ByteArrayInputStream. (.getBytes "y")))]
  (prn (class r) (instance? java.io.Reader r) (describe r)))
(prn (describe *in*) (describe "s"))
(with-in-str "z"
  (prn (class *in*) (describe *in*) (read-line)))
