(ns dup.a)

(defmulti f* identity)
(defmethod f* :x [_] :a)
(defmethod f* :default [v] [:a-default v])

(defn call-own [v] (f* v))
