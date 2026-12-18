(let [base [1 2]
      v (with-meta base {:options [7 8]})
      w (vary-meta v assoc :end true)]
  (prn (meta base) (meta v) (meta w))
  (prn (meta (conj v 3)) (meta (assoc v 0 4)) (meta (pop v)) (meta (empty v)))
  (prn (meta (with-meta v nil)) (= base v) (identical? base v))
  (prn (get {v :found} base) (meta (persistent! (transient v)))))
(let [tag :local]
  (prn (meta ^{:tag tag} [1]) (meta '^{:tag tag} [1])))
