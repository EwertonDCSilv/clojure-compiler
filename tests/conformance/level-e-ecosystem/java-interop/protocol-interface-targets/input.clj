(ns e.java-interop.protocol-interface-targets.types)

;; Shape of io.pedestal.http.route.types: a protocol whose interface a record
;; implements inline.
(defprotocol Fragment
  (-routes [fragment]))

(defrecord FragmentImpl [routes]
  Fragment
  (-routes [_] routes))

;; Implements Fragment inline and also extends Expand directly (below): the
;; direct implementation wins over the interface one, as on the JVM.
(defrecord Direct [routes]
  Fragment
  (-routes [_] routes))

(ns e.java-interop.protocol-interface-targets
  (:import (clojure.lang APersistentMap APersistentSet APersistentVector)
           (e.java_interop.protocol_interface_targets.types Direct Fragment)))

;; Shape of io.pedestal.http.route (ExpandableRoutes): one protocol extended to
;; a protocol interface and to the abstract persistent collection classes.
(defprotocol Expand
  (-expand [spec]))

(extend-protocol Expand
  Fragment
  (-expand [fragment] [:fragment (e.java-interop.protocol-interface-targets.types/-routes fragment)])

  APersistentVector
  (-expand [spec] [:vector (count spec)])

  APersistentMap
  (-expand [spec] [:map (vec (sort (keys spec)))])

  APersistentSet
  (-expand [spec] [:set (count spec)]))

(extend-protocol Expand
  Direct
  (-expand [direct] [:direct (:routes direct)]))

(prn (-expand (e.java-interop.protocol-interface-targets.types/->FragmentImpl [:a :b])))
(prn (-expand (e.java-interop.protocol-interface-targets.types/->Direct [:c])))
(prn (-expand [1 2 3]))
(prn (-expand (subvec [1 2 3 4] 1)))
(prn (-expand {:b 1 :a 2}))
(prn (-expand (zipmap (range 20) (range 20))))
(prn (-expand #{1 2}))
(prn (-expand (sorted-set 3 1 2)))
(prn (satisfies? Expand (e.java-interop.protocol-interface-targets.types/->FragmentImpl [])))
(prn (satisfies? Expand {}))
(prn (satisfies? Expand :k))
