(ns namespaces.require-clojure-core
  (:require [clojure.core :as c]
            [clojure.string :as str])
  (:use [clojure.core :only [inc]]))

;; meander and xforms require clojure.core explicitly, with an alias (#924).

(defn twice [x] (c/* 2 x))

(defmacro unless [test & body]
  `(c/when-not ~test ~@body))

(println (c/inc 1) (c/map c/inc [1 2]) (twice 21))
(println (unless false :ran) (c/str "a" (str/upper-case "b")))
(println (c/reduce c/+ (c/range 4)) (inc 41))
