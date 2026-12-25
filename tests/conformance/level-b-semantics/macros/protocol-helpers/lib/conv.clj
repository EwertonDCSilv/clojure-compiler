(ns lib.conv
  (:require [lib.sep :as sep]
            [clojure.string :as string]))

(defmacro defconversion [name text first-fn rest-fn sep]
  `(def ~name ~(sep/convert-case (resolve first-fn) (resolve rest-fn) sep text)))

(defmacro split-on [separator s]
  (vec (sep/split separator s)))

(defmacro with-reified [s]
  (let [pairs (reify Object (toString [_] "pares")
                sep/Separator (split [_ text] (map string/join (partition 2 text))))]
    [(sep/convert-case string/upper-case identity "+" s :separator pairs)
     (satisfies? sep/Separator pairs)]))

(defmacro satisfied []
  [(satisfies? sep/Separator "x") (satisfies? sep/Separator :k) (satisfies? sep/Separator 42)])
