(ns lib.scale)

(defmacro scale
  "Multiplies `e` by a local bound to 2 under a generated name."
  [e]
  (let [v (gensym "v")]
    `(let [~v 2] (* ~v ~e))))

(defmacro fresh-names
  "Expands to a vector of two names generated with `gensym`, as strings."
  []
  [(str (gensym)) (str (gensym "item-"))])
