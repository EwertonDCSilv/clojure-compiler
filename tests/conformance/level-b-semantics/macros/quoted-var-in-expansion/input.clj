;; A Var inside the quoted data of a macro expansion reaches the program as
;; the Var itself, as the JVM embeds it (#1287).
(ns app.quoted-vars
  (:require [lib.quoted-vars :refer [in-vector in-collections without-var]]))

(println (in-vector))
(prn (in-collections))
(let [[sym v m s tagged] (in-collections)]
  (prn sym (var? v) (= #'lib.quoted-vars/*line* v) (var? (:k m)) (every? var? s)
       (meta tagged) (var? (first tagged))))
(prn (var? (first (in-vector))) (without-var) (map type (without-var)))
