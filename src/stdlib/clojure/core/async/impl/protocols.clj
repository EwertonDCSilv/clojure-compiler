;; Compiler-owned native `clojure.core.async.impl.protocols` namespace (ADR-0023,
;; #369).
;;
;; Unchanged library source requires this namespace and imports its `ReadPort`
;; interface for `(instance? ReadPort c)`. Natively, `ReadPort` and `WritePort`
;; are host-class registry entries (ADR-0021) that every channel is an instance
;; of; the JVM protocols themselves (`take!`, `put!`, `close!` on ports, handlers
;; and buffers) are not defined, so `satisfies?` on them does not resolve.
(ns clojure.core.async.impl.protocols)

(def MAX-QUEUE-SIZE
  "The most pending puts, or pending takes, one channel accepts, as on the JVM."
  1024)
