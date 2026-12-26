(ns var-redefinition-identity
  (:require [clojure.string :as string] [clojure.string :as string]))
(def a 1)
(def before #'a)
(def a 2)
(defn f [] 1)
(defn f [] 2)
(prn (identical? before #'a) @before a (f) (string/join ["a" "b"]))
