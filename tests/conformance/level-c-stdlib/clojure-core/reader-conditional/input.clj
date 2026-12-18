(let [form '(:clj [1] :cljs [2])
      conditional (reader-conditional form false)
      duplicate (reader-conditional form false)
      splicing (reader-conditional form true)]
  (prn (reader-conditional? conditional) (reader-conditional? form))
  (prn (:form conditional) (:splicing? conditional) (:splicing? splicing))
  (prn (get conditional :splicing? :missing) (get conditional :unknown :missing))
  (prn (get (reader-conditional nil false) :form :missing))
  (prn (= conditional duplicate) (= conditional splicing))
  (let [promoted (assoc {0 :n 1 :n 2 :n 3 :n 4 :n 5 :n 6 :n 7 :n 8 :n}
                        conditional :stored)]
    (prn (get promoted duplicate) (get promoted splicing :missing)))
  (prn conditional splicing))
