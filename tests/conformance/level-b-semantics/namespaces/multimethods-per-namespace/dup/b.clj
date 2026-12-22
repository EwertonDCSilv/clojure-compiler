(ns dup.b)

(defmulti f* identity)
(defmethod f* :x [_] :b)
