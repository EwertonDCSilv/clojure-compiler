(ns fixture.macro-metadata)

(defmacro with-parts
  [text [loud quiet] & body]
  `(let [^String text# ~text
         ~loud (str text# "!")
         ~quiet text#]
     ~@body))

(defmacro lookup
  [k & kvs]
  (let [m (apply array-map kvs)]
    `(get ~m ~k)))

(println (with-parts "hi" [a b] (str a " " b)))
(println (lookup :b :a 1 :b 2))
(println (lookup :c :a 1))
