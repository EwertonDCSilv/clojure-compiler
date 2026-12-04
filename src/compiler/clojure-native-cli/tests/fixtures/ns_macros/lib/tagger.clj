(ns lib.tagger)

(defmacro caller-ns
  "Expands to the name of the namespace being compiled, as a string."
  []
  (name (ns-name *ns*)))

(defmacro without
  "Expands to the literal map `m` without the keys `ks`."
  [m & ks]
  (apply dissoc m ks))
