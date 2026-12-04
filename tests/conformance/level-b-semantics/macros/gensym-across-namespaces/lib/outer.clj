(ns lib.outer
  (:require [lib.scale]))

(defmacro bind-scaled
  "Binds `x` under a generated name and passes that local to `lib.scale/scale`."
  [x]
  (let [v (gensym "v")]
    `(let [~v ~x] (lib.scale/scale ~v))))
