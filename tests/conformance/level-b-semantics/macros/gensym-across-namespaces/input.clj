(ns b.gensym-main
  (:require [clojure.string :as str]
            [lib.outer :as outer]
            [lib.scale :as scale]))

(println (outer/bind-scaled 10))
(println (scale/scale 5))
(let [[plain prefixed] (scale/fresh-names)]
  (println (str/starts-with? plain "G__")
           (str/starts-with? prefixed "item-")
           (not (= plain prefixed))))
