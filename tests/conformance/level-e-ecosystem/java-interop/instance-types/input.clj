(ns e.java-interop.instance-types
  (:import (clojure.lang ExceptionInfo IPersistentMap Named)))

;; Shapes from io.pedestal.http.route.internal (record type tests),
;; io.pedestal.http.route.definition.verbose (IPersistentMap), io.pedestal.internal
;; (a class held in a local), clj-commons.format.exceptions (Named, ExceptionInfo,
;; Throwable) and io.pedestal.interceptor (extend-protocol over clojure.lang types).

(defrecord Route [path])

(def a-route (->Route "/a"))

(defprotocol Describe
  (describe [x]))

(extend-protocol Describe
  IPersistentMap
  (describe [m] [:map (count m)])

  clojure.lang.IPersistentVector
  (describe [v] [:vector (count v)])

  clojure.lang.Keyword
  (describe [k] [:keyword k])

  clojure.lang.Fn
  (describe [_] :fn)

  String
  (describe [s] [:string s])

  Route
  (describe [r] [:route (:path r)])

  nil
  (describe [_] :nil))

(defn kind [x]
  (cond
    (instance? Route x) :route
    (instance? IPersistentMap x) :map
    (instance? Named x) :named
    (instance? ExceptionInfo x) :ex-info
    (instance? Throwable x) :throwable
    (instance? String x) :string
    (instance? Long x) :long
    (instance? clojure.lang.IPersistentVector x) :vector
    :else :other))

(defn instance-of? [clazz]
  #(instance? clazz %))

(println (mapv kind [a-route {:a 1} :k 'sym (ex-info "m" {}) (RuntimeException. "r")
                     "s" 42 [1] 1.5 nil]))
(println (mapv describe [{:a 1 :b 2} [1 2 3] :k inc "s" a-route nil]))
(println (instance? IPersistentMap a-route)
         (instance? e.java_interop.instance_types.Route a-route)
         (instance? java.lang.String "s")
         (instance? Exception {:a 1})
         (instance? RuntimeException (IllegalStateException. "x"))
         (instance? IllegalStateException (RuntimeException. "x"))
         (instance? Object nil)
         (instance? Object 1))
(println (mapv :path (filter (instance-of? Route) [a-route {:path "/b"} (->Route "/c")])))

(ns e.java-interop.instance-types.user
  (:import (e.java_interop.instance_types Route)))

(println (instance? Route e.java-interop.instance-types/a-route)
         (instance? Route {:path "/a"}))
