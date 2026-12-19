(ns b.namespaces-namespace-maps
  (:require [clojure.string :as str :refer [join]])
  (:import (java.util Date)))

;; Namespace mappings from build-time tables: ns-interns, ns-publics, ns-refers
;; and ns-map, with Var .ns/.sym, class?, coll?, IRecord and
;; UnsupportedOperationException, as tools.reader's syntax-quote uses them (#902).

(defrecord Point [x y])
(def answer 42)
(defn- hidden [] :hidden)
(defn shout [s] (str/upper-case s))

(defn- var-name [v]
  [(ns-name (.ns v)) (.sym v)])

(defn- definitions
  "The sorted names of `mappings` without the record factories, which are not
  Vars natively."
  [mappings]
  (sort (remove #{'->Point 'map->Point} (keys mappings))))

(defn -main []
  (let [n (the-ns 'b.namespaces-namespace-maps)
        interns (ns-interns n)
        publics (ns-publics n)
        mappings (ns-map n)]
    (prn (definitions interns))
    (prn (definitions publics))
    (prn (var? (get interns 'answer)) @(get interns 'answer) (@(get publics 'shout) "hi"))
    (prn (contains? publics 'hidden) (contains? interns 'hidden) (@(get interns 'hidden)))
    (prn (var-name (get mappings 'shout)) (var-name (get mappings 'map)))
    (prn (var? (get mappings 'map)) (var-name (get (ns-refers n) 'join)))
    (prn (contains? (ns-refers n) 'upper-case) (contains? (ns-refers n) 'shout)
         (contains? (ns-refers n) 'reduce))
    (prn (class? (get mappings 'Date)) (class? (get mappings 'String))
         (class? (get mappings 'Point)) (class? (get mappings 'shout)) (class? nil))
    (prn (.getName (get mappings 'Date)) (.getName (get mappings 'String)))
    (prn (get mappings 'no-such-name) (= (get mappings 'shout) (get interns 'shout)))
    (prn (contains? (ns-publics 'clojure.string) 'join)
         (try (ns-map 'b.namespaces-namespace-maps.none) (catch Exception e (.getMessage e))))))

(prn (coll? [1]) (coll? {}) (coll? #{}) (coll? '()) (coll? (range 3))
     (coll? "s") (coll? nil) (coll? 1) (coll? :k))
(prn (instance? clojure.lang.IRecord (->Point 1 2)) (instance? clojure.lang.IRecord {:x 1}))
(prn (try (throw (UnsupportedOperationException. "Unknown Collection type"))
          (catch UnsupportedOperationException e [(class e) (.getMessage e)])))
(-main)
