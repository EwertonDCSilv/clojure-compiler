(deftype T [x]
  Object
  (toString [_] (str "T" x))
  (equals [_ o] (and (instance? T o) (= x (.-x ^T o))))
  (hashCode [_] (hash x)))
(let [a (T. 1) b (T. 1) c (T. 2)]
  (prn (str a) (= a b) (= a c) (= (hash a) (hash b))
       (get {a :found} b) (contains? #{a} b)))
