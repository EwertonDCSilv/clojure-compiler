(ns app.main
  (:require [clojure.core :as c]))

(defn allowed? [f]
  (= (resolve f) #'and))

(println #'and (var when) (var? #'cond))
(println (:macro (meta #'cond)) (:name (meta #'cond)) (:macro (meta #'map)))
(println (allowed? 'and) (allowed? 'or) (allowed? 'clojure.core/and))
(println (identical? #'when (resolve 'when)) (identical? #'when (resolve 'c/when)))
(println (= #'and (var clojure.core/and)) (resolve 'no-such-macro))
(println (map #(boolean (:macro (meta (resolve %)))) '[when-let map ->]))
