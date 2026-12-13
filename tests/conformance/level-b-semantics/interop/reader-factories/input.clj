(ns reader-factories
  (:import (clojure.lang PersistentHashSet RT)))

(prn (clojure.lang.PersistentList/create [nil 1 :x])
     (= (PersistentHashSet/createWithCheck [:a :b]) #{:a :b}))

(prn (get (RT/map (to-array [:a 1 nil :b])) nil)
     (= (RT/map (to-array [])) {}))

(prn (try (RT/map (to-array [:a 1 :a 2]))
          (catch Exception _ :duplicate))
     (try (first (RT/map (to-array [:a])))
          (catch Exception _ :odd))
     (try (PersistentHashSet/createWithCheck [:a :a])
          (catch Exception _ :duplicate)))

(let [a (RT/nextID)
      sym (gensym "factory-")
      c (RT/nextID)]
  (prn (= 2 (- c a)) (symbol? sym)))
