(ns app.main
  (:import (java.util UUID)))

;; A macro body tells classes from functions with (class? (resolve s)), as
;; slingshot's try+ classifies a catch selector (#1258).
(defrecord Rec [a])
(deftype Box [b])

(defmacro class-name? [s]
  (class? (resolve s)))

(defmacro selector-kind [s]
  (let [r (resolve s)]
    (cond (class? r) :class
          (var? r) :var
          :else :unknown)))

(println (class-name? Rec) (class-name? Box) (class-name? String)
         (class-name? UUID) (class-name? clojure.lang.Keyword) (class-name? inc))
(println (selector-kind Rec) (selector-kind map) (selector-kind no-such-name))
