(ns user
  (:require [dup.a :as a]
            [dup.b :as b :refer [f*]]
            [clojure.test :refer [deftest is run-tests]]))

(defmulti report :kind)
(defmethod report :mine [m] (str "mine " (:x m)))
(defmethod b/f* :y [_] :b-y)
(defmethod dup.a/f* :y [_] :a-y)

(println (a/f* :x) (b/f* :x) (f* :x))
(println (a/f* :y) (b/f* :y) (a/call-own :y) (a/f* :z))
(println (report {:kind :mine :x 1}))
(deftest t (is (= 1 1)))
(prn (run-tests))
