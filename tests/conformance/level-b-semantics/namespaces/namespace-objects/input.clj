(ns b.namespaces-namespace-objects
  (:require [clojure.string :as str]
            [clojure.set :as set]
            clojure.walk))

;; Namespaces as clojure.lang.Namespace objects, with ns-name, the-ns and
;; ns-aliases, as tools.reader's syntax-quote resolves aliases (#901).

(defn -main []
  (let [n (find-ns 'b.namespaces-namespace-objects)]
    (prn (instance? clojure.lang.Namespace n) (class n) (ns-name n) (str n))
    (prn (identical? n (the-ns 'b.namespaces-namespace-objects))
         (= n (find-ns 'b.namespaces-namespace-objects))
         (identical? n (the-ns n)))
    (prn (into (sorted-map) (map (fn [[k v]] [k (ns-name v)]) (ns-aliases n))))
    (prn (every? #(instance? clojure.lang.Namespace %) (vals (ns-aliases n))))
    (prn (ns-aliases 'clojure.walk) (map? (ns-aliases 'user)))
    (prn (instance? clojure.lang.Namespace *ns*) (symbol? (ns-name *ns*)))
    (prn (instance? clojure.lang.Namespace 'user) (find-ns 'no.such.ns))
    (prn (try (the-ns 'no.such.ns) (catch Exception e (.getMessage e))))
    (prn (try (ns-aliases 'no.such.ns) (catch Exception e (.getMessage e))))))

(-main)
