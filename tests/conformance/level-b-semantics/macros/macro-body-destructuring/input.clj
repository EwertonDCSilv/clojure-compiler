;; One destructuring for compiled code and macro bodies (#1150): the same
;; helper runs at run time and while a macro expands, and both results match.
(defn cases
  "Every destructuring shape, with a log of the :or defaults evaluated."
  []
  (let [log (atom [])
        note (fn [x] (swap! log conj x) x)]
    [(let [[a b & more :as all] [1 2 3 4]] [a b more all])
     (let [[x [y z]] [1 [2 3]]] [x y z])
     (let [[a b] "hi"] [a b])
     (let [{:keys [a b] :or {b 9}} {:a 1}] [a b])
     (let [{:strs [s] :syms [t]} {"s" 1 't 2}] [s t])
     (let [{:x/keys [k] :y/syms [m]} {:x/k 1 'y/m 2}] [k m])
     (let [{a :a {b :b} :n :as whole} {:a 1 :n {:b 2}}] [a b (count whole)])
     (let [{:keys [a] :or {a (note :default)}} {:a 1}] a)
     ((fn [& {:keys [p q]}] [p q]) :p 1 :q 2)
     ((fn [& {:as opts}] opts) {:z 1})
     ((fn [[a b] {:keys [c]}] [a b c]) [1 2] {:c 3})
     (loop [[x & xs] [1 2 3] acc 0] (if x (recur xs (+ acc x)) acc))
     (let [[_ _ c] nil] c)
     @log]))

(defmacro at-expansion
  "The `cases` computed while this macro expands."
  []
  (list 'quote (cases)))

(prn (cases))
(prn (at-expansion))
(prn (= (cases) (at-expansion)))
