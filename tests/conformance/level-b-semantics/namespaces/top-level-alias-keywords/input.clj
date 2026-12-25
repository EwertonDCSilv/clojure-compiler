;; A top-level alias call names a namespace for the ::alias/k keywords of
;; the later forms, as the JVM reads and evaluates a file form by form, also
;; inside try and do, as kaocha aliases clojure.spec.test.check (#1127).
(ns main
  (:require [clojure.string]))

(alias 'st 'clojure.string)

(try
  (alias 'w 'clojure.walk)
  (catch Exception _ nil))

(do (alias 'ed 'clojure.edn))

(prn ::st/k ::w/k ::ed/k)
(prn (sort (keys (ns-aliases 'main))))
