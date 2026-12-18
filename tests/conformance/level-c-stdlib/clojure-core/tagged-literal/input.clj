(ns core.tagged-literal)

(defn -main []
  (let [t (tagged-literal 'a/b [1 "x"])
        same (tagged-literal 'a/b [1 "x"])
        other (tagged-literal 'a/c [1 "x"])]
    (prn t (pr-str t))
    (print t)
    (newline)
    (prn (tagged-literal? t) (tagged-literal? 1) (tagged-literal? {:tag 'a/b :form 1}))
    (prn (:tag t) (:form t) (:nope t :d) (get t :form) (get t :nope) (get t :tag :d))
    (prn (= t same) (= t other) (= t [1 "x"]))
    (prn (contains? #{t} same) (get {t :found} same))
    (prn (tagged-literal 'x {:a 1}) [(tagged-literal 'y nil)])
    (prn (map? t) (vector? t))))

(-main)
