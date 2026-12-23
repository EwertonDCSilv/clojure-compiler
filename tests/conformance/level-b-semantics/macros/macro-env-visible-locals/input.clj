;; A macro's &env maps the locals visible at its call site, as on the JVM (#1152).
;; Destructuring's generated locals (`vec__N`, `map__N`) are left out: their
;; names are not part of the contract.
(defmacro locals []
  `(sort ~(vec (remove #(re-find #"__" %) (map str (keys &env))))))
(defmacro top-env [] (nil? &env))
(prn (top-env))
(prn (let [a 1 [b {:keys [c]}] [2 {:c 3}]] (locals)))
(prn ((fn self [x] (letfn [(g [y] y)] (locals))) 1))
(prn (let [a 1] (let [a 2] (count (locals)))))
