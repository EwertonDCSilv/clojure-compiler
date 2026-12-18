;; Metadata on symbols (ADR-0028 G7): with-meta, vary-meta and meta.

(def tagged (with-meta 'a {:m 1}))
(prn (meta tagged) tagged (symbol? tagged))
(prn (meta (vary-meta 'a assoc :m 1)))
(prn (meta (vary-meta tagged update :m inc)))
(prn (meta (with-meta tagged nil)) (meta 'a))
(prn (meta (with-meta 'ns.x/qualified {:k [1 2]})) (namespace (with-meta 'ns.x/q {})) (name (with-meta 'ns.x/q {})))

;; Equality and hashing ignore metadata
(prn (= tagged 'a) (= 'a tagged) (= #{tagged} #{'a}))
(prn (get {'a :found} tagged) (contains? #{'a} tagged) (get {tagged :v} 'a))
(prn (= [tagged] ['a]) (compare tagged 'b) (str tagged) (pr-str tagged))
(prn (identical? tagged 'a) (keyword tagged) (symbol (name tagged)))

;; Reader metadata on quoted symbols
(prn (meta '^:private foo))
(prn (meta '^{:doc "d" :n 2} bar))
(prn (meta '^String baz) (meta '^"Tag" qux))
(prn (meta (first '(^:dynamic x y))))
(prn (map meta '[^:a p q ^:b r]))

;; A long name keeps its text with metadata
(def long-name (symbol (apply str (repeat 600 "z"))))
(def long-tagged (with-meta long-name {:long true}))
(prn (= long-name long-tagged) (count (name long-tagged)) (meta long-tagged))

;; Metadata survives in collections and through GC churn
(def many (vec (for [i (range 2000)] (with-meta (symbol (str "s" i)) {:i i}))))
(prn (reduce + (map (comp :i meta) many)) (meta (nth many 1999)))
