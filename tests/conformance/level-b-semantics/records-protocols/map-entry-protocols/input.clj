;; Protocols extend to map entries (#1116): java.util.Map$Entry,
;; clojure.lang.IMapEntry and clojure.lang.MapEntry match the entries that
;; maps produce, while a plain two-item vector, a record and nil do not. As on
;; the JVM, the superclasses of an entry (MapEntry, AMapEntry,
;; APersistentVector) come before its interfaces (#1356); an extension to two
;; unrelated interfaces, such as Map$Entry and IPersistentVector, is left out,
;; since the JVM picks one by the hash order of `supers`.
(defprotocol Describe (describe [x]))
(extend-protocol Describe
  java.util.Map$Entry (describe [e] [:entry (key e) (val e)])
  clojure.lang.IPersistentMap (describe [m] [:map (count m)])
  nil (describe [_] :nil)
  Object (describe [_] :object))
(defprotocol Order (order [x]))
(extend-protocol Order
  java.util.Map$Entry (order [_] :entry-interface)
  clojure.lang.APersistentVector (order [_] :vector-class))
(defprotocol Chain (chain [x]))
(extend-protocol Chain
  clojure.lang.IMapEntry (chain [_] :entry-interface)
  clojure.lang.AMapEntry (chain [_] :entry-class)
  clojure.lang.APersistentVector (chain [_] :vector-class))
(defrecord R [a])
(prn (describe (first {:a 1})) (describe [1 2]) (describe {:a 1}) (describe nil) (describe (->R 1)) (describe "s"))
(prn (order (first {:a 1})) (order [1 2]) (chain (first {:a 1})) (chain [1 2])
     (chain (clojure.lang.MapEntry. :k 1)))
(prn (map describe {:x 1 :y 2}) (describe (find {:k 3} :k)) (describe (first (sorted-map 1 2)))
     (describe (first (zipmap (range 10) (range 10)))) (describe (first (->R 5))))
(prn (class (first {:a 1})) (class [1 2]) (map-entry? (first {:a 1})) (map-entry? [1 2]) (vector? (first {:a 1})))
(prn (class (conj (first {:a 1}) 3)) (class (assoc (first {:a 1}) 0 :z)) (class (pop (first {:a 1})))
     (= (first {:a 1}) [:a 1]) (= (hash (first {:a 1})) (hash [:a 1])))
(prn (instance? java.util.Map$Entry (first {:a 1})) (instance? java.util.Map$Entry [1 2])
     (instance? clojure.lang.IMapEntry (find {:a 1} :a)) (instance? clojure.lang.MapEntry (first {:a 1})))
(defprotocol Tag (tag [x]))
(extend-protocol Tag
  clojure.lang.MapEntry (tag [_] :map-entry)
  clojure.lang.APersistentVector (tag [_] :vec))
(prn (tag (first {:a 1})) (tag [1 2]) (satisfies? Tag (first {:a 1})) (satisfies? Tag [1]) (satisfies? Tag {:a 1}))
(defprotocol Imap (im [x]))
(extend-type clojure.lang.IMapEntry Imap (im [e] (key e)))
(prn (im (first {:q 1})) (satisfies? Imap [1 2]) (satisfies? Imap (first {:q 1}))
     (im (clojure.lang.MapEntry. :n 2)) (class (clojure.lang.MapEntry. :n 2)))
(prn (key (first {:a 1})) (seq (first {:a 1})) (into [] (first {:a 1})) (class (into [] (first {:a 1}))))
(prn (class (first (first (vals (group-by key {:a 1}))))) (class (first (merge {:m 1} {:n 2})))
     (class (first (into {} [[:z 1]]))) (class (first (reverse {:r 1}))))
