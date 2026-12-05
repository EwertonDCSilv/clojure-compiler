(ns b.record-factory-type
  (:require [clojure.walk :as walk]))

(defrecord Node [segment payload children])
(defrecord Payload [routes])

(defn make-node [segment o]
  (map->Node {:segment segment :payload (when o (->Payload [o]))}))

(defn optimize [tree]
  (walk/postwalk (fn [node]
                   (if (= (type node) Payload)
                     (count (:routes node))
                     node))
                 tree))

(defn -main []
  (let [leaf (make-node "b" :r1)
        root (assoc (make-node "a" nil) :children [leaf])
        extra (map->Node {:segment "x" :extra 1})]
    (println (:segment leaf) (:children leaf) (:payload (make-node "c" nil)))
    (println (= (type leaf) Node) (= (type (:payload leaf)) Payload) (= Node Payload))
    (println (record? leaf) (record? {}) (record? nil) (:extra extra) (count extra))
    (println (= (->Node "a" nil nil) (map->Node {:segment "a"})))
    (println (type 1) (type "s") (type :k) (type 'a) (type true) (type nil) (type [1]) (type 1.5))
    (let [optimized (optimize root)]
      (println (record? optimized) (= Node (type optimized))
               (:payload (first (:children optimized)))
               (:segment (first (:children optimized)))))))
(-main)
