(ns native-object-arrays)

(let [buffer (object-array 40)
      alias buffer
      values (object-array (list :a "b" nil))]
  (prn (alength buffer) (aget buffer 32) (identical? alias buffer))
  (aset alias 32 (str "live" "-" 32))
  (aset buffer 1 {:a [1 2]})
  (prn (aget buffer 32) (aget alias 1)
       (= buffer (object-array 40)) (count buffer))
  (prn (first values) (rest values) (vec values) (nth values 1))
  (prn (apply + (object-array [1 2 3])) (cons :head values))
  (prn (try (aget buffer -1)
            (catch ArrayIndexOutOfBoundsException e :bounds))
       (try (aset buffer 40 :x)
            (catch ArrayIndexOutOfBoundsException e :bounds))))

(let [arr (to-array [:a nil])]
  (prn (aget arr 0) (aget arr 1) (seq (to-array []))
       (empty? (object-array 0)) (str (.getName (.getClass arr)))))
