;; clojure.zip navigation, editing and depth-first walks (#1216).
(ns user
  (:require [clojure.zip :as z]))

(def tree [1 [2 3] [4 [5]]])
(def vz (z/vector-zip tree))

;; Navigation and the location layout.
(prn (z/node vz) (z/branch? vz) (z/path vz) (z/lefts vz) (z/rights vz))
(prn (-> vz z/down z/node) (-> vz z/down z/right z/node) (-> vz z/down z/rightmost z/node))
(prn (-> vz z/down z/right z/down z/right z/node) (-> vz z/down z/right z/down z/path))
(prn (-> vz z/down z/right z/right z/left z/node) (-> vz z/down z/rightmost z/leftmost z/node))
(prn (-> vz z/down z/right z/down second))
(prn (z/down (z/vector-zip [])) (z/right vz) (z/up vz) (z/left vz))
(prn (-> vz z/down z/rights) (-> vz z/down z/right z/right z/lefts))

;; Editing, then rebuilding the root.
(prn (-> vz z/down z/right (z/edit conj :x) z/root))
(prn (-> vz z/down (z/replace :one) z/root))
(prn (-> vz z/down (z/insert-left :l) (z/insert-right :r) z/root))
(prn (-> vz (z/insert-child 0) (z/append-child 9) z/root))
(prn (-> vz z/down z/right z/down z/remove z/node) (-> vz z/down z/right z/down z/remove z/root))
(prn (-> vz z/down z/remove z/root) (-> vz z/down z/right z/remove z/node))
(prn (z/children vz) (z/make-node vz [:old] [:a :b]))

;; Depth-first walks.
(defn walk-nodes [loc]
  (loop [loc loc acc []]
    (if (z/end? loc) acc (recur (z/next loc) (conj acc (z/node loc))))))
(prn (walk-nodes vz))
(prn (z/end? (z/next (z/next (z/vector-zip [])))) (z/next (z/vector-zip [])))
(prn (-> vz z/next z/next z/next z/prev z/prev z/node) (z/prev vz))
(prn (loop [loc vz]
       (if (z/end? loc)
         (z/root loc)
         (recur (z/next (if (and (number? (z/node loc)) (odd? (z/node loc)))
                          (z/edit loc * 10)
                          loc))))))

;; seq-zip and xml-zip.
(def sz (z/seq-zip '(a (b c) d)))
(prn (-> sz z/down z/right z/down z/node) (-> sz z/down z/right (z/append-child 'e) z/root))
(def xz (z/xml-zip {:tag :a :content [{:tag :b :content ["x"]} "y"]}))
(prn (-> xz z/down z/node :tag) (-> xz z/down z/down z/node) (z/branch? (-> xz z/down z/right)))
(prn (-> xz z/down (z/edit assoc :tag :c) z/root))

;; Errors at the root and at a leaf.
(doseq [f [#(z/insert-left vz :x) #(z/remove vz) #(z/children (z/down vz))]]
  (prn (try (f) (catch Exception e (ex-message e)))))
