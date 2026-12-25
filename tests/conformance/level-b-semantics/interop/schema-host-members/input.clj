(ns conformance.schema-host-members
  (:import (java.util ArrayList IdentityHashMap)))

;; The host members schema.core's specs use: a function's protocol method
;; cache and its set!, InterruptedException and LinkageError, an
;; IdentityHashMap memo and an ArrayList accumulator walked by its iterator.
(defn- f [x] x)
(println (identical? (.__methodImplCache ^clojure.lang.AFunction f)
                     (.__methodImplCache ^clojure.lang.AFunction inc)))
(defn- g [x] x)
(println (set! (.__methodImplCache ^clojure.lang.AFunction g)
               (.__methodImplCache ^clojure.lang.AFunction f)))

(println (try (throw (InterruptedException. "stop"))
              (catch InterruptedException e [(class e) (ex-message e)]))
         (instance? Exception (InterruptedException.)))
(println (try (throw (LinkageError. "link"))
              (catch LinkageError e [(class e) (ex-message e)]))
         (instance? Error (LinkageError.)))

(let [m (IdentityHashMap.)]
  (println (.put m :k 1) (.put m :k 2) (.get m :k) (.get m :missing)))

(let [l (ArrayList.)]
  (println (.add l 1) (.add l :b) (count l) (vec l) (seq l) (nth l 1) (into #{} l))
  (let [it (.iterator l)]
    (println (.hasNext it) (.next it) (.next it) (.hasNext it))))
