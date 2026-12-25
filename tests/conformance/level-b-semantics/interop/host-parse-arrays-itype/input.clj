;; Host members of pure libraries (#1130): Float/parseFloat, the radix forms of
;; Long/parseLong and Integer/parseInt, java.util.Arrays/copyOf, Class.isArray
;; and the clojure.lang.IType interface of deftype values.
(defn nfe [f]
  (try (f) (catch NumberFormatException e (str "NFE " (.getMessage e)))))

(println (Float/parseFloat "1.5") (Float/parseFloat " -2.25 ") (Float/parseFloat "8"))
(println (nfe #(Float/parseFloat "abc")))
(println (Long/parseLong "ff" 16) (Long/parseLong "-101" 2) (Long/parseLong "zz" 36))
(println (Long/parseLong "7fffffffffffffff" 16))
(println (nfe #(Long/parseLong "8000000000000000" 16)))
(println (nfe #(Long/parseLong "12" 2)))
(println (nfe #(Long/parseLong "1" 40)))
(println (Integer/parseInt "7f" 16) (Integer/parseInt "-z" 36) (Integer/parseInt "+11" 3))
(println (nfe #(Integer/parseInt "80000000" 16)))
(println (nfe #(Integer/parseInt "" 16)))

(println (vec (java.util.Arrays/copyOf (long-array [1 2 3]) 5)))
(println (vec (java.util.Arrays/copyOf (long-array [1 2 3]) 2)))
(println (vec (java.util.Arrays/copyOf (object-array [:a "b" nil]) 4)))
(println (vec (java.util.Arrays/copyOf (byte-array [1 -2]) 3)))
(let [src (long-array [4 5])
      copy (java.util.Arrays/copyOf src 2)]
  (aset copy 0 9)
  (println (vec src) (vec copy) (identical? src copy)))
(println (try (java.util.Arrays/copyOf (long-array 1) -1)
              (catch NegativeArraySizeException e (str "NASE " (.getMessage e)))))

(println (.isArray (class (long-array 1))) (.isArray (class (object-array 1)))
         (.isArray (class [])) (.isArray String))

(deftype T [x])
(defrecord R [x])
(println (instance? clojure.lang.IType (T. 1)) (instance? clojure.lang.IType (->R 1))
         (instance? clojure.lang.IType 1) (instance? clojure.lang.IType nil))
