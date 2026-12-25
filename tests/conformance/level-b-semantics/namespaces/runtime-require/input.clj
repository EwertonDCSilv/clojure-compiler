(ns app.main
  (:require [lib.helper]
            [clojure.string :as str]))

;; A require with a computed symbol inside a function, as the dynaload of
;; clojure.spec.gen.alpha calls it (#1288): a namespace already in the
;; program needs nothing, and returns nil.
(defn dynaload [s]
  (let [ns (namespace s)]
    (require (symbol ns))
    (resolve s)))

(println (some? (dynaload 'lib.helper/hi))
         (require 'clojure.string :reload)
         (require '[lib.helper :as h] '(lib helper)))

;; A namespace that no source holds throws the JVM's FileNotFoundException.
(defn try-require [lib]
  (try (require lib) :loaded
       (catch java.io.FileNotFoundException e (.getMessage e))))

(println (try-require (symbol "no.such-lib")))
(println (try-require '[app.missing :as m]) (try-require 'app.main))
