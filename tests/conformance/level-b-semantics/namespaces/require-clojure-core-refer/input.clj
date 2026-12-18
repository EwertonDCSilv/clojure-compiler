(ns namespaces.require-clojure-core-refer
  (:refer-clojure :exclude [map])
  (:require [clojure.core :refer [inc dec] :rename {dec minus-one}]
            [clojure.string :refer [upper-case] :rename {upper-case shout}]))

;; :refer and :rename of clojure.core and of a built-in namespace (#924).

(defn map [f xs] (vec (clojure.core/map f xs)))

(println (inc 1) (minus-one 1) (map inc [1 2]) (map minus-one [5 6]))
(println (let [minus-one 5] minus-one) ((fn [shout] shout) :local) (shout "hi"))
