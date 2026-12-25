(ns app.nums
  (:require [app.text :as t]))

(defn triple [x] (* 3 x))

(defn describe [x] (str "n=" x " " (t/shout "num")))
