(ns fixture.macro-destructuring)

(defmacro labeled
  [label & {:keys [in noun] :or {noun "thing"}}]
  `(str ~label " in " ~in " (" ~noun ")"))

(defmacro with-pair
  [[left right] & body]
  `(let [~left 1 ~right 2] ~@body))

(defmacro summary
  [{:keys [a b] :as opts} [first-item & more]]
  `(list ~a ~b ~(count opts) ~first-item ~(count more)))

(println (labeled "x" :in "y"))
(println (labeled "x" :in "y" :noun "z"))
(println (labeled "x"))
(println (with-pair [a b] (+ a b)))
(println (summary {:a 1 :b 2} [:p :q :r]))
