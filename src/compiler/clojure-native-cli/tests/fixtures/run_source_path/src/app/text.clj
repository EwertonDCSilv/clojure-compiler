(ns app.text
  (:require [clojure.string :as str]))

(def greeting "hello")

(defn shout
  "Upper-cases `s` and adds a bang."
  [s]
  (str (str/upper-case s) "!"))

(defn twice [x] (* 2 x))

(defn tagged [x] [::kind x])
