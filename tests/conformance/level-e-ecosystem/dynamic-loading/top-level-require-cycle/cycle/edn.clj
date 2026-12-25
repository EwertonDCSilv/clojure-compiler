(ns cycle.edn)

(def order (atom [:edn-start]))

(defprotocol Describe
  (describe [x]))

(extend-protocol Describe
  Object
  (describe [x] [:object x]))

(when (some? order)
  (require 'cycle.edn.string))

(swap! order conj :edn-end)
