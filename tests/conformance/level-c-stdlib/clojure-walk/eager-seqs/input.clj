(ns walk-eager-seqs
  (:require [clojure.walk :as w]))

;; walk applies inner to every item of a list or seq before returning, as on
;; the JVM, even now that map is lazy (#984).
(def calls (atom 0))
(def counted (w/prewalk (fn [x] (swap! calls inc) x) '(+ (* a 2) 1)))
(prn @calls)
(prn counted (list? counted) (seq? counted))

(reset! calls 0)
(def walked (w/postwalk (fn [x] (swap! calls inc) x) (map inc [1 2])))
(prn @calls walked (seq? walked))

(def seen (atom []))
(w/prewalk (fn [x] (when (symbol? x) (swap! seen conj x)) x) '(a (b c) [d (e)]))
(prn @seen)

(def depth (atom 0))
(defn track [x] (when (number? x) (swap! depth max x)) x)
(def nested (w/postwalk track '(1 (2 (3)))))
(prn @depth nested (list? (second nested)))
