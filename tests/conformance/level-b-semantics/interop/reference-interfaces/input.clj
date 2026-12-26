(ns reference-interfaces
  (:import [clojure.lang IReference IRef IDeref IBlockingDeref IPending]))
(def value 0)
(def a (atom 1))
(def v (volatile! 2))
(def d (delay 3))
(def f (future 4))
(defn classify [x]
  [(instance? IReference x) (instance? IRef x)
   (instance? IDeref x) (instance? IBlockingDeref x) (instance? IPending x)])
(doseq [x [a #'value *ns* v d f 0]]
  (prn (classify x)))

(defprotocol ReferenceTest (kind [x]))
(extend-protocol ReferenceTest
  IReference (kind [_] :reference)
  Object (kind [_] :other))
(prn (mapv kind [a #'value *ns* v d f 0]))
(defprotocol PendingTest (state [x]))
(extend-protocol PendingTest
  IPending (state [_] :pending)
  Object (state [_] :other))
(force d)
(prn (mapv state [a v d f 0]))

(shutdown-agents)
