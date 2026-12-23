(ns clojure.parity.macros
  (:use [clojure [set :only (union)]]
        [clojure.parity.helpers :only (twice)]))

(defmacro used [x] (twice (count (union #{x} #{(inc x)}))))
