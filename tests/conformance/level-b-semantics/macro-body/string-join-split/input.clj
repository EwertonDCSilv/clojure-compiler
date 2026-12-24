(ns b.macro-body.string-join-split
  (:require [clojure.string :as str]))
(prn (str/join ", " [1 2 3]) (str/split "a,b,c" #","))
