(ns interop.atomic-reference-entry-iterator
  (:import (java.util.concurrent.atomic AtomicReference)))

;; AtomicReference, java.util.Map$Entry in instance? and clojure.lang.SeqIterator
;; (#1079).

(let [r (AtomicReference. 1)]
  (println (.get r) (.getAndSet r [2]) (.get r))
  (println (.compareAndSet r :other 3) (.get r))
  (let [current (.get r)] (println (.compareAndSet r current :done) (.get r)))
  (println (.set r nil) (.get r) (.get (AtomicReference.)))
  (println (str (AtomicReference. "a")) (str (AtomicReference. [1])) (class r)))
(println (instance? java.util.Map$Entry (first {:a 1})) (instance? java.util.Map$Entry {:a 1})
         (instance? java.util.Map$Entry :a) (map #(instance? java.util.Map$Entry %) (sorted-map 1 2)))
(let [it (clojure.lang.SeqIterator. (seq [1 2]))]
  (println (.hasNext it) (.next it) (.hasNext it) (.next it) (.hasNext it)))
(println (.hasNext (clojure.lang.SeqIterator. nil)) (.hasNext (clojure.lang.SeqIterator. (map inc [1]))))
(defn drain [it] (loop [acc []] (if (.hasNext it) (recur (conj acc (.next it))) acc)))
(println (drain (clojure.lang.SeqIterator. (seq "ab"))) (drain (clojure.lang.SeqIterator. (range 3))))
(let [it (clojure.lang.SeqIterator. [1])]
  (.next it)
  (println (try (.next it) (catch java.util.NoSuchElementException e [:none (ex-message e)]))
           (class it)))
