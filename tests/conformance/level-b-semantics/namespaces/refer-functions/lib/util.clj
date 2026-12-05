(ns lib.util)

(def greeting "hello")

(defn shout
  "Appends an exclamation mark to `s`."
  [s]
  (str s "!"))

(defn twice
  "Returns `x` doubled."
  [x]
  (* 2 x))
