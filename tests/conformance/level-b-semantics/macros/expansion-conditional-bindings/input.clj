(ns macros.expansion-conditional-bindings)

;; Each macro binds conditionally, inspects an exception or expands another
;; macro while it expands, in the build-time interpreter, and quotes the
;; result (#1073).

(defmacro lets []
  (list 'quote
        [(if-let [x 1] x 2) (if-let [x nil] x 2) (if-let [x false] x) (if-let [[a b] [1 2]] (+ a b) 0)
         (when-let [x 1] (inc x) (dec x)) (when-let [x nil] x)
         (if-some [x false] [:some x] :none) (if-some [x nil] x :none) (if-some [x nil] x)
         (when-some [x 1] x) (when-some [x false] (list x)) (when-some [x nil] x)
         (clojure.core/if-let [{:keys [k]} {:k 3}] k) (clojure.core/when-some [x 0] x)]))

(defmacro exceptions []
  (let [e (ex-info "falhou" {:a 1})]
    (list 'quote
          [(ex-data e) (ex-message e) (ex-data (ex-info "x" {})) (ex-message (ex-info "m" {:b 2}))
           (ex-data :not-an-exception) (ex-message nil)
           (try (throw (ex-info "dentro" {:k :v})) (catch Exception caught (ex-data caught)))
           (clojure.core/ex-message (clojure.core/ex-info "q" {}))])))

(defmacro expansions []
  (list 'quote
        [(macroexpand-1 '(when 1 2)) (macroexpand-1 '(when-not a b c)) (macroexpand-1 '(+ 1 2))
         (macroexpand-1 'x) (macroexpand-1 7)
         (macroexpand '(when 1 2)) (macroexpand '(-> a b)) (macroexpand '(inc 1))
         (clojure.core/macroexpand-1 '(clojure.core/when x y))]))

(defmacro resolutions []
  (list 'quote
        [(some? (ns-resolve 'clojure.core 'inc)) (ns-resolve 'clojure.core 'no-such-function-here)
         (some? (ns-resolve 'clojure.core 'clojure.core/map)) (some? (ns-resolve *ns* 'str))
         (some? (clojure.core/ns-resolve 'clojure.core 'first))]))

(println (lets))
(println (exceptions))
(println (expansions))
(println (resolutions))
