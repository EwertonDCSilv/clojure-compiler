(ns libspec.list-options
  (:require [clojure.set :refer :all :exclude (union)]
            [libspec.ops :refer (twice) :rename {twice double-it}]))

(prn (double-it 21) (nil? (resolve 'union))
     (intersection #{1 2} #{2 3}) (clojure.set/union #{1} #{2}))

(ns libspec.vector-options
  (:require [clojure.set :refer :all :exclude [union]]
            [libspec.ops :refer [twice] :rename {twice double-it}]))

(prn (double-it 21) (nil? (resolve 'union))
     (intersection #{1 2} #{2 3}) (clojure.set/union #{1} #{2}))

(ns libspec.use-list (:use [libspec.ops :only (twice)]))
(prn (twice 21))

(ns libspec.use-vector (:use [libspec.ops :only [twice]]))
(prn (twice 21))
