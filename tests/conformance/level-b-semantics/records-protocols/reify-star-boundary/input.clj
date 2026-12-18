(ns records-protocols.reify-star-boundary)

;; `this` refers to the reified object itself; a method that ignores its
;; collection argument still receives the init value.
(def self-aware
  (reify* [clojure.lang.IReduceInit]
    (reduce [this f init] (f (f init 1) (identical? this self-aware)))))
(prn (reduce conj [] self-aware))

(prn (reduce + 10 (reify* [clojure.lang.IReduceInit] (reduce [_ f init] init))))
(prn (let [k 7] (reduce + 0 (reify* [clojure.lang.IReduceInit] (reduce [_ f init] (f init k))))))
