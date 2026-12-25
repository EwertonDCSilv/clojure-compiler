;; walk.clj — clojure.walk for the bootstrap interpreter (#1227).
;; Loaded by walk::load_bootstrap, which stores each function of the map below
;; under its qualified name, `clojure.walk/<name>`. Walks are eager: a list or
;; seq is rebuilt as a list, a map or a set into an empty one of its kind, and
;; map entries reach `inner` as `[k v]` vectors, as JVM map entries do. A
;; record keeps its class: the walked entries are conjoined onto it, as on the
;; JVM (#1267).

(letfn [(walk [inner outer form]
          (cond
            (record? form) (outer (reduce (fn [r x] (conj r (inner x))) form form))
            (map? form) (outer (into {} (map inner form)))
            (vector? form) (outer (vec (map inner form)))
            (set? form) (outer (into #{} (map inner form)))
            (seq? form) (outer (apply list (map inner form)))
            :else (outer form)))
        (postwalk [f form]
          (walk (fn [x] (postwalk f x)) f form))
        (prewalk [f form]
          (walk (fn [x] (prewalk f x)) identity (f form)))
        (replacer [smap]
          (fn [x] (if (contains? smap x) (get smap x) x)))
        (map-keys [f m]
          (into {} (map (fn [[k v]] [(f k) v]) m)))
        (keywordize-keys [m]
          (postwalk (fn [x]
                      (if (map? x)
                        (map-keys (fn [k] (if (string? k) (keyword k) k)) x)
                        x))
                    m))
        (stringify-keys [m]
          (postwalk (fn [x]
                      (if (map? x)
                        (map-keys (fn [k] (if (keyword? k) (name k) k)) x)
                        x))
                    m))]
  {"walk" walk
   "postwalk" postwalk
   "prewalk" prewalk
   "postwalk-replace" (fn [smap form] (postwalk (replacer smap) form))
   "prewalk-replace" (fn [smap form] (prewalk (replacer smap) form))
   "keywordize-keys" keywordize-keys
   "stringify-keys" stringify-keys
   ;; As on the JVM: every seq form, outermost first, is macroexpanded (#1153).
   "macroexpand-all" (fn [form]
                       (prewalk #(if (seq? %) (macroexpand %) %) form))})
