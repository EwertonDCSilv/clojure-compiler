(ns local.a)
(deftype Box [item])
(defn local-box? [value] (instance? Box value))

(ns local.b)
(deftype Box [other])
(defn local-box? [value] (instance? Box value))

(ns user (:import [local.a Box]))
(let [a (local.a.Box. 1)
      b (local.b.Box. 2)]
  (prn (local.a/local-box? a) (local.a/local-box? b) (local.b/local-box? b))
  (prn (instance? Box a) (instance? Box b)
       (instance? local.b.Box b) (instance? local.b.Box nil))
  (let [Box String]
    (prn (instance? Box "text") (instance? Box a))))
