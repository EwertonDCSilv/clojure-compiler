(ns e.java-interop-constructor-reflection
  (:import (clojure.lang Reflector RT)
           (java.lang.reflect Constructor)))

;; Constructor reflection over program records and deftypes, as tools.reader's
;; read-ctor builds #ns.Rec[...] and #ns.Rec{...} literals (#933).

(defrecord Point [x y])
(deftype Box [v])

(defn- positional
  "Builds `class` from `entries` through the constructor of matching arity, as
  read-ctor does for #ns.Rec[...], or returns :no-ctor."
  [class entries]
  (let [ctors (.getConstructors class)
        n (count ctors)]
    (loop [i 0]
      (cond
        (>= i n) :no-ctor
        (== (count (.getParameterTypes ^Constructor (aget ctors i))) (count entries))
        (Reflector/invokeConstructor class (to-array entries))
        :else (recur (inc i))))))

(defn- extended
  "Builds record `class` from alternating keys and values, as read-ctor does
  for #ns.Rec{...}."
  [class entries]
  (Reflector/invokeStaticMethod class "create" (object-array [(RT/map (to-array entries))])))

(let [p (positional Point [1 2])]
  (prn (instance? Point p) (into {} p) (:y p)))
(prn (positional Point [1 2 3]) (positional Point []))
(prn (instance? Box (positional Box [5])) (positional Box [5 6]))
(let [p (extended Point [:x 1 :z 3])]
  (prn (instance? Point p) (into (sorted-map) p)))
(prn (into {} (extended Point [])))
(prn (some #(== 2 (count (.getParameterTypes ^Constructor %))) (.getConstructors Point)))
(prn (try (Reflector/invokeConstructor Point (to-array [1]))
          (catch IllegalArgumentException e (.getMessage e))))
(prn (try (extended Box [:v 1])
          (catch IllegalArgumentException e (.getMessage e))))
