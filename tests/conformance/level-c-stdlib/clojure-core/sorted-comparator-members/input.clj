;; The comparator of sorted maps and sets is callable as a
;; java.util.Comparator, and a sorted map gives the key of an entry, as
;; data.priority-map compares keys with (.. m comparator (compare ...))
;; (#1132).
(ns main)

(def by-default (sorted-map 1 :a 3 :c))
(def by-fn (sorted-map-by > 1 :a 3 :c))
(def by-compare (sorted-set-by compare "b" "a"))

(prn (.compare (.comparator by-default) 1 2) (.compare (.comparator by-default) 2 2)
     (.compare (.comparator by-default) "b" "a"))
(prn (.compare (.comparator by-fn) 1 2) (.compare (.comparator by-fn) 2 1)
     (.compare (.comparator by-fn) 2 2))
(prn (.compare (.comparator by-compare) "a" "b") (.compare (.comparator (sorted-set 1)) 5 3))
(prn (.entryKey by-default (first by-default)) (.entryKey by-fn (first by-fn)))
(prn (.. by-fn comparator (compare (. by-fn entryKey (first by-fn)) 1)))
(prn (instance? clojure.lang.Sorted by-default) (instance? clojure.lang.Sorted {})
     (instance? java.util.Comparator compare) (instance? java.util.Comparator 1))
