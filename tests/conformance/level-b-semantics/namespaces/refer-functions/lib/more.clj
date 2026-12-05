(ns lib.more)

(defn triple
  "Returns `x` tripled."
  [x]
  (* 3 x))

(defn describe
  "Returns a vector tagging `x`."
  [x]
  [:more x])
