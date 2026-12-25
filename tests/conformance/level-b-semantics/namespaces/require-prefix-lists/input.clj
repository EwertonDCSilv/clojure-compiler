(ns namespaces.require-prefix-lists
  (:require [clojure [set :as set] [string :as str]]
            (clojure [walk :as walk] edn)
            [clojure.java [io :as io]]))

;; :require libspecs with prefix lists, written as vectors and lists, as
;; potemkin does with [clojure [set :only (union)]] (#872). A bare lib name in
;; a prefix list loads it without an alias.

(println (set/union #{1} #{2}) (str/upper-case "ok")
         (walk/postwalk #(if (number? %) (inc %) %) [1 [2]])
         (some? (io/file "x"))
         (clojure.edn/read-string "{:a [1 2]}")
         (::set/key {::set/key :alias-keyword}))
