(ns lib.support
  (:require [lib.deep :as d]))

(def factor 10)

(defn- secret [] :secret)

(defn parse [xs] (vec (reverse xs)))

(defn tagged [x] (d/tag (secret)))

(defn scale [x] (* x factor))
