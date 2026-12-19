(ns clojure.test-clojure.reader
  (:require [clojure.string :as s]))

(println (= #:a{1 nil, :b nil, :b/c nil, :_/d nil}
            #:a {1 nil, :b nil, :b/c nil, :_/d nil}
            {1 nil, :a/b nil, :b/c nil, :d nil}))
(println (= #::{1 nil, :a nil, :a/b nil, :_/d nil}
            #::  {1 nil, :a nil, :a/b nil, :_/d nil}
            {1 nil, :clojure.test-clojure.reader/a nil, :a/b nil, :d nil}))
(println (= #::s{1 nil, :a nil, :a/b nil, :_/d nil}
            #::s  {1 nil, :a nil, :a/b nil, :_/d nil}
            {1 nil, :clojure.string/a nil, :a/b nil, :d nil}))
