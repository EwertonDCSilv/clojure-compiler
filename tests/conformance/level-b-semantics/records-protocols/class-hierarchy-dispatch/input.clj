;; Shape of io.pedestal.http.route.definition.terse: a multimethod dispatching
;; on (type x) with class dispatch values, including an abstract class.
(defmulti expand-constraint (fn [[constraint]] (type constraint)))

(defmethod expand-constraint String [spec] [:path (first spec)])

(defmethod expand-constraint clojure.lang.APersistentMap [spec]
  [:query (vec (sort (keys (first spec))))])

(defmethod expand-constraint clojure.lang.PersistentVector [spec] [:vector (first spec)])

(defmethod expand-constraint :default [spec] [:default (first spec)])

(prn (expand-constraint ["/users"]))
(prn (expand-constraint [{:b 1 :a 2}]))
(prn (expand-constraint [(zipmap (range 9) (range 9))]))
(prn (expand-constraint [(sorted-map 2 1 1 2)]))
(prn (expand-constraint [[1 2]]))
(prn (expand-constraint [:k]))
(prn (expand-constraint [#{1}]))

;; The most specific matching class or interface wins, as with isa?.
(defmulti kind type)
(defmethod kind clojure.lang.IPersistentMap [_] :ipersistent-map)
(defmethod kind clojure.lang.APersistentMap [_] :apersistent-map)
(defmethod kind clojure.lang.Counted [_] :counted)
(defmethod kind java.lang.Number [_] :number)
(defmethod kind java.lang.CharSequence [_] :char-sequence)
(defmethod kind Object [_] :object)

(prn (map kind [{} (zipmap (range 9) (range 9)) [1] #{1} (sorted-set 1) 1 2.5 "s" :k 'sym]))

;; type and class name the concrete collection classes.
(prn (map type [{} (zipmap (range 9) (range 9)) (sorted-map) [] #{} (sorted-set)]))
(prn (= clojure.lang.PersistentArrayMap (class {:a 1}))
     (= clojure.lang.PersistentHashMap (type (zipmap (range 9) (range 9)))))

;; instance? with a class held in a local also accepts superclasses and interfaces.
(let [classes [clojure.lang.IPersistentMap clojure.lang.APersistentMap
               clojure.lang.PersistentArrayMap clojure.lang.IPersistentVector
               java.util.Map java.lang.Number String]]
  (prn (map #(instance? % {:a 1}) classes))
  (prn (map #(instance? % 1) classes)))
