;; Compiler-owned native `clojure.core.protocols` namespace (issue #1133).
;;
;; Embedded like `clojure.walk`: `(:require [clojure.core.protocols])` and
;; qualified `clojure.core.protocols/...` references resolve offline to this
;; file. It declares the reduction and datafy protocols of Clojure 1.12.5 and
;; extends them to nil and Object, so their functions work on every native
;; value. Loading it connects `reduce` and `reduce-kv` to `coll-reduce` and
;; `kv-reduce` for host objects: a `deftype` that extends `CollReduce` or
;; `IKVReduce` folds through its own method, as on the JVM.
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - only host objects (deftype values, reified IReduceInit, arrays) reach
;;   the protocols from `reduce` and `reduce-kv`; native collections, seqs
;;   and records fold natively, so extending `CollReduce` to a record or a
;;   core collection changes `coll-reduce` but not `reduce`;
;; - `InternalReduce` is declared and extended but `reduce` does not call it;
;; - `Datafiable` and `Navigable` are not extended through metadata;
;; - `seq-reduce`, `iter-reduce` and the other JVM helpers are absent.
;; Errors raised by the step functions propagate unchanged.
(ns clojure.core.protocols)

(defprotocol CollReduce
  "Protocol of collections that fold themselves: `reduce` calls `coll-reduce`
  for a host object once this namespace is loaded."
  (coll-reduce [coll f] [coll f val]
    "Folds `coll` with `f`, from `val` or from its first item, eagerly; a
    step returning `(reduced x)` stops with `x`."))

(defprotocol InternalReduce
  "Protocol of seqs that fold themselves; natively `reduce` does not call it."
  (internal-reduce [seq f start]
    "Folds `seq` with `f` from `start`, eagerly."))

(defprotocol IKVReduce
  "Protocol of associative collections that fold their entries: `reduce-kv`
  calls `kv-reduce` for a host object once this namespace is loaded."
  (kv-reduce [amap f init]
    "Folds `(f acc k v)` over the entries of `amap` from `init`, eagerly."))

(defprotocol Datafiable
  "Protocol of values with a data representation, for `clojure.datafy`."
  (datafy [o]
    "Returns the data representation of `o`: `o` itself unless its type
    extends this protocol."))

(defprotocol Navigable
  "Protocol of data that navigates to related values, for `clojure.datafy`."
  (nav [coll k v]
    "Returns the value `v` at key `k` of `coll` navigates to: `v` itself
    unless the type of `coll` extends this protocol."))

(extend-protocol CollReduce
  nil
  (coll-reduce
    ([_ f] (f))
    ([_ _ val] val))
  Object
  (coll-reduce
    ([coll f] (clojure.core/__cljn-reduce-native f coll))
    ([coll f val] (clojure.core/__cljn-reduce-native f val coll))))

(extend-protocol InternalReduce
  nil
  (internal-reduce [_ _ start] start)
  Object
  (internal-reduce [s f start] (clojure.core/__cljn-reduce-native f start s)))

(extend-protocol IKVReduce
  nil
  (kv-reduce [_ _ init] init)
  Object
  (kv-reduce [amap f init] (clojure.core/__cljn-reduce-kv-native f init amap)))

(extend-protocol Datafiable
  nil
  (datafy [_] nil)
  Object
  (datafy [o] o))

(extend-protocol Navigable
  Object
  (nav [_ _ v] v))

(clojure.core/__cljn-install-reduce-protocols!
 {:coll-reduce coll-reduce :kv-reduce kv-reduce})
