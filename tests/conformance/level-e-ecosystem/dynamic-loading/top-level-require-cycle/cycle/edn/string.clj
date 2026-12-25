(ns cycle.edn.string
  (:require [cycle.edn :refer [Describe order]]))

(extend-protocol Describe
  String
  (describe [x] [:string x]))

(swap! order conj :string)
