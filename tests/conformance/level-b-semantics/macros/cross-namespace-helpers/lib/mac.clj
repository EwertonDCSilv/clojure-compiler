(ns lib.mac
  (:require [lib.support :as s :refer [tagged]]))

(defmacro by-alias [& xs] (list 'quote (s/parse xs)))

(defmacro by-refer [x] (list 'quote [x (tagged x)]))

(defmacro by-name [& xs] (list 'quote (lib.support/parse xs)))

(defmacro scaled [x] (s/scale x))

(defn- helper [xs] (s/parse (map s/scale xs)))

(defmacro via-helper [& xs] (list 'quote (helper xs)))
