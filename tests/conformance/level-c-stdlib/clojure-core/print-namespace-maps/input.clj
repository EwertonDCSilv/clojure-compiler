(ns nsmaps.core
  (:require [clojure.edn :as edn]
            [clojure.string]))

(defrecord Point [x])

(def big (zipmap (map #(keyword "n" (str "k" %)) (range 10)) (range 10)))

(println {:a.b/x 1 :a.b/y 2})
(prn {:a.b/x "s" 'a.b/y \c})
(print {:a/x 1}) (newline)
(println (str {:a/x 1}) (pr-str {:a/x 1}) (str [{:a/x nil}]))
(println {:a/x 1 :b/y 2} {:a/x 1 :y 2} {:a/x 1 "s" 2} {} {:a// 1 :a/b 2})
(println {:a/x {:b/y 1}} [{:a/x 1}] (list {:a/x 1}) #{{:a/x 1}})
;; Only the body: the record name itself prints unqualified natively (#412).
(defn body [r] (let [s (pr-str r)] (subs s (clojure.string/index-of s "{"))))
(println (body (->Point {:a/x 1})) (body (map->Point {:x 1 :q/z 2})))
(println (sorted-map :n/b 1 :n/a 2) (array-map :n/k1 1 :n/k0 0))
(println (subs (pr-str big) 0 4) (= big (read-string (pr-str big))) (= big (edn/read-string (pr-str big))))
(println (read-string "#:a {:x 1 :_/y 2 :b/z #:c{:w 3}}"))
(println *print-namespace-maps* clojure.core/*print-namespace-maps*)
(binding [*print-namespace-maps* false]
  (println {:a/x 1} (str {:a/x 1}) *print-namespace-maps*))
(println {:a/x 1})
